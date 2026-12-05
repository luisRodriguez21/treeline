//! Operaciones de red (fetch, pull, push, clone) y "lo que viene" del remoto.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::diff::{self, DiffFile};
use crate::log::{self, Commit};
use crate::runner::{run_streaming_in, Env};
use crate::settings::Account;
use crate::{Error, Repo, Result};

/// Genera variables de entorno que registran, solo para este proceso de git,
/// un credential helper por cuenta configurada (filtrado por host).
/// Git prueba primero los helpers del usuario (p. ej. osxkeychain), así que
/// tu configuración actual siempre tiene prioridad y el token es el respaldo.
pub fn auth_env(accounts: &[(Account, String)]) -> Env {
    let base: usize = std::env::var("GIT_CONFIG_COUNT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut env = Env::new();
    let mut i = base;
    for (n, (acc, token)) in accounts.iter().enumerate() {
        let var = format!("TREELINE_TOKEN_{n}");
        let user = acc.username.replace(['\'', '"', '\\', '$', '`', '\n'], "");
        env.push((format!("GIT_CONFIG_KEY_{i}"), format!("credential.https://{}.helper", acc.host)));
        env.push((
            format!("GIT_CONFIG_VALUE_{i}"),
            format!("!f() {{ test \"$1\" = get || exit 0; echo username={user}; echo \"password=${var}\"; }}; f"),
        ));
        env.push((var, token.clone()));
        i += 1;
    }
    if i > base {
        env.push(("GIT_CONFIG_COUNT".into(), i.to_string()));
    }
    env
}

pub fn fetch(repo: &Repo, remote: Option<&str>, env: &Env, on_line: &mut dyn FnMut(&str)) -> Result<String> {
    let mut args = vec!["fetch", "--prune", "--progress"];
    match remote {
        Some(r) => args.push(r),
        None => args.push("--all"),
    }
    repo.run_streaming(&args, env, on_line)
}

fn current_branch(repo: &Repo) -> Result<String> {
    let b = repo.run(&["branch", "--show-current"])?.trim().to_string();
    if b.is_empty() {
        return Err(Error::msg("You are on a detached HEAD; switch to a branch first"));
    }
    Ok(b)
}

fn upstream_of(repo: &Repo, branch: &str) -> Option<String> {
    repo.run(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", &format!("{branch}@{{u}}")])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[derive(Debug, Clone, Serialize)]
pub struct FetchResult {
    pub remote: String,
    pub ok: bool,
    pub error: Option<String>,
}

/// Fetch de cada remoto por separado: si uno falla, los demás siguen.
pub fn fetch_each(repo: &Repo, env: &Env, on_line: &mut dyn FnMut(&str)) -> Vec<FetchResult> {
    crate::log::remote_names(repo)
        .into_iter()
        .map(|r| match repo.run_streaming(&["fetch", "--prune", "--progress", &r], env, on_line) {
            Ok(_) => FetchResult { remote: r, ok: true, error: None },
            Err(e) => FetchResult { remote: r, ok: false, error: Some(short_error(&e.0)) },
        })
        .collect()
}

/// Resume errores largos de git en una línea entendible.
fn short_error(msg: &str) -> String {
    let m = msg.to_lowercase();
    if m.contains("authentication failed") || m.contains("403") || m.contains("could not read username") {
        "Authentication rejected. Reconnect the account or check your credentials.".into()
    } else if m.contains("permission denied (publickey)") {
        "SSH key rejected (publickey).".into()
    } else if m.contains("could not resolve host") {
        "Host not reachable. Check your connection.".into()
    } else if m.contains("repository not found") || m.contains("does not appear to be a git repository") {
        "Repository not found or no access.".into()
    } else {
        crate::branches::mask_url(msg.lines().last().unwrap_or(msg))
    }
}

/// `mode`: "merge" | "rebase" | "ff-only".
pub fn pull(
    repo: &Repo,
    remote: Option<&str>,
    branch: Option<&str>,
    mode: &str,
    env: &Env,
    on_line: &mut dyn FnMut(&str),
) -> Result<String> {
    let flag = match mode {
        "rebase" => "--rebase",
        "ff-only" => "--ff-only",
        _ => "--no-rebase",
    };
    let mut args = vec!["pull", flag, "--progress"];
    let cur = current_branch(repo)?;
    match (remote, branch) {
        (Some(r), Some(b)) => args.extend([r, b]),
        (Some(r), None) => args.extend([r, cur.as_str()]),
        _ => {
            if upstream_of(repo, &cur).is_none() {
                return Err(Error::msg(format!(
                    "Branch '{cur}' has no upstream. Pick a remote to pull from."
                )));
            }
        }
    }
    repo.run_streaming(&args, env, on_line)
}

/// Sube la rama actual. Sin remoto usa la rama de seguimiento; si no hay,
/// la publica en `origin` (o el remoto indicado) y la deja como seguimiento.
pub fn push(repo: &Repo, remote: Option<&str>, env: &Env, on_line: &mut dyn FnMut(&str)) -> Result<String> {
    let cur = current_branch(repo)?;
    let upstream = upstream_of(repo, &cur);
    let mut args: Vec<String> = vec!["push".into(), "--progress".into()];
    match (remote, &upstream) {
        (None, Some(_)) => {}
        (Some(r), Some(u)) if u.starts_with(&format!("{r}/")) => {}
        (Some(r), Some(_)) => {
            // Otro remoto (p. ej. heroku): subir sin cambiar el seguimiento.
            args.extend([r.to_string(), format!("{cur}:{cur}")]);
        }
        (None, None) | (Some("origin"), None) => {
            args.extend(["-u".into(), "origin".into(), cur.clone()]);
        }
        (Some(r), None) => {
            // Remotos de despliegue (heroku…) no se vuelven el seguimiento.
            args.extend([r.to_string(), format!("{cur}:{cur}")]);
        }
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    repo.run_streaming(&refs, env, on_line)
}

/// Nombre de carpeta a partir de la URL (`.../mi-repo.git` -> `mi-repo`).
pub fn dir_name_from_url(url: &str) -> String {
    url.trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or("repo")
        .trim_end_matches(".git")
        .to_string()
}

pub fn clone(
    url: &str,
    parent: &Path,
    name: &str,
    env: &Env,
    on_line: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    let name = if name.trim().is_empty() { dir_name_from_url(url) } else { name.trim().to_string() };
    if name.contains('/') || name == ".." || name == "." {
        return Err(Error::msg("Invalid folder name"));
    }
    let dest = parent.join(&name);
    if dest.exists() && std::fs::read_dir(&dest).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(Error::msg(format!("A non-empty folder already exists at {}", dest.display())));
    }
    std::fs::create_dir_all(parent)?;
    run_streaming_in(parent, &["clone", "--progress", "--", url, &name], env, on_line)?;
    Ok(dest)
}

#[derive(Debug, Clone, Serialize)]
pub struct Incoming {
    /// Contra qué se compara, p. ej. `origin/main`.
    pub target: String,
    /// Commits que están en el remoto y aún no en tu rama.
    pub incoming: Vec<Commit>,
    /// Commits tuyos que el remoto aún no tiene.
    pub outgoing: Vec<Commit>,
    /// Cambios que entrarían (desde el ancestro común hasta el remoto).
    pub files: Vec<DiffFile>,
}

/// Compara la rama actual con `target` (por defecto su rama de seguimiento).
/// Llama a fetch antes para tener datos frescos.
pub fn incoming(repo: &Repo, target: Option<&str>) -> Result<Incoming> {
    let target = match target {
        Some(t) if !t.is_empty() => t.to_string(),
        _ => {
            let cur = current_branch(repo)?;
            upstream_of(repo, &cur).ok_or_else(|| {
                Error::msg(format!("Branch '{cur}' has no upstream; pick a branch to compare with."))
            })?
        }
    };
    Ok(Incoming {
        incoming: log::commits_in(repo, &format!("HEAD..{target}"), 300)?,
        outgoing: log::commits_in(repo, &format!("{target}..HEAD"), 300)?,
        files: diff::range(repo, &format!("HEAD...{target}"))?,
        target,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_names() {
        assert_eq!(dir_name_from_url("https://github.com/a/mi-repo.git"), "mi-repo");
        assert_eq!(dir_name_from_url("git@gitlab.com:grupo/sub/app.git"), "app");
        assert_eq!(dir_name_from_url("https://git.heroku.com/app/"), "app");
    }
}
