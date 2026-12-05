<p align="center">
  <img src="docs/banner.png" alt="Treeline, a fast, focused Git client for macOS" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/macOS-12%2B-111318?style=for-the-badge&logo=apple&logoColor=white" alt="macOS">
  <img src="https://img.shields.io/badge/Rust-backend-111318?style=for-the-badge&logo=rust&logoColor=FF8A3D" alt="Rust">
  <img src="https://img.shields.io/badge/Tauri-2-111318?style=for-the-badge&logo=tauri&logoColor=24C8DB" alt="Tauri 2">
  <img src="https://img.shields.io/badge/Svelte-5-111318?style=for-the-badge&logo=svelte&logoColor=FF3E00" alt="Svelte 5">
</p>

<p align="center">
  <b>See every branch. Stage by hunk. Resolve conflicts. Push.</b><br>
  A native, lightweight Git client that does the everyday work and stays out of your way.
</p>

<p align="center">
  <a href="#-features">Features</a> ·
  <a href="#-screenshots">Screenshots</a> ·
  <a href="#-install">Install</a> ·
  <a href="#-built-to-be-safe">Safety</a> ·
  <a href="#-roadmap">Roadmap</a>
</p>

---

## ✨ Why Treeline

Most Git GUIs try to do everything. Treeline focuses on what you do fifty times a day: checking
what changed, seeing what your teammates pushed, knowing where every remote stands, and
shipping clean commits.

- **Native and light.** Built on Tauri 2 and Rust. A few MB, starts instantly, no Electron.
- **Your Git, untouched.** It runs the `git` already on your Mac, so your SSH keys, Keychain
  logins, hooks and config just work.
- **Every remote at a glance.** `origin`, `heroku`, `upstream`, anything. A remote that fails is
  flagged with the reason and never blocks the others.

## 🚀 Features

<table>
<tr>
<td width="50%" valign="top">

### 🌳 See
- Commit graph of every branch, remote and tag, with author avatars
- Branch labels that tell you what's current, local or remote
- Stashes drawn right where they belong in history
- Ahead / behind counts for every local branch, and incoming commits you haven't pulled marked with ↓
- Commit details: message, author, parents, changed files
- Auto-fetch on open and every 5 minutes, live refresh on file changes
- Repo tabs and recent repositories

</td>
<td width="50%" valign="top">

### 🛠 Work
- Stage, unstage or discard by file **or by hunk**
- Unified and side-by-side diffs with intra-line highlights
- Commit and amend, with a 72-character summary guide
- Pull (merge, rebase or fast-forward only) and push to any remote
- Create and switch branches, stash and pop
- Clone from GitHub, GitLab.com, self-managed GitLab or any URL
- Per-repo or global commit identity

</td>
</tr>
</table>

### 🧩 Conflict editor

Version **A** and version **B** side by side, the result below. Tick one side or both for each
conflict; when you pick both, they land in the order you ticked them. Need something in between?
Edit that part by hand. **Save** writes the file and stages it. You decide when to commit.

## 📸 Screenshots

<p align="center"><img src="docs/graph.png" alt="Commit graph with branches, remotes and pending changes"></p>
<p align="center"><sub>Every branch and remote at a glance. Your work in progress sits right on top of your branch, and anything above it is new work from your team you haven't pulled yet (marked ↓).</sub></p>

<p align="center"><img src="docs/incoming.png" alt="Details of an incoming commit"></p>
<p align="center"><sub>Click an incoming commit to see what a teammate pushed before you pull it.</sub></p>

<p align="center"><img src="docs/conflicts.png" alt="Conflict editor with A, B and output panes"></p>
<p align="center"><sub>Resolving a merge conflict: take A, B, or both in the order you choose.</sub></p>

<p align="center"><img src="docs/diff.png" alt="Side-by-side diff with hunk staging"></p>
<p align="center"><sub>Side-by-side diff with intra-line highlights and per-hunk stage and discard.</sub></p>

<p align="center"><img src="docs/home.png" alt="Home screen" width="80%"></p>
<p align="center"><sub>Open, clone or create a repository, connect GitHub or GitLab, and set your commit identity.</sub></p>

## 📦 Install

Treeline isn't on the App Store yet, so you build it once on your Mac. It takes a few minutes the first time.

**1. Install the tools (once)**

```bash
xcode-select --install                                           # git + Apple compilers
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Rust
brew install node                                                # Node 20+ (or from nodejs.org)
```

Open a new terminal afterwards (or run `source "$HOME/.cargo/env"`) so `cargo` is found.

**2. Build and install the app**

```bash
git clone https://github.com/luisRodriguez21/treeline.git
cd treeline
npm install
npm run install:mac
```

That builds `Treeline.app` and copies it to **Applications**. Open it from Launchpad or Spotlight
like any other app and keep it in the Dock. You don't need the terminal open anymore.

To update later: `git pull && npm run install:mac`.

> Want a `.dmg` to share instead? Run `npm run build:mac`; it ends up in
> `target/release/bundle/dmg/`. The app isn't signed with an Apple Developer ID, so on another Mac
> the first launch needs right-click → **Open** (or *System Settings → Privacy & Security → Open Anyway*).

## 🛠 Development

```bash
npm install
npm run tauri dev       # hot-reloading dev build
cargo test -p gitcore   # Git core tests
npm run check           # type check the UI
```

## 🔑 Connecting GitHub and GitLab

From the home screen, choose **Connect GitHub** or **Connect GitLab**. The *Create token* button opens
the provider's page with the right permissions already ticked; generate the token, copy it and paste it in.
It's used to list your repositories, clone private ones, and as an HTTPS fallback after your own
SSH keys and Keychain logins. Heroku needs nothing extra: it's a normal Git remote that uses what
`heroku login` saved.

## 🔒 Built to be safe

| | |
|---|---|
| 🔑 **Tokens** | Stored only in the macOS Keychain. Never in files, logs or remote URLs. Tokens inside remote URLs are masked. |
| 🧱 **No shell** | Git always runs with an argument list, never through a shell, with `GIT_TERMINAL_PROMPT=0`. |
| 🚦 **One at a time** | Only one write operation runs per repository. |
| ✋ **Nothing automatic** | No automatic commits, merges or pushes. |
| ⚠️ **Confirmations** | Discarding changes, deleting stashes or branches, and force pushes always ask first. |
| 🛡 **Protected files** | `.env`, logs and key files are skipped by *Stage all*, and staging one asks first. |

## 🗂 Project layout

```
crates/gitcore   Git operations: status, diff, log, branches, stash, remotes, conflicts, accounts
src-tauri        Tauri commands and the file watcher
src              Svelte 5 interface
```

## 🧭 Roadmap

- [x] Graph, branches, remotes, stashes
- [x] Hunk staging, commit, amend, pull, push
- [x] Conflict editor
- [x] Clone from GitHub and GitLab
- [ ] One-click sign-in (GitHub device flow, GitLab OAuth)
- [ ] Compare any two branches and bring selected files into your working tree
- [ ] Blame, file history and search
- [ ] Pull requests and merge requests
- [ ] Undo

## 🤝 Contributing

Issues and pull requests are welcome. Please run `cargo test -p gitcore` and `npm run check`
before opening a PR.
