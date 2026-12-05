//! Preferencias persistentes (JSON) y tokens (Llavero de macOS).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Result;

const KEYRING_SERVICE: &str = "Treeline";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Github,
    Gitlab,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub kind: ProviderKind,
    /// Host web, p. ej. `github.com` o `gitlab.miempresa.com`.
    pub host: String,
    /// URL base de la API, p. ej. `https://api.github.com` o `https://gitlab.com/api/v4`.
    pub api_url: String,
    pub username: String,
    /// Correos verificados de la cuenta (para avisar antes del commit).
    #[serde(default)]
    pub emails: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Settings {
    #[serde(default)]
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub recent_repos: Vec<String>,
    #[serde(default)]
    pub clone_dir: Option<String>,
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(config_dir: &Path) -> Self {
        Store { path: config_dir.join("settings.json") }
    }

    pub fn load(&self) -> Settings {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, s: &Settings) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&self.path, serde_json::to_string_pretty(s)?)?;
        Ok(())
    }

    pub fn add_recent(&self, repo_path: &str) -> Result<Settings> {
        let mut s = self.load();
        s.recent_repos.retain(|p| p != repo_path);
        s.recent_repos.insert(0, repo_path.to_string());
        s.recent_repos.truncate(15);
        self.save(&s)?;
        Ok(s)
    }

    pub fn remove_recent(&self, repo_path: &str) -> Result<Settings> {
        let mut s = self.load();
        s.recent_repos.retain(|p| p != repo_path);
        self.save(&s)?;
        Ok(s)
    }

    pub fn set_clone_dir(&self, dir: &str) -> Result<()> {
        let mut s = self.load();
        s.clone_dir = Some(dir.to_string());
        self.save(&s)
    }

    pub fn upsert_account(&self, acc: Account, token: &str) -> Result<Settings> {
        let mut s = self.load();
        // Una cuenta por (proveedor, host, usuario).
        if let Some(old) = s
            .accounts
            .iter()
            .find(|a| a.kind == acc.kind && a.host == acc.host && a.username == acc.username)
            .cloned()
        {
            let _ = delete_token(&old.id);
            s.accounts.retain(|a| a.id != old.id);
        }
        set_token(&acc.id, token)?;
        s.accounts.push(acc);
        self.save(&s)?;
        Ok(s)
    }

    pub fn remove_account(&self, id: &str) -> Result<Settings> {
        let mut s = self.load();
        s.accounts.retain(|a| a.id != id);
        let _ = delete_token(id);
        self.save(&s)?;
        Ok(s)
    }
}

pub fn set_token(account_id: &str, token: &str) -> Result<()> {
    keyring::Entry::new(KEYRING_SERVICE, account_id)?.set_password(token)?;
    Ok(())
}

pub fn get_token(account_id: &str) -> Result<String> {
    Ok(keyring::Entry::new(KEYRING_SERVICE, account_id)?.get_password()?)
}

pub fn delete_token(account_id: &str) -> Result<()> {
    keyring::Entry::new(KEYRING_SERVICE, account_id)?.delete_credential()?;
    Ok(())
}
