use serde::Serialize;

use crate::{Repo, Result};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FileChange {
    pub path: String,
    /// Ruta anterior cuando es un renombrado.
    pub orig_path: Option<String>,
    /// Letra de estado de git: M, A, D, R, C, T, U, ?.
    pub status: String,
    /// .env, llaves, logs…: excluidos de "Stage all".
    #[serde(default)]
    pub protected: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Status {
    pub branch: Option<String>,
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub staged: Vec<FileChange>,
    pub unstaged: Vec<FileChange>,
    pub untracked: Vec<FileChange>,
    pub conflicted: Vec<FileChange>,
    /// Hay merge, rebase o cherry-pick en curso.
    pub operation: Option<String>,
}

pub fn status(repo: &Repo) -> Result<Status> {
    let out = repo.run(&["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"])?;
    let mut st = parse_status(&out);
    st.operation = current_operation(repo);
    for f in st.unstaged.iter_mut().chain(st.untracked.iter_mut()).chain(st.staged.iter_mut()) {
        f.protected = is_protected(&f.path);
    }
    Ok(st)
}

fn current_operation(repo: &Repo) -> Option<String> {
    let git_dir = repo.run(&["rev-parse", "--absolute-git-dir"]).ok()?;
    let d = std::path::Path::new(git_dir.trim());
    if d.join("MERGE_HEAD").exists() {
        Some("merge".into())
    } else if d.join("rebase-merge").exists() || d.join("rebase-apply").exists() {
        Some("rebase".into())
    } else if d.join("CHERRY_PICK_HEAD").exists() {
        Some("cherry-pick".into())
    } else {
        None
    }
}

pub fn parse_status(out: &str) -> Status {
    let mut st = Status::default();
    let mut parts = out.split('\0').filter(|s| !s.is_empty());
    while let Some(entry) = parts.next() {
        if let Some(h) = entry.strip_prefix("# ") {
            let (k, v) = h.split_once(' ').unwrap_or((h, ""));
            match k {
                "branch.oid" if v != "(initial)" => st.head = Some(v.to_string()),
                "branch.head" if v != "(detached)" => st.branch = Some(v.to_string()),
                "branch.upstream" => st.upstream = Some(v.to_string()),
                "branch.ab" => {
                    for t in v.split(' ') {
                        if let Some(n) = t.strip_prefix('+') {
                            st.ahead = n.parse().unwrap_or(0);
                        } else if let Some(n) = t.strip_prefix('-') {
                            st.behind = n.parse().unwrap_or(0);
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        let kind = entry.as_bytes()[0];
        match kind {
            b'1' | b'2' => {
                // 1 XY sub mH mI mW hH hI path
                // 2 XY sub mH mI mW hH hI Xscore path\0origPath
                let nfields = if kind == b'1' { 9 } else { 10 };
                let fields: Vec<&str> = entry.splitn(nfields, ' ').collect();
                if fields.len() < nfields {
                    continue;
                }
                let xy = fields[1].as_bytes();
                let path = fields[nfields - 1].to_string();
                let orig = if kind == b'2' { parts.next().map(|s| s.to_string()) } else { None };
                if xy[0] != b'.' {
                    st.staged.push(FileChange {
                        path: path.clone(),
                        orig_path: orig.clone(),
                        status: (xy[0] as char).to_string(),
                        protected: false,
                    });
                }
                if xy[1] != b'.' {
                    st.unstaged.push(FileChange {
                        path,
                        orig_path: None,
                        status: (xy[1] as char).to_string(),
                        protected: false,
                    });
                }
            }
            b'u' => {
                let fields: Vec<&str> = entry.splitn(11, ' ').collect();
                if let Some(p) = fields.get(10) {
                    st.conflicted.push(FileChange {
                        path: p.to_string(),
                        orig_path: None,
                        status: "U".into(),
                        protected: false,
                    });
                }
            }
            b'?' => st.untracked.push(FileChange {
                path: entry[2..].to_string(),
                orig_path: None,
                status: "?".into(),
                protected: false,
            }),
            _ => {}
        }
    }
    st
}

fn has_head(repo: &Repo) -> bool {
    repo.run(&["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
}

pub fn stage(repo: &Repo, paths: &[String]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args = vec!["add", "-A", "--"];
    args.extend(paths.iter().map(|s| s.as_str()));
    repo.run(&args)?;
    Ok(())
}

/// Pasa todo al stage excepto los archivos protegidos. Devuelve los que se saltó.
pub fn stage_all(repo: &Repo) -> Result<Vec<String>> {
    let st = status(repo)?;
    let (skip, take): (Vec<_>, Vec<_>) = st
        .unstaged
        .iter()
        .chain(st.untracked.iter())
        .map(|f| f.path.clone())
        .partition(|p| is_protected(p));
    stage(repo, &take)?;
    Ok(skip)
}

pub fn unstage(repo: &Repo, paths: &[String]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args: Vec<&str> = if has_head(repo) {
        vec!["restore", "--staged", "--"]
    } else {
        // Repo sin commits todavía: no hay HEAD al que volver.
        vec!["rm", "--cached", "-r", "-q", "--"]
    };
    args.extend(paths.iter().map(|s| s.as_str()));
    repo.run(&args)?;
    Ok(())
}

pub fn unstage_all(repo: &Repo) -> Result<()> {
    if has_head(repo) {
        repo.run(&["reset", "-q"])?;
    } else {
        repo.run(&["rm", "--cached", "-r", "-q", "."])?;
    }
    Ok(())
}

pub fn commit(repo: &Repo, summary: &str, description: &str, amend: bool) -> Result<String> {
    if summary.trim().is_empty() && !amend {
        return Err(crate::Error::msg("Write a commit summary"));
    }
    let mut msg = summary.trim().to_string();
    if !description.trim().is_empty() {
        msg.push_str("\n\n");
        msg.push_str(description.trim());
    }
    let mut args = vec!["commit"];
    if amend {
        args.push("--amend");
        if msg.is_empty() {
            args.push("--no-edit");
        }
    }
    if !msg.is_empty() {
        args.extend(["-m", msg.as_str()]);
    }
    repo.run(&args)?;
    Ok(repo.run(&["rev-parse", "HEAD"])?.trim().to_string())
}

/// Mensaje del último commit (para precargar Amend).
pub fn last_message(repo: &Repo) -> Result<String> {
    Ok(repo.run(&["log", "-1", "--format=%B"])?.trim_end().to_string())
}

/// Descarta cambios del área de trabajo. Los archivos sin seguimiento se borran.
pub fn discard(repo: &Repo, paths: &[String], untracked: &[String]) -> Result<()> {
    if !paths.is_empty() {
        let mut args = vec!["restore", "--worktree", "--"];
        args.extend(paths.iter().map(|s| s.as_str()));
        repo.run(&args)?;
    }
    if !untracked.is_empty() {
        let mut args = vec!["clean", "-f", "-q", "--"];
        args.extend(untracked.iter().map(|s| s.as_str()));
        repo.run(&args)?;
    }
    Ok(())
}

/// Aplica un parche de un bloque (hunk).
/// `cached`: al índice (stage/unstage). `reverse`: deshacer (unstage o descartar).
pub fn apply_patch(repo: &Repo, patch: &str, cached: bool, reverse: bool) -> Result<()> {
    let mut args = vec!["apply", "--recount", "--whitespace=nowarn"];
    if cached {
        args.push("--cached");
    }
    if reverse {
        args.push("--reverse");
    }
    args.push("-");
    repo.run_stdin(&args, patch)?;
    Ok(())
}

/// Archivos que no deben entrar en "Stage all" sin confirmación.
pub fn is_protected(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    name == ".env"
        || name.starts_with(".env.")
        || name.ends_with(".log")
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || name.ends_with(".p12")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || name == "credentials.json"
        || name == ".npmrc"
        || name == ".netrc"
}

pub fn init(path: &str) -> Result<Repo> {
    std::fs::create_dir_all(path)?;
    Repo::new(path).run(&["init", "-b", "main"])?;
    Repo::open(path)
}

#[derive(Debug, Clone, Serialize)]
pub struct Identity {
    pub name: String,
    pub email: String,
    /// El repo tiene su propia identidad (no la global).
    pub local: bool,
}

pub fn identity(repo: &Repo) -> Identity {
    let get = |k: &str| repo.run(&["config", "--get", k]).map(|s| s.trim().to_string()).unwrap_or_default();
    let local = repo.run(&["config", "--local", "--get", "user.email"]).is_ok();
    Identity { name: get("user.name"), email: get("user.email"), local }
}

pub fn set_identity(repo: &Repo, name: &str, email: &str, local: bool) -> Result<()> {
    let scope = if local { "--local" } else { "--global" };
    repo.run(&["config", scope, "user.name", name])?;
    repo.run(&["config", scope, "user.email", email])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_porcelain_v2() {
        let out = "# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -3\0\
1 .M N... 100644 100644 100644 aaa bbb src/a b.rs\0\
1 A. N... 000000 100644 100644 000 ccc new.txt\0\
2 R. N... 100644 100644 100644 ddd eee R100 renamed.rs\0old.rs\0\
u UU N... 100644 100644 100644 100644 a b c conflict.txt\0\
? untracked file.md\0";
        let st = parse_status(out);
        assert_eq!(st.branch.as_deref(), Some("main"));
        assert_eq!(st.upstream.as_deref(), Some("origin/main"));
        assert_eq!((st.ahead, st.behind), (2, 3));
        assert_eq!(st.unstaged[0].path, "src/a b.rs");
        assert_eq!(st.staged.len(), 2);
        assert_eq!(st.staged[1].orig_path.as_deref(), Some("old.rs"));
        assert_eq!(st.conflicted[0].path, "conflict.txt");
        assert_eq!(st.untracked[0].path, "untracked file.md");
    }
}
