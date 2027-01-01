#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod clients;
mod game;
mod install;
mod microsoft;

use anyhow::{ensure, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::Manager;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Instance {
    id: String,
    name: String,
    version: String,
    loader: String,
    #[serde(default)]
    build: String,
    ram: u16,
    distance: u16,
    lod: u16,
    art: u8,
}
fn identifier(text: &str) -> Result<&str> {
    ensure!(
        !text.is_empty()
            && text.len() <= 96
            && text.starts_with(|c: char| c.is_ascii_alphanumeric())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
            && !text.contains("..")
            && !text.ends_with('.'),
        "ID atau versi tidak valid."
    );
    Ok(text)
}
fn check_id(id: &str) -> Result<()> {
    ensure!(
        id.len() == 36 && Uuid::parse_str(id).is_ok(),
        "ID instance tidak valid."
    );
    Ok(())
}
impl Instance {
    fn validate(&self) -> Result<()> {
        check_id(&self.id)?;
        identifier(&self.version)?;
        if !self.build.is_empty() {
            identifier(&self.build)?;
        }
        ensure!(
            matches!(
                self.loader.as_str(),
                "fabric" | "forge" | "neoforge" | "vanilla" | "quilt"
            ),
            "Loader tidak didukung."
        );
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 64
                && !self.name.contains(char::is_control),
            "Nama instance tidak valid."
        );
        ensure!(
            (1..=32).contains(&self.ram)
                && (2..=32).contains(&self.distance)
                && (self.lod == 0 || (32..=100).contains(&self.lod)),
            "Periksa RAM dan jarak pandang."
        );
        Ok(())
    }
}

type Status = Arc<Mutex<String>>;
fn progress(status: &Status, text: impl Into<String>) {
    *status.lock().unwrap() = text.into();
}

struct Core {
    root: PathBuf,
    http: Client,
    status: Status,
    work: tokio::sync::Mutex<()>,
    session: Mutex<Option<account::Session>>,
    login: Mutex<Option<account::Login>>,
}
impl Core {
    fn new(root: PathBuf) -> Self {
        Self {
            root,
            http: Client::builder()
                .user_agent(concat!(
                    "SentryLauncher/",
                    env!("CARGO_PKG_VERSION"),
                    " (Windows desktop; Modrinth client)"
                ))
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(60))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap(),
            status: Default::default(),
            work: Default::default(),
            session: Default::default(),
            login: Default::default(),
        }
    }
    fn instance(&self, id: &str) -> Result<PathBuf> {
        check_id(id)?;
        Ok(self
            .root
            .join("prism/instances")
            .join(id)
            .join(".minecraft"))
    }
    async fn get(&self, url: &str) -> Result<Value> {
        Ok(self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
    async fn dispatch(&self, op: &str, p: Value) -> Result<Value> {
        let key = |k: &str| p[k].as_str().unwrap_or("");
        match op {
            "boot" => {
                return Ok(
                    json!({"clients":clients::available(self),"path":self.root,"clientId":account::configured_id(),"user":account::username(self)}),
                )
            }
            "clients" => return Ok(clients::available(self)),
            "status" => return Ok(json!(self.status.lock().unwrap().clone())),
            "builds" => {
                return Ok(json!(
                    game::builds(self, key("loader"), key("version")).await?
                ))
            }
            "versions" => {
                let data = self
                    .get(lyceris::minecraft::VERSION_MANIFEST_ENDPOINT)
                    .await?;
                let items = data["versions"]
                    .as_array()
                    .context("Daftar versi kosong.")?;
                return Ok(json!(items
                    .iter()
                    .filter(|v| v["type"] == "release" || v["type"] == "snapshot")
                    .map(|v| json!([v["id"], v["type"]]))
                    .collect::<Vec<_>>()));
            }
            "search" => return install::search(self, &p).await,
            "login" => {
                return account::sign_in(self, key("clientId"), key("method"), key("attempt")).await
            }
            "login_status" => return Ok(account::status(self, key("attempt"))),
            "cancel_login" => return Ok(account::cancel(self, key("attempt"))),
            "user" => return Ok(json!(account::username(self))),
            "logout" => {
                *self.login.lock().unwrap() = None;
                *self.session.lock().unwrap() = None;
                return Ok(Value::Null);
            }
            "skin" => return account::skin(self, &p).await,
            "link" => return clients::link(key("target")),
            "choose" => return clients::choose(self, key("client")).await,
            "open" => {
                let dir = if key("id").is_empty() {
                    self.root.clone()
                } else {
                    self.instance(key("id"))?
                };
                fs::create_dir_all(&dir)?;
                open::that_detached(dir)?;
                return Ok(Value::Null);
            }
            "files" => return install::files(&self.instance(key("id"))?),
            _ => {}
        }
        let _guard = self
            .work
            .try_lock()
            .context("Tunggu proses sebelumnya selesai.")?;
        progress(&self.status, "Menyiapkan…");
        match op {
            "client" => clients::run(self, key("client"), None).await,
            "toggle" => install::toggle(&self.instance(key("id"))?, key("file")),
            "install" | "launch" | "prepare" => {
                let mut instance: Instance = serde_json::from_value(p["instance"].clone())?;
                instance.validate()?;
                if op == "install" {
                    return install::add(self, &instance, key("kind"), key("project")).await;
                }
                match key("client") {
                    "prism" => clients::run(self, "prism", Some(&mut instance)).await,
                    "" | "rimba" => game::start(self, instance, op == "prepare").await,
                    _ => clients::run(self, key("client"), None).await,
                }
            }
            _ => anyhow::bail!("Perintah tidak tersedia."),
        }
    }
}

fn write_file(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    fs::create_dir_all(path.parent().context("Folder tidak valid")?)?;
    let temp = path.with_extension(format!("{}.part", Uuid::new_v4()));
    fs::write(&temp, bytes)?;
    fs::rename(&temp, path)?;
    Ok(())
}

#[tauri::command]
async fn request(
    core: tauri::State<'_, Core>,
    op: String,
    p: Value,
) -> std::result::Result<Value, String> {
    core.dispatch(&op, p).await.map_err(|e| format!("{e:#}"))
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let root = app.path().app_local_data_dir()?.join("Rimba");
            fs::create_dir_all(&root)?;
            app.manage(Core::new(root));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![request])
        .run(tauri::generate_context!())
        .expect("Sentry gagal dibuka");
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn invalid_paths() {
        for s in [
            "..",
            "../main",
            "foo/bar",
            "D:\\",
            "test?name",
            "-Dtest",
            "",
        ] {
            assert!(identifier(s).is_err());
        }
        assert!(identifier("1.21.1").is_ok());
        assert!(check_id("../../..").is_err());
    }
}
