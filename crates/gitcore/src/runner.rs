use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::{Error, Result};

/// Localiza el binario de git. Las apps de macOS abiertas desde Finder no
/// heredan el PATH de la terminal, así que probamos rutas conocidas primero.
pub fn git_binary() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        if let Ok(p) = std::env::var("TREELINE_GIT") {
            return PathBuf::from(p);
        }
        for c in ["/opt/homebrew/bin/git", "/usr/local/bin/git", "/usr/bin/git"] {
            if Path::new(c).exists() {
                return PathBuf::from(c);
            }
        }
        PathBuf::from("git")
    })
}

/// Variables de entorno adicionales (p. ej. credenciales de cuentas).
pub type Env = Vec<(String, String)>;

/// Un repositorio abierto (ruta de trabajo).
#[derive(Debug, Clone)]
pub struct Repo {
    pub path: PathBuf,
}

fn base_command(cwd: &Path, env: &Env) -> Command {
    let mut cmd = Command::new(git_binary());
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        // Nunca pedir usuario/clave por terminal: no hay terminal.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("LC_ALL", "C")
        // Leer el estado no debe reescribir el índice (evita bucles con el observador de archivos).
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(["-c", "core.quotePath=false", "-c", "color.ui=false"]);
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        cmd.env(
            "GIT_SSH_COMMAND",
            "ssh -o BatchMode=yes -o StrictHostKeyChecking=accept-new",
        );
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd
}

fn describe_failure(args: &[&str], stderr: &str, stdout: &str) -> Error {
    let msg = if !stderr.trim().is_empty() { stderr.trim() } else { stdout.trim() };
    let cmd = args.iter().take(2).cloned().collect::<Vec<_>>().join(" ");
    Error(format!("git {cmd}: {msg}"))
}

impl Repo {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Repo { path: path.into() }
    }

    /// Abre un repo a partir de cualquier carpeta dentro de él.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if !path.is_dir() {
            return Err(Error::msg(format!("Folder does not exist: {}", path.display())));
        }
        let out = Repo::new(path)
            .run(&["rev-parse", "--show-toplevel"])
            .map_err(|_| Error::msg("That folder is not a Git repository"))?;
        Ok(Repo::new(out.trim()))
    }

    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }

    /// Ejecuta git y devuelve stdout; falla si el código de salida no es 0.
    pub fn run(&self, args: &[&str]) -> Result<String> {
        self.run_env(args, &Vec::new(), &[0])
    }

    /// Ejecuta git aceptando los códigos de salida indicados.
    pub fn run_env(&self, args: &[&str], env: &Env, ok_codes: &[i32]) -> Result<String> {
        let out = base_command(&self.path, env).args(args).output().map_err(|e| {
            Error(format!("Could not run git ({}): {e}", git_binary().display()))
        })?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let code = out.status.code().unwrap_or(-1);
        if ok_codes.contains(&code) {
            Ok(stdout)
        } else {
            Err(describe_failure(args, &String::from_utf8_lossy(&out.stderr), &stdout))
        }
    }

    /// Ejecuta git pasando `input` por stdin (p. ej. `git apply`).
    pub fn run_stdin(&self, args: &[&str], input: &str) -> Result<String> {
        use std::io::Write;
        let mut child = base_command(&self.path, &Vec::new())
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error(format!("Could not run git: {e}")))?;
        child.stdin.take().expect("stdin").write_all(input.as_bytes())?;
        let out = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() {
            Ok(stdout)
        } else {
            Err(describe_failure(args, &String::from_utf8_lossy(&out.stderr), &stdout))
        }
    }

    /// Ejecuta un comando de red mostrando el progreso línea a línea
    /// (git escribe el progreso en stderr usando `\r`).
    pub fn run_streaming(
        &self,
        args: &[&str],
        env: &Env,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<String> {
        run_streaming_in(&self.path, args, env, on_line)
    }
}

pub fn run_streaming_in(
    cwd: &Path,
    args: &[&str],
    env: &Env,
    on_line: &mut dyn FnMut(&str),
) -> Result<String> {
    let mut child = base_command(cwd, env)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error(format!("Could not run git: {e}")))?;

    // stdout en un hilo aparte para no bloquear.
    let mut stdout = child.stdout.take().expect("stdout");
    let out_handle = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });

    let mut err_text = String::new();
    let mut reader = BufReader::new(child.stderr.take().expect("stderr"));
    let mut buf = [0u8; 4096];
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\n' || b == b'\r' {
                if !pending.is_empty() {
                    let line = String::from_utf8_lossy(&pending).into_owned();
                    on_line(&line);
                    if b == b'\n' {
                        err_text.push_str(&line);
                        err_text.push('\n');
                    }
                    pending.clear();
                }
            } else {
                pending.push(b);
            }
        }
    }
    if !pending.is_empty() {
        let line = String::from_utf8_lossy(&pending).into_owned();
        on_line(&line);
        err_text.push_str(&line);
    }
    let status = child.wait()?;
    let stdout = out_handle.join().unwrap_or_default();
    if status.success() {
        Ok(format!("{stdout}{err_text}"))
    } else {
        Err(describe_failure(args, &err_text, &stdout))
    }
}
