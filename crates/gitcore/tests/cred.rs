use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn helper_returns_token() {
    use gitcore::settings::{Account, ProviderKind};
    let acc = Account {
        id: "x".into(),
        kind: ProviderKind::Gitlab,
        host: "gitlab.example.com".into(),
        api_url: String::new(),
        username: "luis".into(),
        emails: vec![],
    };
    let env = gitcore::remote_ops::auth_env(&[(acc, "s3cr3t".into())]);
    let mut c = Command::new("git");
    c.args(["credential", "fill"]).stdin(Stdio::piped()).stdout(Stdio::piped()).env("GIT_TERMINAL_PROMPT", "0");
    for (k, v) in &env {
        c.env(k, v);
    }
    let mut ch = c.spawn().unwrap();
    ch.stdin.take().unwrap().write_all(b"protocol=https\nhost=gitlab.example.com\n\n").unwrap();
    let out = String::from_utf8(ch.wait_with_output().unwrap().stdout).unwrap();
    assert!(out.contains("username=luis"), "{out}");
    assert!(out.contains("password=s3cr3t"), "{out}");
}
