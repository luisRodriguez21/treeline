use serde::Serialize;

use crate::{Repo, Result};

/// Líneas máximas por archivo que mandamos a la interfaz.
const MAX_LINES_PER_FILE: usize = 4000;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LineKind {
    Context,
    Add,
    Del,
    Meta,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffLine {
    pub kind: LineKind,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct DiffFile {
    pub path: String,
    pub old_path: Option<String>,
    /// added | deleted | modified | renamed
    pub change: String,
    pub binary: bool,
    pub additions: u32,
    pub deletions: u32,
    pub truncated: bool,
    pub hunks: Vec<Hunk>,
}

fn parse_range(s: &str) -> u32 {
    // "-12,5" o "+3" -> 12 / 3
    s[1..].split(',').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn strip_prefix_path(p: &str) -> String {
    let p = p.trim_end_matches('\t');
    p.strip_prefix("a/").or_else(|| p.strip_prefix("b/")).unwrap_or(p).to_string()
}

/// Convierte un patch unificado (`git diff`/`git show`) en estructura.
pub fn parse_patch(text: &str) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut in_hunk = false;
    let (mut old_no, mut new_no) = (0u32, 0u32);
    let mut line_count = 0usize;

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let mut f = DiffFile { change: "modified".into(), ..Default::default() };
            // Ruta provisional desde "a/x b/y"; se corrige con +++ / ---.
            if let Some(idx) = rest.find(" b/") {
                f.path = rest[idx + 3..].to_string();
                f.old_path = Some(strip_prefix_path(&rest[..idx]));
            }
            files.push(f);
            in_hunk = false;
            line_count = 0;
            continue;
        }
        let Some(f) = files.last_mut() else { continue };

        if line.starts_with("@@") {
            in_hunk = true;
            let mut it = line.split(' ');
            it.next();
            old_no = it.next().map(parse_range).unwrap_or(0);
            new_no = it.next().map(parse_range).unwrap_or(0);
            if !f.truncated {
                f.hunks.push(Hunk { header: line.to_string(), lines: Vec::new() });
            }
            continue;
        }

        if !in_hunk {
            if line.starts_with("new file mode") {
                f.change = "added".into();
            } else if line.starts_with("deleted file mode") {
                f.change = "deleted".into();
            } else if let Some(p) = line.strip_prefix("rename from ") {
                f.change = "renamed".into();
                f.old_path = Some(p.to_string());
            } else if let Some(p) = line.strip_prefix("rename to ") {
                f.path = p.to_string();
            } else if line.starts_with("Binary files") || line.starts_with("GIT binary patch") {
                f.binary = true;
            } else if let Some(p) = line.strip_prefix("+++ ") {
                if p != "/dev/null" {
                    f.path = strip_prefix_path(p);
                }
            } else if let Some(p) = line.strip_prefix("--- ") {
                if p != "/dev/null" && f.path.is_empty() {
                    f.path = strip_prefix_path(p);
                }
            }
            continue;
        }

        let (kind, text) = match line.as_bytes().first() {
            Some(b'+') => (LineKind::Add, &line[1..]),
            Some(b'-') => (LineKind::Del, &line[1..]),
            Some(b' ') => (LineKind::Context, &line[1..]),
            Some(b'\\') => (LineKind::Meta, line),
            None => (LineKind::Context, ""),
            _ => continue,
        };
        let (o, n) = match kind {
            LineKind::Add => {
                f.additions += 1;
                new_no += 1;
                (None, Some(new_no - 1))
            }
            LineKind::Del => {
                f.deletions += 1;
                old_no += 1;
                (Some(old_no - 1), None)
            }
            LineKind::Context => {
                old_no += 1;
                new_no += 1;
                (Some(old_no - 1), Some(new_no - 1))
            }
            LineKind::Meta => (None, None),
        };
        line_count += 1;
        if line_count > MAX_LINES_PER_FILE {
            f.truncated = true;
            continue;
        }
        if let Some(h) = f.hunks.last_mut() {
            h.lines.push(DiffLine { kind, old_no: o, new_no: n, text: text.to_string() });
        }
    }
    for f in &mut files {
        if f.old_path.as_deref() == Some(f.path.as_str()) && f.change != "renamed" {
            f.old_path = None;
        }
    }
    files
}

/// Diff de un archivo del área de trabajo.
/// `staged`: compara índice vs HEAD. `untracked`: archivo nuevo sin seguimiento.
pub fn worktree_file(repo: &Repo, path: &str, staged: bool, untracked: bool) -> Result<Vec<DiffFile>> {
    worktree_file_ctx(repo, path, staged, untracked, None)
}

/// Igual que `worktree_file`, con líneas de contexto opcionales (archivo completo = un número grande).
pub fn worktree_file_ctx(
    repo: &Repo,
    path: &str,
    staged: bool,
    untracked: bool,
    context: Option<u32>,
) -> Result<Vec<DiffFile>> {
    let u = format!("-U{}", context.unwrap_or(3));
    let out = if untracked {
        // --no-index sale con código 1 cuando hay diferencias.
        repo.run_env(&["diff", "--no-index", "--", "/dev/null", path], &Vec::new(), &[0, 1])?
    } else if staged {
        repo.run(&["diff", "--cached", "-M", &u, "--", path])?
    } else {
        repo.run(&["diff", "-M", &u, "--", path])?
    };
    let mut files = parse_patch(&out);
    if untracked {
        for f in &mut files {
            f.path = path.to_string();
            f.old_path = None;
            f.change = "added".into();
        }
    }
    Ok(files)
}

/// Diff entre dos revisiones arbitrarias (`a..b` o `a...b`).
pub fn range(repo: &Repo, spec: &str) -> Result<Vec<DiffFile>> {
    Ok(parse_patch(&repo.run(&["diff", "-M", spec, "--"])?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_patch() {
        let p = "diff --git a/foo.txt b/foo.txt\nindex 1..2 100644\n--- a/foo.txt\n+++ b/foo.txt\n@@ -1,3 +1,3 @@ fn x\n a\n-b\n+c\n d\ndiff --git a/new.rs b/new.rs\nnew file mode 100644\n--- /dev/null\n+++ b/new.rs\n@@ -0,0 +1 @@\n+hola\n\\ No newline at end of file\n";
        let f = parse_patch(p);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].path, "foo.txt");
        assert_eq!((f[0].additions, f[0].deletions), (1, 1));
        assert_eq!(f[0].hunks[0].lines[2].new_no, Some(2));
        assert_eq!(f[1].change, "added");
        assert_eq!(f[1].hunks[0].lines.len(), 2);
    }

    #[test]
    fn parses_rename() {
        let p = "diff --git a/old.rs b/new.rs\nsimilarity index 100%\nrename from old.rs\nrename to new.rs\n";
        let f = parse_patch(p);
        assert_eq!(f[0].change, "renamed");
        assert_eq!(f[0].path, "new.rs");
        assert_eq!(f[0].old_path.as_deref(), Some("old.rs"));
    }
}
