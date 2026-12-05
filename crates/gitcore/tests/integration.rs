//! Pruebas de punta a punta contra repos temporales (un "remoto" bare local).

use std::path::Path;
use std::process::Command;

use gitcore::{branches, diff, log, remote_ops, stash, status, Repo};

fn sh(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn setup_identity(dir: &Path) {
    sh(dir, &["config", "user.name", "Test"]);
    sh(dir, &["config", "user.email", "test@example.com"]);
}

#[test]
fn full_flow() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let bare = root.join("remote.git");
    sh(root, &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);

    // Clonar (repo vacío) con nuestra función.
    let mut lines = Vec::new();
    let a = remote_ops::clone(bare.to_str().unwrap(), root, "a", &vec![], &mut |l| lines.push(l.to_string())).unwrap();
    setup_identity(&a);
    let repo = Repo::open(&a).unwrap();
    assert!(log::graph(&repo, 100).unwrap().is_empty());

    // Cambios, staging y commit.
    std::fs::write(a.join("hola.txt"), "uno\n").unwrap();
    let st = status::status(&repo).unwrap();
    assert_eq!(st.untracked.len(), 1);
    let d = diff::worktree_file(&repo, "hola.txt", false, true).unwrap();
    assert_eq!(d[0].additions, 1);
    status::stage(&repo, &["hola.txt".into()]).unwrap();
    status::unstage(&repo, &["hola.txt".into()]).unwrap(); // sin HEAD aún
    status::stage_all(&repo).unwrap();
    assert_eq!(status::status(&repo).unwrap().staged.len(), 1);
    status::commit(&repo, "primer commit", "", false).unwrap();

    // Push que publica la rama y fija el seguimiento.
    remote_ops::push(&repo, None, &vec![], &mut |_| {}).unwrap();
    let st = status::status(&repo).unwrap();
    assert_eq!(st.upstream.as_deref(), Some("origin/main"));

    // Otro desarrollador ("b") sube cambios.
    let b = root.join("b");
    sh(root, &["clone", "-q", bare.to_str().unwrap(), b.to_str().unwrap()]);
    setup_identity(&b);
    std::fs::write(b.join("hola.txt"), "uno\ndos\n").unwrap();
    sh(&b, &["commit", "-qam", "cambio de b"]);
    sh(&b, &["switch", "-qc", "feature"]);
    sh(&b, &["push", "-q", "origin", "main", "feature"]);

    // Fetch y ver lo que viene.
    remote_ops::fetch(&repo, None, &vec![], &mut |_| {}).unwrap();
    let inc = remote_ops::incoming(&repo, None).unwrap();
    assert_eq!(inc.target, "origin/main");
    assert_eq!(inc.incoming.len(), 1);
    assert_eq!(inc.incoming[0].subject, "cambio de b");
    assert_eq!(inc.files[0].additions, 1);

    // Ramas y remotos.
    let br = branches::list(&repo).unwrap();
    assert_eq!(br.local[0].behind, 1);
    let origin = &br.remotes[0];
    assert_eq!(origin.name, "origin");
    assert!(origin.branches.iter().any(|b| b.name == "feature"));

    // Stash.
    std::fs::write(a.join("hola.txt"), "uno\nlocal\n").unwrap();
    stash::push(&repo, "wip", false).unwrap();
    let sl = stash::list(&repo).unwrap();
    assert_eq!(sl.len(), 1);
    assert!(sl[0].message.contains("wip"));
    assert_eq!(stash::show(&repo, 0).unwrap().len(), 1);

    // Pull y después pop del stash.
    remote_ops::pull(&repo, None, None, "ff-only", &vec![], &mut |_| {}).unwrap();
    assert_eq!(status::status(&repo).unwrap().behind, 0);
    stash::apply(&repo, 0).ok(); // puede conflictuar; solo verificamos que no explote
    sh(&a, &["reset", "--hard", "-q"]);
    stash::drop(&repo, 0).unwrap();

    // Rama remota -> local.
    branches::checkout_remote(&repo, "origin/feature", "feature").unwrap();
    assert_eq!(status::status(&repo).unwrap().branch.as_deref(), Some("feature"));

    // Grafo y detalle.
    let g = log::graph(&repo, 100).unwrap();
    assert_eq!(g.len(), 2);
    assert!(g[0].refs.iter().any(|r| r.kind == "head"));
    let det = log::details(&repo, &g[0].sha).unwrap();
    assert_eq!(det.files[0].path, "hola.txt");

    // Push a un segundo remoto ("heroku") sin cambiar el seguimiento.
    let heroku = root.join("heroku.git");
    sh(root, &["init", "-q", "--bare", heroku.to_str().unwrap()]);
    sh(&a, &["remote", "add", "heroku", heroku.to_str().unwrap()]);
    remote_ops::push(&repo, Some("heroku"), &vec![], &mut |_| {}).unwrap();
    assert_eq!(status::status(&repo).unwrap().upstream.as_deref(), Some("origin/feature"));
}

#[test]
fn auth_env_shape() {
    use gitcore::settings::{Account, ProviderKind};
    let acc = Account {
        id: "x".into(),
        kind: ProviderKind::Github,
        host: "github.com".into(),
        api_url: "https://api.github.com".into(),
        username: "test-user".into(),
        emails: vec![],
    };
    let env = remote_ops::auth_env(&[(acc, "tok".into())]);
    assert!(env.iter().any(|(k, v)| k.starts_with("GIT_CONFIG_KEY_") && v == "credential.https://github.com.helper"));
    assert!(env.iter().any(|(k, v)| k == "TREELINE_TOKEN_0" && v == "tok"));
}

#[test]
fn hunks_protected_and_discard() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    sh(d, &["init", "-q", "-b", "main"]);
    setup_identity(d);
    let body: String = (1..=30).map(|i| format!("line {i}\n")).collect();
    std::fs::write(d.join("f.txt"), &body).unwrap();
    sh(d, &["add", "."]);
    sh(d, &["commit", "-qm", "init"]);
    let repo = Repo::open(d).unwrap();

    // Dos cambios lejanos -> dos hunks; se pasa solo el primero al stage.
    let edited = body.replace("line 2\n", "line 2 changed\n").replace("line 28\n", "line 28 changed\n");
    std::fs::write(d.join("f.txt"), edited).unwrap();
    let files = diff::worktree_file(&repo, "f.txt", false, false).unwrap();
    assert_eq!(files[0].hunks.len(), 2);
    let h = &files[0].hunks[0];
    let mut patch = String::from("diff --git a/f.txt b/f.txt\n--- a/f.txt\n+++ b/f.txt\n");
    patch.push_str(&h.header);
    patch.push('\n');
    for l in &h.lines {
        let p = match l.kind { diff::LineKind::Add => "+", diff::LineKind::Del => "-", diff::LineKind::Context => " ", diff::LineKind::Meta => "" };
        patch.push_str(p);
        patch.push_str(&l.text);
        patch.push('\n');
    }
    status::apply_patch(&repo, &patch, true, false).unwrap();
    let staged = diff::worktree_file(&repo, "f.txt", true, false).unwrap();
    assert_eq!(staged[0].hunks.len(), 1);
    assert_eq!(diff::worktree_file(&repo, "f.txt", false, false).unwrap()[0].hunks.len(), 1);

    // Stage all salta .env.
    std::fs::write(d.join(".env"), "SECRET=1\n").unwrap();
    std::fs::write(d.join("ok.txt"), "x\n").unwrap();
    let skipped = status::stage_all(&repo).unwrap();
    assert_eq!(skipped, vec![".env".to_string()]);
    let st = status::status(&repo).unwrap();
    assert!(st.untracked.iter().any(|f| f.path == ".env" && f.protected));

    // Descartar: archivo nuevo sin seguimiento.
    status::discard(&repo, &[], &[".env".into()]).unwrap();
    assert!(!d.join(".env").exists());

    // Commit con descripción y amend.
    status::commit(&repo, "Resumen", "Detalle", false).unwrap();
    status::commit(&repo, "Resumen 2", "", true).unwrap();
    assert_eq!(status::last_message(&repo).unwrap(), "Resumen 2");
    assert_eq!(status::identity(&repo).email, "test@example.com");
}

#[test]
fn resolve_merge_conflict() {
    use gitcore::conflict::{self, Chunk};
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    sh(d, &["init", "-q", "-b", "main"]);
    setup_identity(d);
    std::fs::write(d.join("f.txt"), "a\nb\nc\n").unwrap();
    sh(d, &["add", "."]);
    sh(d, &["commit", "-qm", "base"]);
    sh(d, &["switch", "-qc", "feature"]);
    std::fs::write(d.join("f.txt"), "a\nB-feature\nc\n").unwrap();
    sh(d, &["commit", "-qam", "feature"]);
    sh(d, &["switch", "-q", "main"]);
    std::fs::write(d.join("f.txt"), "a\nB-main\nc\n").unwrap();
    sh(d, &["commit", "-qam", "main"]);
    let _ = Command::new("git").current_dir(d).args(["merge", "-q", "feature"]).output();

    let repo = Repo::open(d).unwrap();
    assert_eq!(status::status(&repo).unwrap().conflicted.len(), 1);
    let f = conflict::load(&repo, "f.txt").unwrap();
    assert!(f.has_markers);
    assert_eq!(f.ours.label, "main");
    assert_eq!(f.theirs.label, "feature");
    assert!(f.chunks.iter().any(|c| matches!(c, Chunk::Conflict { ours, theirs, .. } if ours == &vec!["B-main".to_string()] && theirs == &vec!["B-feature".to_string()])));
    assert!(conflict::pending_message(&repo).unwrap().starts_with("Merge branch 'feature'"));
    assert!(conflict::load(&repo, "../x").is_err());

    let lines: Vec<String> = ["a", "B-feature", "B-main", "c"].iter().map(|s| s.to_string()).collect();
    conflict::save(&repo, "f.txt", &lines, f.crlf, f.trailing_newline).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("f.txt")).unwrap(), "a\nB-feature\nB-main\nc\n");
    let st = status::status(&repo).unwrap();
    assert!(st.conflicted.is_empty());
    assert_eq!(st.staged.len(), 1);
}
