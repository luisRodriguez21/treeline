//! Conflict resolution: parse conflict markers in a working-tree file and
//! write back the user's chosen result. Never commits.

use crate::{Error, Repo, Result};
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Chunk {
    Common { lines: Vec<String> },
    Conflict { ours: Vec<String>, base: Option<Vec<String>>, theirs: Vec<String> },
}

#[derive(Debug, Clone, Serialize)]
pub struct Side {
    /// Branch or ref name shown to the user ("main", "feature/x").
    pub label: String,
    /// Short commit hash, if known.
    pub sha: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConflictFile {
    pub path: String,
    pub ours: Side,
    pub theirs: Side,
    pub chunks: Vec<Chunk>,
    /// False when git left no text markers (binary, delete/modify…): pick a whole side.
    pub has_markers: bool,
    pub crlf: bool,
    pub trailing_newline: bool,
}

/// Rejects absolute paths and `..` so writes stay inside the repo.
fn safe_path(repo: &Repo, rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(Error::msg(format!("Invalid path: {rel}")));
    }
    Ok(repo.path.join(p))
}

pub fn parse(text: &str) -> (Vec<Chunk>, bool) {
    enum St { Common, Ours, Base, Theirs }
    let mut chunks = Vec::new();
    let mut common = Vec::new();
    let (mut ours, mut base, mut theirs): (Vec<String>, Option<Vec<String>>, Vec<String>) = (vec![], None, vec![]);
    let mut st = St::Common;
    let mut found = false;
    let body = text.strip_suffix('\n').unwrap_or(text);
    for raw in body.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let is = |m: &str| line == m || line.starts_with(&format!("{m} "));
        match st {
            St::Common if is("<<<<<<<") => {
                if !common.is_empty() { chunks.push(Chunk::Common { lines: std::mem::take(&mut common) }); }
                st = St::Ours;
            }
            St::Common => common.push(line.to_string()),
            St::Ours if is("|||||||") => { base = Some(vec![]); st = St::Base; }
            St::Ours | St::Base if line == "=======" => st = St::Theirs,
            St::Ours => ours.push(line.to_string()),
            St::Base => base.get_or_insert_with(Vec::new).push(line.to_string()),
            St::Theirs if is(">>>>>>>") => {
                found = true;
                chunks.push(Chunk::Conflict { ours: std::mem::take(&mut ours), base: base.take(), theirs: std::mem::take(&mut theirs) });
                st = St::Common;
            }
            St::Theirs => theirs.push(line.to_string()),
        }
    }
    // Unterminated marker block: treat everything as plain text.
    if !matches!(st, St::Common) {
        return (vec![Chunk::Common { lines: body.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect() }], false);
    }
    if !common.is_empty() { chunks.push(Chunk::Common { lines: common }); }
    (chunks, found)
}

fn short(repo: &Repo, rev: &str) -> Option<String> {
    repo.run(&["rev-parse", "--short", "--verify", "-q", rev]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn sides(repo: &Repo) -> (Side, Side) {
    let git_dir = repo.run(&["rev-parse", "--absolute-git-dir"]).map(|s| PathBuf::from(s.trim())).unwrap_or_default();
    let head_name = repo.run(&["symbolic-ref", "--short", "-q", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default();
    let read = |f: &str| std::fs::read_to_string(git_dir.join(f)).ok().map(|s| s.trim().to_string());

    // During a rebase "ours" is the branch being rebased onto, "theirs" the commit being replayed.
    if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        let dir = if git_dir.join("rebase-merge").exists() { "rebase-merge" } else { "rebase-apply" };
        let onto = read(&format!("{dir}/onto")).unwrap_or_default();
        let branch = read(&format!("{dir}/head-name")).unwrap_or_default().trim_start_matches("refs/heads/").to_string();
        let onto_name = repo.run(&["name-rev", "--name-only", "--exclude=tags/*", &onto]).map(|s| s.trim().to_string()).unwrap_or_default();
        return (
            Side { label: if onto_name.is_empty() || onto_name == "undefined" { "upstream".into() } else { onto_name }, sha: short(repo, "HEAD") },
            Side { label: if branch.is_empty() { "your commit".into() } else { branch }, sha: short(repo, "REBASE_HEAD") },
        );
    }
    let ours = Side { label: if head_name.is_empty() { "HEAD".into() } else { head_name }, sha: short(repo, "HEAD") };
    for head in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"] {
        if let Some(sha) = short(repo, head) {
            let label = if head == "MERGE_HEAD" {
                read("MERGE_MSG")
                    .and_then(|m| m.lines().next().and_then(|l| l.split('\'').nth(1).map(str::to_string)))
                    .unwrap_or_else(|| "incoming".into())
            } else {
                head.trim_end_matches("_HEAD").to_lowercase().replace('_', "-")
            };
            return (ours, Side { label, sha: Some(sha) });
        }
    }
    (ours, Side { label: "incoming".into(), sha: None })
}

pub fn load(repo: &Repo, path: &str) -> Result<ConflictFile> {
    let full = safe_path(repo, path)?;
    let bytes = std::fs::read(&full).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).to_string();
    let (chunks, has_markers) = if bytes.contains(&0) { (vec![], false) } else { parse(&text) };
    let (ours, theirs) = sides(repo);
    Ok(ConflictFile {
        path: path.to_string(),
        ours,
        theirs,
        chunks,
        has_markers,
        crlf: text.contains("\r\n"),
        trailing_newline: text.ends_with('\n'),
    })
}

/// Writes the resolved text and stages the file (marks it resolved). No commit.
pub fn save(repo: &Repo, path: &str, lines: &[String], crlf: bool, trailing_newline: bool) -> Result<()> {
    let full = safe_path(repo, path)?;
    let eol = if crlf { "\r\n" } else { "\n" };
    let mut out = lines.join(eol);
    if trailing_newline && !lines.is_empty() { out.push_str(eol); }
    std::fs::write(&full, out)?;
    repo.run(&["add", "--", path])?;
    Ok(())
}

/// Resolves the whole file with one side ("ours" | "theirs") and stages it.
pub fn take_side(repo: &Repo, path: &str, side: &str) -> Result<()> {
    safe_path(repo, path)?;
    let flag = match side { "ours" => "--ours", "theirs" => "--theirs", _ => return Err(Error::msg("Unknown side")) };
    // A side may have deleted the file: then resolving means removing it.
    if repo.run(&["checkout", flag, "--", path]).is_err() {
        repo.run(&["rm", "-q", "--", path])?;
        return Ok(());
    }
    repo.run(&["add", "--", path])?;
    Ok(())
}

/// The message git prepared for an in-progress merge / cherry-pick / revert, without comments.
pub fn pending_message(repo: &Repo) -> Option<String> {
    let git_dir = repo.run(&["rev-parse", "--absolute-git-dir"]).ok()?;
    let text = std::fs::read_to_string(Path::new(git_dir.trim()).join("MERGE_MSG")).ok()?;
    let msg: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    let msg = msg.join("\n").trim().to_string();
    (!msg.is_empty()).then_some(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_markers() {
        let t = "a\n<<<<<<< HEAD\nb1\n=======\nb2\n>>>>>>> feature\nc\n";
        let (c, found) = parse(t);
        assert!(found);
        assert_eq!(c.len(), 3);
        assert_eq!(c[1], Chunk::Conflict { ours: vec!["b1".into()], base: None, theirs: vec!["b2".into()] });
    }

    #[test]
    fn parses_diff3_and_crlf() {
        let t = "<<<<<<< ours\r\nx\r\n||||||| base\r\no\r\n=======\r\ny\r\n>>>>>>> theirs\r\n";
        let (c, found) = parse(t);
        assert!(found);
        assert_eq!(c, vec![Chunk::Conflict { ours: vec!["x".into()], base: Some(vec!["o".into()]), theirs: vec!["y".into()] }]);
    }

    #[test]
    fn unterminated_is_text() {
        let (c, found) = parse("<<<<<<< a\nx\n");
        assert!(!found);
        assert_eq!(c.len(), 1);
    }
}
