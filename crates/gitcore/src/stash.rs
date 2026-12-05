use serde::Serialize;

use crate::diff::{parse_patch, DiffFile};
use crate::{Repo, Result};

#[derive(Debug, Clone, Serialize)]
pub struct StashEntry {
    pub index: u32,
    pub sha: String,
    pub time: i64,
    pub message: String,
    /// Commit sobre el que se guardó el stash (para dibujarlo en el grafo).
    pub base: String,
}

fn stash_ref(index: u32) -> String {
    format!("stash@{{{index}}}")
}

pub fn list(repo: &Repo) -> Result<Vec<StashEntry>> {
    let out = repo.run(&["stash", "list", "--format=%gd%x1f%H%x1f%at%x1f%P%x1f%gs"])?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(5, '\x1f').collect();
            if f.len() < 5 {
                return None;
            }
            let index = f[0].trim_start_matches("stash@{").trim_end_matches('}').parse().ok()?;
            Some(StashEntry {
                index,
                sha: f[1].into(),
                time: f[2].parse().unwrap_or(0),
                base: f[3].split(' ').next().unwrap_or_default().into(),
                message: f[4].into(),
            })
        })
        .collect())
}

pub fn push(repo: &Repo, message: &str, include_untracked: bool) -> Result<()> {
    let mut args = vec!["stash", "push"];
    if include_untracked {
        args.push("--include-untracked");
    }
    if !message.trim().is_empty() {
        args.extend(["-m", message]);
    }
    let out = repo.run(&args)?;
    if out.contains("No local changes to save") {
        return Err(crate::Error::msg("No local changes to stash"));
    }
    Ok(())
}

pub fn apply(repo: &Repo, index: u32) -> Result<()> {
    repo.run(&["stash", "apply", &stash_ref(index)])?;
    Ok(())
}

pub fn pop(repo: &Repo, index: u32) -> Result<()> {
    repo.run(&["stash", "pop", &stash_ref(index)])?;
    Ok(())
}

pub fn drop(repo: &Repo, index: u32) -> Result<()> {
    repo.run(&["stash", "drop", &stash_ref(index)])?;
    Ok(())
}

pub fn show(repo: &Repo, index: u32) -> Result<Vec<DiffFile>> {
    let r = stash_ref(index);
    let mut files = parse_patch(&repo.run(&["stash", "show", "-p", "-M", &r])?);
    // Archivos sin seguimiento guardados con -u viven en el tercer padre.
    let untracked = format!("{r}^3");
    if repo.run(&["rev-parse", "--verify", "-q", &untracked]).is_ok() {
        if let Ok(p) = repo.run(&["show", "--format=", "--patch", &untracked, "--"]) {
            files.extend(parse_patch(&p));
        }
    }
    Ok(files)
}
