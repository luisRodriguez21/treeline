use serde::Serialize;

use crate::diff::{parse_patch, DiffFile};
use crate::{Repo, Result};

const FMT: &str = "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%D%x1f%b%x1e";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RefLabel {
    pub name: String,
    /// head | local | remote | tag
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Commit {
    pub sha: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub subject: String,
    /// Commit body on one line (paragraph lines joined with " | "), trimmed for the list.
    #[serde(default)]
    pub body: String,
    pub refs: Vec<RefLabel>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommitDetails {
    pub sha: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub message: String,
    pub files: Vec<DiffFile>,
}

pub fn remote_names(repo: &Repo) -> Vec<String> {
    repo.run(&["remote"])
        .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

fn parse_refs(d: &str, remotes: &[String]) -> Vec<RefLabel> {
    let mut out = Vec::new();
    for r in d.split(", ").map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(b) = r.strip_prefix("HEAD -> ") {
            out.push(RefLabel { name: b.into(), kind: "head".into() });
        } else if r == "HEAD" {
            out.push(RefLabel { name: "HEAD".into(), kind: "head".into() });
        } else if let Some(t) = r.strip_prefix("tag: ") {
            out.push(RefLabel { name: t.into(), kind: "tag".into() });
        } else if r.ends_with("/HEAD") {
            continue;
        } else if remotes.iter().any(|rm| r.starts_with(&format!("{rm}/"))) {
            out.push(RefLabel { name: r.into(), kind: "remote".into() });
        } else {
            out.push(RefLabel { name: r.into(), kind: "local".into() });
        }
    }
    out
}

fn one_line(body: &str) -> String {
    let s = body.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" | ");
    s.chars().take(240).collect()
}

pub fn parse_log(out: &str, remotes: &[String]) -> Vec<Commit> {
    out.split('\x1e')
        .map(|r| r.trim_start_matches('\n'))
        .filter(|r| !r.is_empty())
        .filter_map(|rec| {
            let f: Vec<&str> = rec.split('\x1f').collect();
            if f.len() < 7 {
                return None;
            }
            Some(Commit {
                sha: f[0].into(),
                parents: f[1].split(' ').filter(|s| !s.is_empty()).map(String::from).collect(),
                author: f[2].into(),
                email: f[3].into(),
                time: f[4].parse().unwrap_or(0),
                subject: f[5].into(),
                refs: parse_refs(f[6].trim_end(), remotes),
                body: f.get(7).map(|b| one_line(b)).unwrap_or_default(),
            })
        })
        .collect()
}

/// Commits de todas las ramas locales y remotas para dibujar el grafo.
/// Commits on the upstream of the current branch that are not in HEAD yet (what a pull would bring).
pub fn incoming_shas(repo: &Repo) -> Vec<String> {
    repo.run(&["rev-list", "--max-count=500", "HEAD..@{upstream}", "--"])
        .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

pub fn graph(repo: &Repo, limit: u32) -> Result<Vec<Commit>> {
    if repo.run(&["rev-parse", "--verify", "-q", "HEAD"]).is_err()
        && repo.run(&["for-each-ref", "--count=1", "refs/"])?.trim().is_empty()
    {
        return Ok(Vec::new()); // repo vacío
    }
    let n = format!("-n{limit}");
    let mut args = vec!["log", "--branches", "--remotes", "--tags", "--date-order", &n, FMT];
    if repo.run(&["rev-parse", "--verify", "-q", "HEAD"]).is_ok() {
        args.push("HEAD"); // incluye HEAD separado (detached)
    }
    let out = repo.run(&args)?;
    Ok(parse_log(&out, &remote_names(repo)))
}

/// Commits en `range` (p. ej. `HEAD..origin/main`).
pub fn commits_in(repo: &Repo, range: &str, limit: u32) -> Result<Vec<Commit>> {
    let n = format!("-n{limit}");
    let out = repo.run(&["log", &n, FMT, range, "--"])?;
    Ok(parse_log(&out, &remote_names(repo)))
}

pub fn details(repo: &Repo, sha: &str) -> Result<CommitDetails> {
    let meta = repo.run(&["show", "-s", "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%B", sha, "--"])?;
    let f: Vec<&str> = meta.splitn(6, '\x1f').collect();
    if f.len() < 6 {
        return Err(crate::Error::msg("Commit not found"));
    }
    let patch = repo.run(&["show", "--format=", "--patch", "-M", "--diff-merges=first-parent", sha, "--"])?;
    Ok(CommitDetails {
        sha: f[0].into(),
        parents: f[1].split(' ').filter(|s| !s.is_empty()).map(String::from).collect(),
        author: f[2].into(),
        email: f[3].into(),
        time: f[4].parse().unwrap_or(0),
        message: f[5].trim_end().into(),
        files: parse_patch(&patch),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_refs() {
        let remotes = vec!["origin".to_string(), "heroku".to_string()];
        let r = parse_refs("HEAD -> main, origin/main, origin/HEAD, heroku/main, tag: v1, feature/x", &remotes);
        let kinds: Vec<_> = r.iter().map(|x| (x.name.as_str(), x.kind.as_str())).collect();
        assert_eq!(
            kinds,
            vec![
                ("main", "head"),
                ("origin/main", "remote"),
                ("heroku/main", "remote"),
                ("v1", "tag"),
                ("feature/x", "local")
            ]
        );
    }
}
