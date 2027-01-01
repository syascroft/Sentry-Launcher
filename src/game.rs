use super::*;
use lyceris::minecraft::{
    config::{Config, ConfigBuilder, Memory, Profile},
    emitter::{Emitter, Event},
    install::install,
    launch::launch,
    loader::{fabric::Fabric, forge::Forge, neoforge::NeoForge, quilt::Quilt, Loader},
};

pub async fn resolve(c: &Core, i: &mut Instance) -> Result<()> {
    i.validate()?;
    if !i.build.is_empty() || i.loader == "vanilla" {
        return Ok(());
    }
    progress(&c.status, "Mencari versi loader…");
    i.build = builds(c, &i.loader, &i.version)
        .await?
        .into_iter()
        .next()
        .with_context(|| {
            format!(
                "Tidak ada rilis {} untuk {}. Pilih versi lain.",
                i.loader, i.version
            )
        })?;
    i.validate()
}
pub async fn builds(c: &Core, loader: &str, v: &str) -> Result<Vec<String>> {
    identifier(v)?;
    let mut preferred = None;
    let mut all: Vec<String> = match loader {
        "fabric" | "quilt" => {
            let base = if loader == "fabric" {
                "https://meta.fabricmc.net/v2"
            } else {
                "https://meta.quiltmc.org/v3"
            };
            let data = c.get(&format!("{base}/versions/loader/{v}")).await?;
            let list = data
                .as_array()
                .context("Format versi loader tidak didukung.")?;
            preferred = list
                .iter()
                .map(|x| &x["loader"])
                .find(|x| x["stable"] == true)
                .and_then(|x| x["version"].as_str())
                .map(str::to_owned);
            list.iter()
                .map(|x| &x["loader"])
                .filter_map(|x| x["version"].as_str())
                .map(String::from)
                .collect()
        }
        "forge" => {
            let data=c.get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json").await?;
            let mut promoted: Vec<_> = ["recommended", "latest"]
                .iter()
                .filter_map(|kind| {
                    data["promos"][format!("{v}-{kind}")]
                        .as_str()
                        .map(String::from)
                })
                .collect();
            promoted.dedup();
            return Ok(promoted);
        }
        "neoforge" => {
            let prefix = if let Some(version) = v.strip_prefix("1.") {
                let mut parts = version.split('.');
                format!(
                    "{}.{}.",
                    parts.next().unwrap_or(""),
                    parts.next().unwrap_or("0")
                )
            } else {
                format!("{v}.")
            };
            let data=c.http.get("https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml").send().await?.error_for_status()?.text().await?;
            data.split("<version>")
                .skip(1)
                .filter_map(|s| s.split_once("</version>").map(|p| p.0))
                .filter(|n| {
                    n.starts_with(&prefix)
                        && !n[prefix.len()..]
                            .split('-')
                            .next()
                            .unwrap_or("")
                            .contains('.')
                })
                .map(String::from)
                .collect()
        }
        _ => vec![],
    };
    all.retain(|n| identifier(n).is_ok());
    all.sort_by_cached_key(|n| {
        let nums = n
            .split('-')
            .next()
            .unwrap_or_default()
            .split('.')
            .map(|s| s.parse::<u32>().unwrap_or(0))
            .collect::<Vec<_>>();
        (
            preferred.as_ref() != Some(n),
            n.contains('-'),
            std::cmp::Reverse(nums),
        )
    });
    all.dedup();
    Ok(all)
}

fn distance_config(dir: &Path, i: &Instance) -> Result<()> {
    let path = dir.join("options.txt");
    let raw = if path.exists() {
        fs::read_to_string(&path)?
    } else {
        String::new()
    };
    let mut lines: Vec<_> = raw
        .lines()
        .filter(|l| !l.starts_with("renderDistance:"))
        .map(String::from)
        .collect();
    lines.push(format!("renderDistance:{}", i.distance));
    write_file(&path, format!("{}\n", lines.join("\n")))?;
    let dh = dir.join("config/DistantHorizons.toml");
    if i.lod != 0 || dh.is_file() {
        let mut doc = if dh.is_file() {
            fs::read_to_string(&dh)?
                .parse::<toml_edit::DocumentMut>()
                .context("Konfigurasi Distant Horizons tidak valid.")?
        } else {
            toml_edit::DocumentMut::new()
        };
        let graphics = &mut doc["client"]["advanced"]["graphics"];
        if i.lod != 0 {
            graphics["quality"]["lodChunkRenderDistanceRadius"] = toml_edit::value(i.lod as i64);
            graphics["renderingEnabled"] = toml_edit::value(true);
        } else {
            graphics["renderingEnabled"] = toml_edit::value(false);
        }
        write_file(&dh, doc.to_string())?;
    }
    Ok(())
}
pub async fn configure(c: &Core, i: &Instance) -> Result<PathBuf> {
    let dir = c.instance(&i.id)?;
    if i.lod > 0 {
        ensure!(
            matches!(i.loader.as_str(), "fabric" | "forge" | "neoforge"),
            "Gunakan Fabric, Forge atau NeoForge untuk Distant Horizons."
        );
        let installed = fs::read_dir(dir.join("mods"))
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                let name = entry
                    .file_name()
                    .to_string_lossy()
                    .to_lowercase()
                    .replace(['-', '_'], "");
                name.contains("distanthorizons") && name.ends_with(".jar")
            });
        if !installed {
            progress(&c.status, "Memasang Distant Horizons…");
            install::add(c, i, "mod", "distanthorizons").await?;
        }
    }
    distance_config(&dir, i)?;
    Ok(dir)
}
// Lyceris defaults to a different launcher's ID when expanding this argument.
// The generated runtime metadata must identify the app that signed in.
fn client_argument(path: &Path, client: &str) -> Result<()> {
    let mut meta: Value = serde_json::from_slice(&fs::read(path)?)?;
    if let Some(args) = meta["arguments"]["game"].as_array_mut() {
        if let Some(idx) = args.iter().position(|arg| {
            arg.as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case("--clientId"))
        }) {
            let arg = args
                .get_mut(idx + 1)
                .context("Argumen clientId game tidak lengkap.")?;
            *arg = json!(client);
            write_file(path, serde_json::to_vec(&meta)?)?;
        }
    }
    Ok(())
}
async fn execute<T: Loader>(
    c: &Core,
    config: Config<T>,
    i: &Instance,
    prepare: bool,
) -> Result<()> {
    let events = Emitter::default();
    let status = c.status.clone();
    events
        .on(
            Event::MultipleDownloadProgress,
            move |(_, done, total, kind): (String, u64, u64, String)| {
                if done.is_multiple_of(10) || done == total {
                    progress(&status, format!("{kind} • {done} / {total}"));
                }
            },
        )
        .await;
    progress(&c.status, "Memeriksa game, Java, dan pustaka…");
    install(&config, Some(&events))
        .await
        .context("Pemasangan Java atau game gagal")?;
    if prepare {
        return Ok(());
    }
    let session = account::current(c)?;
    let auth = session.auth();
    ensure!(
        matches!((&config.authentication,&auth),(
        lyceris::auth::AuthMethod::Microsoft{access_token:a,..},
        lyceris::auth::AuthMethod::Microsoft{access_token:b,..}) if a==b),
        "Akun berubah saat mengunduh. Tekan Mainkan lagi."
    );
    client_argument(&config.get_version_json_path(), &session.client_id)?;
    progress(&c.status, "Membuka Minecraft…");
    let mut child = launch(&config, Some(&events))
        .await
        .context("Tidak dapat menjalankan Java")?;
    let id = i.id.clone();
    let log = c.root.join(format!("last-run-{id}.txt"));
    progress(&c.status, "Memeriksa proses Minecraft…");
    if let Ok(exit) = tokio::time::timeout(Duration::from_secs(8), child.wait()).await {
        let status = exit?;
        let _ = fs::write(&log, status.to_string());
        anyhow::bail!("Minecraft tertutup saat baru dibuka ({status}). Periksa logs/latest.log di folder instance.");
    }
    tokio::spawn(async move {
        if let Ok(status) = child.wait().await {
            let _ = fs::write(log, status.to_string());
        }
    });
    Ok(())
}
pub async fn start(c: &Core, mut i: Instance, prepare: bool) -> Result<Value> {
    let session = account::current(c)?;
    resolve(c, &mut i).await?;
    let dir = configure(c, &i).await?;
    let profile = Profile::new(".minecraft".into(), dir.parent().unwrap().to_owned());
    let builder = ConfigBuilder::new(c.root.join("java"), i.version.clone(), session.auth())
        .memory(Memory::Gigabyte(i.ram))
        .profile(profile);
    let b = i.build.clone();
    let loader: Option<Box<dyn Loader>> = match i.loader.as_str() {
        "fabric" => Some(Box::new(Fabric(b))),
        "forge" => Some(Box::new(Forge(b))),
        "neoforge" => Some(Box::new(NeoForge(b))),
        "quilt" => Some(Box::new(Quilt(b))),
        _ => None,
    };
    if let Some(l) = loader {
        let mut builder = builder.loader(l);
        if i.loader != "forge" {
            builder = builder.version_name(format!("{}-{}-{}", i.version, i.loader, i.build));
        }
        execute(c, builder.build(), &i, prepare).await?;
    } else {
        execute(c, builder.build(), &i, prepare).await?;
    }
    Ok(json!(i))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn launch_needs_own_session() -> Result<()> {
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let c = Core::new(path.clone());
        let instance = json!({"id":Uuid::new_v4().to_string(),"name":"Uji","version":"1.21.1","loader":"fabric","ram":3,"distance":12,"lod":0,"art":0});
        let err = c
            .dispatch("launch", json!({"client":"rimba","instance":instance}))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("Microsoft"));
        assert!(!path.exists());
        Ok(())
    }
    #[test]
    fn binds_public_id_to_java() -> Result<()> {
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let file = path.join("version.json");
        let id = Uuid::new_v4().to_string();
        write_file(
            &file,
            serde_json::to_vec(
                &json!({"arguments":{"game":["--clientId","${clientid}","--username","${auth_player_name}"]}}),
            )?,
        )?;
        client_argument(&file, &id)?;
        let data: Value = serde_json::from_slice(&fs::read(&file)?)?;
        assert_eq!(data["arguments"]["game"][1], id);
        assert_eq!(data["arguments"]["game"][3], "${auth_player_name}");
        fs::remove_dir_all(path)?;
        Ok(())
    }
    #[test]
    fn preserves_options() -> Result<()> {
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        write_file(&path.join("options.txt"), "volume:0.1\nrenderDistance:2\n")?;
        let i = Instance {
            id: Uuid::new_v4().to_string(),
            name: "Test".into(),
            version: "1.21.1".into(),
            loader: "fabric".into(),
            build: String::new(),
            ram: 4,
            distance: 12,
            lod: 100,
            art: 0,
        };
        distance_config(&path, &i)?;
        distance_config(&path, &i)?;
        assert_eq!(
            fs::read_to_string(path.join("options.txt"))?,
            "volume:0.1\nrenderDistance:12\n"
        );
        let t = fs::read_to_string(path.join("config/DistantHorizons.toml"))?;
        assert!(t.contains("lodChunkRenderDistanceRadius = 100"));
        fs::remove_dir_all(path)?;
        Ok(())
    }
}
