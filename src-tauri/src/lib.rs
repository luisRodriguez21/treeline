//! Capa Tauri: expone las funciones de `gitcore` como comandos para la interfaz.
//! Todas las llamadas a git corren fuera del hilo principal para no congelar la UI.

use std::path::PathBuf;

use gitcore::settings::{self, Account, ProviderKind, Settings, Store};
use gitcore::{branches, diff, log, providers, remote_ops, stash, status, Error, Repo};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

type CmdResult<T> = Result<T, Error>;

struct AppState {
    config_dir: PathBuf,
    /// Observador del repo activo y su bandera para detener el hilo.
    watcher: std::sync::Mutex<Option<(notify::RecommendedWatcher, std::sync::Arc<std::sync::atomic::AtomicBool>)>>,
}

impl AppState {
    fn store(&self) -> Store {
        Store::new(&self.config_dir)
    }
}

/// Ejecuta trabajo bloqueante (procesos git) en un hilo aparte.
async fn blocking<T, F>(f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> CmdResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| Error::msg(format!("Task interrupted: {e}")))?
}

#[derive(Clone, Serialize)]
struct Progress {
    op: String,
    line: String,
}

fn progress_emitter(app: &AppHandle, op: &str) -> impl FnMut(&str) {
    let app = app.clone();
    let op = op.to_string();
    move |line: &str| {
        let _ = app.emit("git-progress", Progress { op: op.clone(), line: line.to_string() });
    }
}

/// Cuentas con sus tokens, para que git pueda autenticarse por HTTPS.
fn credentials(state: &AppState) -> gitcore::runner::Env {
    let accs: Vec<(Account, String)> = state
        .store()
        .load()
        .accounts
        .into_iter()
        .filter_map(|a| settings::get_token(&a.id).ok().map(|t| (a, t)))
        .collect();
    remote_ops::auth_env(&accs)
}

// ---------- Repos y preferencias ----------

#[derive(Serialize)]
struct RepoInfo {
    path: String,
    name: String,
}

#[tauri::command]
async fn open_repo(state: State<'_, AppState>, path: String) -> CmdResult<RepoInfo> {
    let repo = blocking(move || Repo::open(&path)).await?;
    let p = repo.path.display().to_string();
    state.store().add_recent(&p)?;
    Ok(RepoInfo { name: repo.name(), path: p })
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.store().load()
}

#[tauri::command]
fn remove_recent(state: State<'_, AppState>, path: String) -> CmdResult<Settings> {
    state.store().remove_recent(&path)
}

// ---------- Cambios locales ----------

#[tauri::command]
async fn get_status(repo: String) -> CmdResult<status::Status> {
    blocking(move || status::status(&Repo::new(repo))).await
}

#[tauri::command]
async fn stage(repo: String, paths: Vec<String>) -> CmdResult<()> {
    blocking(move || status::stage(&Repo::new(repo), &paths)).await
}

#[tauri::command]
async fn unstage(repo: String, paths: Vec<String>) -> CmdResult<()> {
    blocking(move || status::unstage(&Repo::new(repo), &paths)).await
}

#[tauri::command]
async fn stage_all(repo: String) -> CmdResult<Vec<String>> {
    blocking(move || status::stage_all(&Repo::new(repo))).await
}

#[tauri::command]
async fn unstage_all(repo: String) -> CmdResult<()> {
    blocking(move || status::unstage_all(&Repo::new(repo))).await
}

#[tauri::command]
async fn commit(repo: String, summary: String, description: String, amend: bool) -> CmdResult<String> {
    blocking(move || status::commit(&Repo::new(repo), &summary, &description, amend)).await
}

#[tauri::command]
async fn last_message(repo: String) -> CmdResult<String> {
    blocking(move || status::last_message(&Repo::new(repo))).await
}

#[tauri::command]
async fn discard(repo: String, paths: Vec<String>, untracked: Vec<String>) -> CmdResult<()> {
    blocking(move || status::discard(&Repo::new(repo), &paths, &untracked)).await
}

#[tauri::command]
async fn apply_patch(repo: String, patch: String, cached: bool, reverse: bool) -> CmdResult<()> {
    blocking(move || status::apply_patch(&Repo::new(repo), &patch, cached, reverse)).await
}

#[tauri::command]
async fn get_identity(repo: String) -> CmdResult<status::Identity> {
    blocking(move || Ok(status::identity(&Repo::new(repo)))).await
}

#[tauri::command]
async fn set_identity(repo: String, name: String, email: String, local: bool) -> CmdResult<()> {
    blocking(move || status::set_identity(&Repo::new(repo), &name, &email, local)).await
}

#[tauri::command]
async fn conflict_file(repo: String, path: String) -> CmdResult<gitcore::conflict::ConflictFile> {
    blocking(move || gitcore::conflict::load(&Repo::new(repo), &path)).await
}

#[tauri::command]
async fn save_resolution(repo: String, path: String, lines: Vec<String>, crlf: bool, trailing_newline: bool) -> CmdResult<()> {
    blocking(move || gitcore::conflict::save(&Repo::new(repo), &path, &lines, crlf, trailing_newline)).await
}

#[tauri::command]
async fn pending_message(repo: String) -> CmdResult<Option<String>> {
    blocking(move || Ok(gitcore::conflict::pending_message(&Repo::new(repo)))).await
}

#[tauri::command]
async fn take_side(repo: String, path: String, side: String) -> CmdResult<()> {
    blocking(move || gitcore::conflict::take_side(&Repo::new(repo), &path, &side)).await
}

#[tauri::command]
async fn init_repo(state: State<'_, AppState>, path: String) -> CmdResult<RepoInfo> {
    let repo = blocking(move || status::init(&path)).await?;
    let p = repo.path.display().to_string();
    state.store().add_recent(&p)?;
    Ok(RepoInfo { name: repo.name(), path: p })
}

#[tauri::command]
async fn fetch_all(app: AppHandle, state: State<'_, AppState>, repo: String) -> CmdResult<Vec<remote_ops::FetchResult>> {
    let env = credentials(&state);
    blocking(move || {
        let mut emit = progress_emitter(&app, "fetch");
        Ok(remote_ops::fetch_each(&Repo::new(repo), &env, &mut emit))
    })
    .await
}

/// Observa la carpeta del repo y avisa a la interfaz (con pausa) cuando algo cambia.
#[tauri::command]
fn watch_repo(app: AppHandle, state: State<'_, AppState>, repo: String) -> CmdResult<()> {
    use notify::{RecursiveMode, Watcher};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let dirty = Arc::new(AtomicBool::new(false));
    let d = dirty.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            let relevant = ev.paths.iter().any(|p| {
                let s = p.to_string_lossy();
                !(s.contains("/.git/objects") || s.contains("/.git/logs") || s.ends_with(".lock")
                    || s.contains("/node_modules/") || s.contains("/target/"))
            });
            if relevant {
                d.store(true, Ordering::Relaxed);
            }
        }
    })
    .map_err(|e| Error::msg(format!("File watcher: {e}")))?;
    watcher
        .watch(std::path::Path::new(&repo), RecursiveMode::Recursive)
        .map_err(|e| Error::msg(format!("File watcher: {e}")))?;
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut slot = state.watcher.lock().unwrap();
        if let Some((_, old_stop)) = slot.take() {
            old_stop.store(true, Ordering::Relaxed);
        }
        *slot = Some((watcher, stop.clone()));
    }
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(800));
            if dirty.swap(false, Ordering::Relaxed) {
                let _ = app.emit("repo-changed", repo.clone());
            }
        }
    });
    Ok(())
}

#[tauri::command]
async fn diff_file(
    repo: String,
    path: String,
    staged: bool,
    untracked: bool,
    context: Option<u32>,
) -> CmdResult<Vec<diff::DiffFile>> {
    blocking(move || diff::worktree_file_ctx(&Repo::new(repo), &path, staged, untracked, context)).await
}

// ---------- Ramas, remotos e historial ----------

#[tauri::command]
async fn get_branches(repo: String) -> CmdResult<branches::Branches> {
    blocking(move || branches::list(&Repo::new(repo))).await
}

#[tauri::command]
async fn checkout(repo: String, name: String) -> CmdResult<()> {
    blocking(move || branches::checkout(&Repo::new(repo), &name)).await
}

#[tauri::command]
async fn checkout_remote(repo: String, remote_branch: String, local_name: String) -> CmdResult<()> {
    blocking(move || branches::checkout_remote(&Repo::new(repo), &remote_branch, &local_name)).await
}

#[tauri::command]
async fn incoming_shas(repo: String) -> CmdResult<Vec<String>> {
    blocking(move || Ok(log::incoming_shas(&Repo::new(repo)))).await
}

#[tauri::command]
async fn get_graph(repo: String, limit: Option<u32>) -> CmdResult<Vec<log::Commit>> {
    blocking(move || log::graph(&Repo::new(repo), limit.unwrap_or(800))).await
}

#[tauri::command]
async fn commit_details(repo: String, sha: String) -> CmdResult<log::CommitDetails> {
    blocking(move || log::details(&Repo::new(repo), &sha)).await
}

#[tauri::command]
async fn create_branch(repo: String, name: String) -> CmdResult<()> {
    blocking(move || {
        Repo::new(repo).run(&["switch", "-c", name.trim()])?;
        Ok(())
    })
    .await
}

/// Abre Terminal.app en la carpeta del repo (macOS).
#[tauri::command]
fn open_terminal(repo: String) -> CmdResult<()> {
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").args(["-a", "Terminal", &repo]).spawn();
    #[cfg(not(target_os = "macos"))]
    let r = std::process::Command::new("x-terminal-emulator").current_dir(&repo).spawn();
    r.map(|_| ()).map_err(|e| Error::msg(format!("Could not open a terminal: {e}")))
}

/// Opens an https page in the default browser (used for "create a token" links).
#[tauri::command]
fn open_url(url: String) -> CmdResult<()> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace()) {
        return Err(Error::msg("Only https links can be opened"));
    }
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(not(target_os = "macos"))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| Error::msg(format!("Could not open the browser: {e}")))
}

// ---------- Stash ----------

#[tauri::command]
async fn stash_list(repo: String) -> CmdResult<Vec<stash::StashEntry>> {
    blocking(move || stash::list(&Repo::new(repo))).await
}

#[tauri::command]
async fn stash_push(repo: String, message: String, include_untracked: bool) -> CmdResult<()> {
    blocking(move || stash::push(&Repo::new(repo), &message, include_untracked)).await
}

#[tauri::command]
async fn stash_apply(repo: String, index: u32) -> CmdResult<()> {
    blocking(move || stash::apply(&Repo::new(repo), index)).await
}

#[tauri::command]
async fn stash_pop(repo: String, index: u32) -> CmdResult<()> {
    blocking(move || stash::pop(&Repo::new(repo), index)).await
}

#[tauri::command]
async fn stash_drop(repo: String, index: u32) -> CmdResult<()> {
    blocking(move || stash::drop(&Repo::new(repo), index)).await
}

#[tauri::command]
async fn stash_show(repo: String, index: u32) -> CmdResult<Vec<diff::DiffFile>> {
    blocking(move || stash::show(&Repo::new(repo), index)).await
}

// ---------- Red ----------

#[tauri::command]
async fn fetch(app: AppHandle, state: State<'_, AppState>, repo: String, remote: Option<String>) -> CmdResult<String> {
    let env = credentials(&state);
    blocking(move || {
        let mut emit = progress_emitter(&app, "fetch");
        remote_ops::fetch(&Repo::new(repo), remote.as_deref(), &env, &mut emit)
    })
    .await
}

#[tauri::command]
async fn pull(
    app: AppHandle,
    state: State<'_, AppState>,
    repo: String,
    remote: Option<String>,
    branch: Option<String>,
    mode: String,
) -> CmdResult<String> {
    let env = credentials(&state);
    blocking(move || {
        let mut emit = progress_emitter(&app, "pull");
        remote_ops::pull(&Repo::new(repo), remote.as_deref(), branch.as_deref(), &mode, &env, &mut emit)
    })
    .await
}

#[tauri::command]
async fn push(app: AppHandle, state: State<'_, AppState>, repo: String, remote: Option<String>) -> CmdResult<String> {
    let env = credentials(&state);
    blocking(move || {
        let mut emit = progress_emitter(&app, "push");
        remote_ops::push(&Repo::new(repo), remote.as_deref(), &env, &mut emit)
    })
    .await
}

#[tauri::command]
async fn get_incoming(repo: String, target: Option<String>) -> CmdResult<remote_ops::Incoming> {
    blocking(move || remote_ops::incoming(&Repo::new(repo), target.as_deref())).await
}

// ---------- Cuentas GitHub / GitLab y clonado ----------

#[tauri::command]
async fn add_account(state: State<'_, AppState>, kind: ProviderKind, host: String, token: String) -> CmdResult<Settings> {
    let acc = providers::verify(kind, &host, &token).await?;
    state.store().upsert_account(acc, token.trim())
}

#[tauri::command]
fn remove_account(state: State<'_, AppState>, id: String) -> CmdResult<Settings> {
    state.store().remove_account(&id)
}

#[tauri::command]
async fn list_account_repos(state: State<'_, AppState>, id: String) -> CmdResult<Vec<providers::ProviderRepo>> {
    let acc = state
        .store()
        .load()
        .accounts
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| Error::msg("Account not found"))?;
    let token = settings::get_token(&acc.id)?;
    providers::list_repos(&acc, &token).await
}

#[tauri::command]
async fn clone_repo(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    parent: String,
    name: String,
) -> CmdResult<RepoInfo> {
    let env = credentials(&state);
    let store = state.store();
    store.set_clone_dir(&parent)?;
    let path = blocking(move || {
        let mut emit = progress_emitter(&app, "clone");
        remote_ops::clone(&url, std::path::Path::new(&parent), &name, &env, &mut emit)
    })
    .await?;
    let repo = Repo::open(&path)?;
    let p = repo.path.display().to_string();
    store.add_recent(&p)?;
    Ok(RepoInfo { name: repo.name(), path: p })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            app.manage(AppState { config_dir, watcher: Default::default() });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_repo,
            conflict_file,
            save_resolution,
            take_side,
            pending_message,
            get_settings,
            remove_recent,
            get_status,
            stage,
            unstage,
            stage_all,
            unstage_all,
            commit,
            last_message,
            create_branch,
            open_terminal,
            open_url,
            discard,
            apply_patch,
            get_identity,
            set_identity,
            init_repo,
            fetch_all,
            watch_repo,
            diff_file,
            get_branches,
            checkout,
            checkout_remote,
            get_graph,
            incoming_shas,
            commit_details,
            stash_list,
            stash_push,
            stash_apply,
            stash_pop,
            stash_drop,
            stash_show,
            fetch,
            pull,
            push,
            get_incoming,
            add_account,
            remove_account,
            list_account_repos,
            clone_repo,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Treeline");
}
