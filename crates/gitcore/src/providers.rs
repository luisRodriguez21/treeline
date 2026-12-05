//! Listado de repos en GitHub y GitLab con un token personal.

use serde::{Deserialize, Serialize};

use crate::settings::{Account, ProviderKind};
use crate::{Error, Result};

const UA: &str = "Treeline/0.1";
const MAX_PAGES: u32 = 10; // hasta 1000 repos

#[derive(Debug, Clone, Serialize)]
pub struct ProviderRepo {
    pub full_name: String,
    pub description: Option<String>,
    pub private: bool,
    pub https_url: String,
    pub ssh_url: String,
    pub default_branch: Option<String>,
    pub updated_at: Option<String>,
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent(UA).build()?)
}

fn normalize_host(input: &str) -> String {
    input
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string()
}

async fn check(resp: reqwest::Response) -> Result<reqwest::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let body = resp.text().await.unwrap_or_default();
    Err(match status.as_u16() {
        401 => Error::msg("Invalid or expired token (401)"),
        403 => Error::msg(format!("Access denied (403). Check the token's permissions. {body}")),
        _ => Error::msg(format!("Server answered {status}: {body}")),
    })
}

/// Valida el token y construye la cuenta con su nombre de usuario.
/// `host` vacío = github.com / gitlab.com.
pub async fn verify(kind: ProviderKind, host: &str, token: &str) -> Result<Account> {
    let token = token.trim();
    if token.is_empty() {
        return Err(Error::msg("Paste a personal access token"));
    }
    let c = client()?;
    match kind {
        ProviderKind::Github => {
            let host = if host.trim().is_empty() { "github.com".to_string() } else { normalize_host(host) };
            let api_url = if host == "github.com" {
                "https://api.github.com".to_string()
            } else {
                format!("https://{host}/api/v3") // GitHub Enterprise
            };
            #[derive(Deserialize)]
            struct U {
                login: String,
            }
            let u: U = check(
                c.get(format!("{api_url}/user"))
                    .bearer_auth(token)
                    .header("Accept", "application/vnd.github+json")
                    .send()
                    .await?,
            )
            .await?
            .json()
            .await?;
            #[derive(Deserialize)]
            struct E {
                email: String,
                verified: bool,
            }
            let emails: Vec<String> = match c
                .get(format!("{api_url}/user/emails"))
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r
                    .json::<Vec<E>>()
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|e| e.verified)
                    .map(|e| e.email)
                    .collect(),
                _ => Vec::new(), // el token no tiene user:email; no es grave
            };
            Ok(Account { id: uuid::Uuid::new_v4().to_string(), kind, host, api_url, username: u.login, emails })
        }
        ProviderKind::Gitlab => {
            let host = if host.trim().is_empty() { "gitlab.com".to_string() } else { normalize_host(host) };
            let api_url = format!("https://{host}/api/v4");
            #[derive(Deserialize)]
            struct U {
                username: String,
                email: Option<String>,
            }
            let u: U = check(
                c.get(format!("{api_url}/user")).header("PRIVATE-TOKEN", token).send().await?,
            )
            .await?
            .json()
            .await?;
            #[derive(Deserialize)]
            struct E {
                email: String,
                confirmed_at: Option<String>,
            }
            let mut emails: Vec<String> = match c.get(format!("{api_url}/user/emails")).header("PRIVATE-TOKEN", token).send().await {
                Ok(r) if r.status().is_success() => r
                    .json::<Vec<E>>()
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|e| e.confirmed_at.is_some())
                    .map(|e| e.email)
                    .collect(),
                _ => Vec::new(),
            };
            if let Some(e) = u.email.filter(|e| !e.is_empty()) {
                if !emails.contains(&e) {
                    emails.insert(0, e);
                }
            }
            Ok(Account { id: uuid::Uuid::new_v4().to_string(), kind, host, api_url, username: u.username, emails })
        }
    }
}

pub async fn list_repos(acc: &Account, token: &str) -> Result<Vec<ProviderRepo>> {
    let c = client()?;
    let mut all = Vec::new();
    for page in 1..=MAX_PAGES {
        let batch = match acc.kind {
            ProviderKind::Github => {
                #[derive(Deserialize)]
                struct R {
                    full_name: String,
                    description: Option<String>,
                    private: bool,
                    clone_url: String,
                    ssh_url: String,
                    default_branch: Option<String>,
                    pushed_at: Option<String>,
                }
                let rs: Vec<R> = check(
                    c.get(format!("{}/user/repos", acc.api_url))
                        .bearer_auth(token)
                        .header("Accept", "application/vnd.github+json")
                        .query(&[
                            ("per_page", "100"),
                            ("page", &page.to_string()),
                            ("sort", "pushed"),
                            ("affiliation", "owner,collaborator,organization_member"),
                        ])
                        .send()
                        .await?,
                )
                .await?
                .json()
                .await?;
                rs.into_iter()
                    .map(|r| ProviderRepo {
                        full_name: r.full_name,
                        description: r.description,
                        private: r.private,
                        https_url: r.clone_url,
                        ssh_url: r.ssh_url,
                        default_branch: r.default_branch,
                        updated_at: r.pushed_at,
                    })
                    .collect::<Vec<_>>()
            }
            ProviderKind::Gitlab => {
                #[derive(Deserialize)]
                struct R {
                    path_with_namespace: String,
                    description: Option<String>,
                    visibility: Option<String>,
                    http_url_to_repo: String,
                    ssh_url_to_repo: String,
                    default_branch: Option<String>,
                    last_activity_at: Option<String>,
                }
                let rs: Vec<R> = check(
                    c.get(format!("{}/projects", acc.api_url))
                        .header("PRIVATE-TOKEN", token)
                        .query(&[
                            ("membership", "true"),
                            ("per_page", "100"),
                            ("page", &page.to_string()),
                            ("order_by", "last_activity_at"),
                            ("simple", "true"),
                        ])
                        .send()
                        .await?,
                )
                .await?
                .json()
                .await?;
                rs.into_iter()
                    .map(|r| ProviderRepo {
                        full_name: r.path_with_namespace,
                        description: r.description,
                        private: r.visibility.as_deref() != Some("public"),
                        https_url: r.http_url_to_repo,
                        ssh_url: r.ssh_url_to_repo,
                        default_branch: r.default_branch,
                        updated_at: r.last_activity_at,
                    })
                    .collect::<Vec<_>>()
            }
        };
        let done = batch.len() < 100;
        all.extend(batch);
        if done {
            break;
        }
    }
    Ok(all)
}
