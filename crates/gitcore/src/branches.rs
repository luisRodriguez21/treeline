use serde::Serialize;

use crate::log::remote_names;
use crate::{Repo, Result};

#[derive(Debug, Clone, Serialize)]
pub struct LocalBranch {
    pub name: String,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// La rama remota de seguimiento ya no existe.
    pub gone: bool,
    pub sha: String,
    pub time: i64,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteBranch {
    /// Nombre completo, p. ej. `origin/main`.
    pub full_name: String,
    /// Nombre sin el remoto, p. ej. `main`.
    pub name: String,
    pub sha: String,
    pub time: i64,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Remote {
    pub name: String,
    pub fetch_url: String,
    pub push_url: String,
    /// github | gitlab | heroku | bitbucket | other
    pub provider: String,
    pub branches: Vec<RemoteBranch>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Branches {
    pub local: Vec<LocalBranch>,
    pub remotes: Vec<Remote>,
}

pub fn provider_of(url: &str) -> &'static str {
    let u = url.to_lowercase();
    if u.contains("github.com") {
        "github"
    } else if u.contains("gitlab") {
        "gitlab"
    } else if u.contains("heroku.com") {
        "heroku"
    } else if u.contains("bitbucket") {
        "bitbucket"
    } else {
        "other"
    }
}

/// Oculta usuario y contraseña/token dentro de una URL (`https://user:tok@host` -> `https://•••@host`).
pub fn mask_url(url: &str) -> String {
    if let Some(scheme_end) = url.find("://") {
        let rest = &url[scheme_end + 3..];
        if let Some(at) = rest.find('@') {
            let slash = rest.find('/').unwrap_or(rest.len());
            if at < slash {
                return format!("{}://•••@{}", &url[..scheme_end], &rest[at + 1..]);
            }
        }
    }
    url.to_string()
}

fn parse_track(t: &str) -> (u32, u32, bool) {
    // "ahead 2, behind 1" | "gone" | ""
    let (mut a, mut b) = (0, 0);
    if t.trim() == "gone" {
        return (0, 0, true);
    }
    for part in t.split(',') {
        let mut it = part.split_whitespace();
        match (it.next(), it.next().and_then(|n| n.parse().ok())) {
            (Some("ahead"), Some(n)) => a = n,
            (Some("behind"), Some(n)) => b = n,
            _ => {}
        }
    }
    (a, b, false)
}

pub fn list(repo: &Repo) -> Result<Branches> {
    let out = repo.run(&[
        "for-each-ref",
        "--sort=-committerdate",
        "--format=%(refname:short)%1f%(HEAD)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(objectname)%1f%(committerdate:unix)%1f%(contents:subject)",
        "refs/heads",
    ])?;
    let local = out
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            if f.len() < 7 {
                return None;
            }
            let (ahead, behind, gone) = parse_track(f[3]);
            Some(LocalBranch {
                name: f[0].into(),
                is_head: f[1] == "*",
                upstream: (!f[2].is_empty()).then(|| f[2].to_string()),
                ahead,
                behind,
                gone,
                sha: f[4].into(),
                time: f[5].parse().unwrap_or(0),
                subject: f[6].into(),
            })
        })
        .collect();

    let mut names = remote_names(repo);
    let mut remotes: Vec<Remote> = names
        .iter()
        .map(|n| {
            let fetch = repo.run(&["remote", "get-url", n]).unwrap_or_default().trim().to_string();
            let push = repo
                .run(&["remote", "get-url", "--push", n])
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|_| fetch.clone());
            Remote {
                name: n.clone(),
                provider: provider_of(&fetch).into(),
                fetch_url: mask_url(&fetch),
                push_url: mask_url(&push),
                branches: Vec::new(),
            }
        })
        .collect();

    // El nombre del remoto puede tener "/", buscamos el prefijo más largo.
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let out = repo.run(&[
        "for-each-ref",
        "--sort=-committerdate",
        "--format=%(refname:short)%1f%(symref)%1f%(objectname)%1f%(committerdate:unix)%1f%(contents:subject)",
        "refs/remotes",
    ])?;
    for l in out.lines() {
        let f: Vec<&str> = l.split('\x1f').collect();
        if f.len() < 5 || !f[1].is_empty() {
            continue; // origin/HEAD es un symref
        }
        let full = f[0];
        let Some(rname) = names.iter().find(|n| full.starts_with(&format!("{n}/"))) else {
            continue;
        };
        if let Some(r) = remotes.iter_mut().find(|r| &r.name == rname) {
            r.branches.push(RemoteBranch {
                full_name: full.into(),
                name: full[rname.len() + 1..].into(),
                sha: f[2].into(),
                time: f[3].parse().unwrap_or(0),
                subject: f[4].into(),
            });
        }
    }
    Ok(Branches { local, remotes })
}

pub fn checkout(repo: &Repo, name: &str) -> Result<()> {
    repo.run(&["switch", name])?;
    Ok(())
}

/// Crea una rama local que sigue a la remota (`origin/feature` -> `feature`)
/// y cambia a ella. Si ya existe, solo cambia.
pub fn checkout_remote(repo: &Repo, remote_branch: &str, local_name: &str) -> Result<()> {
    let exists = repo
        .run(&["rev-parse", "--verify", "-q", &format!("refs/heads/{local_name}")])
        .is_ok();
    if exists {
        repo.run(&["switch", local_name])?;
    } else {
        repo.run(&["switch", "-c", local_name, "--track", remote_branch])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_parsing() {
        assert_eq!(parse_track("ahead 2, behind 1"), (2, 1, false));
        assert_eq!(parse_track("behind 4"), (0, 4, false));
        assert_eq!(parse_track("gone"), (0, 0, true));
        assert_eq!(parse_track(""), (0, 0, false));
    }

    #[test]
    fn masks_tokens() {
        assert_eq!(mask_url("https://user:ghp_x@github.com/a/b.git"), "https://•••@github.com/a/b.git");
        assert_eq!(mask_url("git@github.com:a/b.git"), "git@github.com:a/b.git");
    }

    #[test]
    fn providers() {
        assert_eq!(provider_of("https://git.heroku.com/app.git"), "heroku");
        assert_eq!(provider_of("git@github.com:a/b.git"), "github");
        assert_eq!(provider_of("https://gitlab.miempresa.com/a/b.git"), "gitlab");
    }
}
