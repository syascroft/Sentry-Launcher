use super::*;
use futures::{stream, StreamExt, TryStreamExt};
use sha2::{Digest, Sha512};
use std::{
    collections::{HashSet, VecDeque},
    io::Read,
};
use zip::ZipArchive;

const API: &str = "https://api.modrinth.com/v2";
const MAX: u64 = 512 * 1024 * 1024;
const FOLDERS: [&str; 3] = ["mods", "resourcepacks", "shaderpacks"];
fn kind(input: &str) -> Result<&str> {
    match input {
        "mod" | "modpack" | "resourcepack" | "shader" => Ok(input),
        "texture" => Ok("resourcepack"),
        _ => anyhow::bail!("Kategori tidak dikenal."),
    }
}
pub async fn search(c: &Core, p: &Value) -> Result<Value> {
    let k = kind(p["kind"].as_str().unwrap_or_default())?;
    let mut facets = vec![vec![format!("project_type:{k}")]];
    if let Some(v) = p["version"].as_str().filter(|s| !s.is_empty()) {
        facets.push(vec![format!("versions:{}", identifier(v)?)]);
    }
    if let Some(l) = p["loader"]
        .as_str()
        .filter(|s| !s.is_empty() && *s != "vanilla" && matches!(k, "mod" | "modpack"))
    {
        facets.push(vec![format!("categories:{}", identifier(l)?)]);
    }
    let mut q = p["query"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(90)
        .collect::<String>();
    if p["kind"] == "texture" && q.is_empty() {
        q = "texture".into();
    }
    let offset = p["offset"].as_u64().unwrap_or(0).min(9900);
    let response = c
        .http
        .get(format!("{API}/search"))
        .query(&[
            ("query", q),
            ("facets", serde_json::to_string(&facets)?),
            ("index", "downloads".into()),
            ("offset", offset.to_string()),
            ("limit", "18".into()),
        ])
        .send()
        .await?
        .error_for_status()?;
    Ok(response.json().await?)
}
fn safe_path(s: &str) -> Result<PathBuf> {
    ensure!(
        !s.is_empty()
            && s.len() < 240
            && !s.contains(['\\', ':', '?', '*', '"', '<', '>', '|'])
            && !s.contains(char::is_control),
        "Nama berkas tidak valid."
    );
    for part in s.split('/') {
        let name = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        ensure!(
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !matches!(
                    name.as_str(),
                    "NUL" | "CON" | "CONIN$" | "CONOUT$" | "AUX" | "PRN"
                )
                && !name.starts_with("COM1")
                && !name.starts_with("LPT1"),
            "Jalur berkas tidak aman."
        );
        if name.len() == 4
            && (name.starts_with("COM") || name.starts_with("LPT"))
            && name.as_bytes()[3].is_ascii_digit()
        {
            anyhow::bail!("Nama berkas sistem.")
        }
    }
    let path = PathBuf::from(s);
    ensure!(
        !path.is_absolute()
            && path
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))),
        "Jalur di luar instance."
    );
    Ok(path)
}
fn pack_path(s: &str) -> Result<PathBuf> {
    let path = safe_path(s)?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    ensure!(
        !matches!(
            ext.as_str(),
            "bat"
                | "cmd"
                | "com"
                | "exe"
                | "msi"
                | "scr"
                | "vbs"
                | "ps1"
                | "lnk"
                | "url"
                | "reg"
                | "hta"
                | "pif"
                | "dll"
                | "cpl"
        ),
        "Berkas program Windows ditolak."
    );
    Ok(path)
}
fn cdn(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some("cdn.modrinth.com" | "cdn-raw.modrinth.com")
            )
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
// Only write into an unpublished staging directory. Verify before publishing.
async fn download(c: &Core, url: &str, hash: &str, limit: u64, path: &Path) -> Result<()> {
    use tokio::io::{AsyncWriteExt, BufWriter};
    ensure!(cdn(url), "Hanya berkas dari CDN Modrinth yang didukung.");
    ensure!(hash.len() == 128, "SHA-512 tidak tersedia.");
    let mut response = c.http.get(url).send().await?.error_for_status()?;
    ensure!(
        response.content_length().unwrap_or(0) <= limit,
        "Berkas terlalu besar."
    );
    tokio::fs::create_dir_all(path.parent().context("Folder tujuan tidak valid.")?).await?;
    let mut out = BufWriter::with_capacity(128 * 1024, tokio::fs::File::create(path).await?);
    let mut digest = Sha512::new();
    let mut received = 0u64;
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            received + chunk.len() as u64 <= limit,
            "Berkas melebihi batas unduhan."
        );
        received += chunk.len() as u64;
        digest.update(&chunk);
        out.write_all(&chunk).await?;
    }
    out.flush().await?;
    ensure!(
        format!("{:x}", digest.finalize()).eq_ignore_ascii_case(hash),
        "SHA-512 berkas tidak cocok. Unduhan dibatalkan."
    );
    Ok(())
}
fn list<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    value[key]
        .as_array()
        .context("Format data Modrinth tidak didukung.")
}
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key]
        .as_str()
        .with_context(|| format!("Data {key} tidak tersedia."))
}
async fn version(c: &Core, i: &Instance, k: &str, project: &str, fixed: &str) -> Result<Value> {
    let pinned = !fixed.is_empty();
    let versions = if pinned {
        vec![
            c.get(&format!("{API}/version/{}", identifier(fixed)?))
                .await?,
        ]
    } else {
        let mut req = c
            .http
            .get(format!("{API}/project/{}/version", identifier(project)?));
        if k != "modpack" {
            req = req.query(&[("game_versions", json!([i.version]).to_string())]);
        }
        if k == "mod" {
            req = req.query(&[("loaders", json!([i.loader]).to_string())]);
        }
        req.send()
            .await?
            .error_for_status()?
            .json::<Vec<Value>>()
            .await?
    };
    let matches = |v: &&Value| {
        let has = |key: &str, val: &str| {
            v[key]
                .as_array()
                .is_some_and(|xs| xs.iter().any(|s| s == val))
        };
        if k == "modpack" {
            return [
                "fabric",
                "neoforge",
                "forge",
                "quilt",
                "minecraft",
                "vanilla",
            ]
            .iter()
            .any(|l| has("loaders", l));
        }
        has("game_versions", &i.version)
            && (k != "mod" || (has("loaders", &i.loader) && v["environment"] != "server_only"))
    };
    let best = versions
        .iter()
        .filter(matches)
        .find(|v| v["version_type"] == "release")
        .or_else(|| versions.iter().find(matches))
        .with_context(|| {
            format!(
                "Tidak ada berkas {project} yang kompatibel dengan {} {}.",
                i.loader, i.version
            )
        })?;
    Ok(best.clone())
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Stage {
    fn new(c: &Core) -> Result<Self> {
        let path = c.root.join("staging").join(Uuid::new_v4().to_string());
        fs::create_dir_all(&path)?;
        Ok(Stage(path))
    }
}

pub async fn add(c: &Core, i: &Instance, input: &str, project: &str) -> Result<Value> {
    let k = kind(input)?;
    ensure!(
        k != "mod" || i.loader != "vanilla",
        "Pilih instance dengan mod loader untuk memasang mod."
    );
    let mut jobs = VecDeque::from([(project.to_owned(), String::new(), k)]);
    let stage = Stage::new(c)?;
    let dir = c.instance(&i.id)?;
    let mut done = HashSet::new();
    let mut paths = vec![];
    while let Some((id, pin, kind)) = jobs.pop_front() {
        if done.contains(&id) {
            continue;
        }
        ensure!(done.len() < 100, "Terlalu banyak dependensi.");
        let v = version(c, i, kind, &id, &pin).await?;
        if !done.insert(text(&v, "project_id")?.to_string()) {
            continue;
        }
        let files = list(&v, "files")?;
        let file = files
            .iter()
            .find(|f| f["primary"] == true)
            .or_else(|| files.first())
            .context("Berkas kosong.")?;
        let name = text(file, "filename")?;
        ensure!(
            !name.contains('/') && safe_path(name).is_ok(),
            "Nama berkas ditolak."
        );
        let (folder, ext) = match kind {
            "mod" => ("mods", ".jar"),
            "shader" => ("shaderpacks", ".zip"),
            "resourcepack" => ("resourcepacks", ".zip"),
            _ => ("", ".mrpack"),
        };
        ensure!(
            name.to_ascii_lowercase().ends_with(ext),
            "Jenis berkas tidak sesuai."
        );
        progress(&c.status, format!("Mengunduh {name}"));
        let rel = PathBuf::from(folder).join(name);
        ensure!(!paths.contains(&rel), "Nama berkas dependensi bertabrakan.");
        let path = stage.0.join(&rel);
        download(
            c,
            text(file, "url")?,
            text(&file["hashes"], "sha512")?,
            MAX,
            &path,
        )
        .await?;
        if kind == "modpack" {
            return pack(c, &path, &Stage::new(c)?).await;
        }
        paths.push(rel);
        if kind == "mod" {
            for dep in list(&v, "dependencies")?
                .iter()
                .filter(|d| d["dependency_type"] == "required")
            {
                let project = dep["project_id"].as_str().unwrap_or("");
                let version = dep["version_id"].as_str().unwrap_or("");
                ensure!(
                    !project.is_empty() || !version.is_empty(),
                    "Dependensi manual diperlukan."
                );
                jobs.push_back((project.into(), version.into(), "mod"));
            }
        }
    }
    for rel in &paths {
        let target = dir.join(rel);
        fs::create_dir_all(target.parent().unwrap())?;
        fs::rename(stage.0.join(rel), target)?;
    }
    Ok(json!({"count":paths.len()}))
}
fn pack_instance(data: &Value) -> Result<Instance> {
    ensure!(
        data["game"] == "minecraft" && data["formatVersion"] == 1,
        "Format .mrpack tidak didukung."
    );
    let deps = &data["dependencies"];
    let (loader, build) = [
        ("fabric-loader", "fabric"),
        ("forge", "forge"),
        ("neoforge", "neoforge"),
        ("quilt-loader", "quilt"),
    ]
    .into_iter()
    .find_map(|(key, name)| deps[key].as_str().map(|build| (name, build)))
    .unwrap_or(("vanilla", ""));
    let mut i = Instance {
        id: Uuid::new_v4().to_string(),
        name: text(data, "name")?.trim().chars().take(64).collect(),
        version: text(deps, "minecraft")?.into(),
        loader: loader.into(),
        build: build.into(),
        ram: 6,
        distance: 10,
        lod: 0,
        art: 1,
    };
    if loader == "forge" {
        i.build = build.trim_start_matches(&format!("{}-", i.version)).into();
    }
    i.validate()?;
    Ok(i)
}
fn extract(path: &Path, stage: &Stage) -> Result<Value> {
    let mut archive = ZipArchive::new(std::io::BufReader::new(fs::File::open(path)?))?;
    ensure!(archive.len() < 30000, "Terlalu banyak berkas.");
    let mut index = Vec::new();
    archive
        .by_name("modrinth.index.json")?
        .take(8_000_001)
        .read_to_end(&mut index)?;
    ensure!(index.len() <= 8_000_000, "Indeks terlalu besar.");
    let data = serde_json::from_slice(&index)?;
    let mut available = 1024u64 * 1024 * 1024;
    for prefix in ["overrides/", "client-overrides/"] {
        for n in 0..archive.len() {
            let file = archive.by_index(n)?;
            if file.is_dir() {
                continue;
            }
            if let Some(name) = file.name().strip_prefix(prefix) {
                let dest = stage.0.join(pack_path(name)?);
                ensure!(
                    file.size() <= available.min(128 * 1024 * 1024)
                        && file.unix_mode().is_none_or(|m| m & 0o170000 != 0o120000),
                    "Berkas arsip tidak didukung."
                );
                let size = file.size();
                fs::create_dir_all(dest.parent().unwrap())?;
                let mut output = fs::File::create(dest)?;
                let count = std::io::copy(&mut file.take(size + 1), &mut output)?;
                ensure!(count == size, "Ukuran berkas tidak sesuai.");
                available -= size;
            }
        }
    }
    Ok(data)
}
async fn pack(c: &Core, path: &Path, stage: &Stage) -> Result<Value> {
    let data = extract(path, stage)?;
    let i = pack_instance(&data)?;
    let mut jobs = Vec::new();
    let mut sum = 0u64;
    let mut names = HashSet::new();
    for f in list(&data, "files")? {
        if matches!(
            f["env"]["client"].as_str(),
            Some("unsupported" | "optional")
        ) {
            continue;
        }
        let path = text(f, "path")?;
        let dest = stage.0.join(pack_path(path)?);
        ensure!(names.insert(path.to_lowercase()), "Berkas duplikat.");
        let size = f["fileSize"]
            .as_u64()
            .context("Ukuran berkas tidak tercantum.")?;
        ensure!(size <= MAX, "Berkas terlalu besar.");
        sum += size;
        ensure!(
            sum <= 6 * 1024 * 1024 * 1024 && jobs.len() < 2500,
            "Modpack terlalu besar."
        );
        let url = list(f, "downloads")?
            .iter()
            .filter_map(Value::as_str)
            .find(|s| cdn(s))
            .context("Modpack memerlukan unduhan di luar CDN Modrinth.")?;
        jobs.push((
            dest,
            url.to_owned(),
            text(&f["hashes"], "sha512")?.to_owned(),
            size,
        ));
    }
    let count = jobs.len();
    let mut pending = stream::iter(jobs)
        .map(|(path, url, hash, size)| async move { download(c, &url, &hash, size, &path).await })
        .buffer_unordered(4);
    let mut finished = 0;
    while pending.try_next().await?.is_some() {
        finished += 1;
        progress(&c.status, format!("{} • {finished} / {count}", i.name));
    }
    let dest = c.instance(&i.id)?;
    fs::create_dir_all(dest.parent().unwrap())?;
    fs::rename(&stage.0, &dest)?;
    Ok(json!({"count":count,"instance":i}))
}
pub fn files(dir: &Path) -> Result<Value> {
    let mut items = Vec::new();
    for folder in FOLDERS {
        let root = dir.join(folder);
        if !root.is_dir() {
            continue;
        }
        for f in fs::read_dir(root)?.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if f.file_type()?.is_file()
                && [".jar", ".jar.disabled", ".zip", ".zip.disabled"]
                    .iter()
                    .any(|ext| name.ends_with(ext))
            {
                items.push(format!("{folder}/{name}"));
            }
        }
    }
    items.sort();
    Ok(json!(items))
}
pub fn toggle(dir: &Path, file: &str) -> Result<Value> {
    let path = dir.join(safe_path(file)?);
    ensure!(
        files(dir)?.as_array().unwrap().iter().any(|v| v == file),
        "Berkas tidak ditemukan."
    );
    let target = dir.join(
        file.strip_suffix(".disabled")
            .map(String::from)
            .unwrap_or_else(|| format!("{file}.disabled")),
    );
    ensure!(!target.exists(), "Ada berkas dengan nama yang sama.");
    fs::rename(path, target)?;
    files(dir)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_paths() {
        for p in [
            "../a",
            "mods/../../x",
            "mods/.. /x",
            "d:/a",
            "/a",
            "a\\b",
            "a.exe",
            "mods/NUL.jar",
            "mods/./a",
            "a:b",
            "mods/com1.txt",
        ] {
            assert!(pack_path(p).is_err(), "{p}");
        }
        assert!(pack_path("mods/a-1.21.1+fabric.jar").is_ok());
        assert!(!cdn("https://cdn.modrinth.com.example.net/a"));
    }
    #[test]
    fn pack_pins_version() -> Result<()> {
        let i = pack_instance(
            &json!({"game":"minecraft","formatVersion":1,"name":"Test","dependencies":{"minecraft":"1.21.1","fabric-loader":"0.16.9"}}),
        )?;
        assert_eq!((&*i.loader, &*i.build), ("fabric", "0.16.9"));
        Ok(())
    }
    #[tokio::test]
    #[ignore = "Menghubungi API rilis dan CDN Modrinth"]
    async fn live() -> Result<()> {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let c = Core::new(root.clone());
        let manifest = c.get(lyceris::minecraft::VERSION_MANIFEST_ENDPOINT).await?;
        for version in ["1.21.1", text(&manifest["latest"], "release")?] {
            let info = list(&manifest, "versions")?
                .iter()
                .find(|v| v["id"] == version)
                .context("Versi tidak ditemukan")?;
            let data = c.get(text(info, "url")?).await?;
            let meta: lyceris::json::version::meta::vanilla::VersionMeta =
                serde_json::from_value(data)?;
            assert_eq!(meta.id, version);
            println!("Metadata game dibaca untuk {version}");
        }
        let mut i = Instance {
            id: Uuid::new_v4().to_string(),
            name: "Test".into(),
            version: "1.21.1".into(),
            loader: "fabric".into(),
            build: String::new(),
            ram: 4,
            distance: 12,
            lod: 0,
            art: 0,
        };
        for name in ["fabric", "neoforge", "forge", "quilt"] {
            i.loader = name.into();
            i.build.clear();
            game::resolve(&c, &mut i).await?;
            println!("{name} {}", i.build);
        }
        i.loader = "fabric".into();
        i.build.clear();
        let s = search(
            &c,
            &json!({"kind":"mod","query":"Sodium","loader":"fabric","version":"1.21.1"}),
        )
        .await?;
        assert!(!list(&s, "hits")?.is_empty());
        let result = add(&c, &i, "mod", "sodium").await?;
        assert!(result["count"].as_u64().unwrap() > 0);
        let dir = c.instance(&i.id)?;
        let list = files(&dir)?;
        let off = toggle(&dir, list[0].as_str().unwrap())?;
        assert!(off
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s.as_str().unwrap().ends_with(".disabled")));
        let pack = add(&c, &i, "modpack", "sodium-pack-simple").await?;
        let installed: Instance = serde_json::from_value(pack["instance"].clone())?;
        assert_ne!(installed.id, i.id);
        assert!(c.instance(&installed.id)?.join("mods").is_dir());
        println!("{} berkas modpack di instance baru", pack["count"]);
        i.lod = 100;
        game::configure(&c, &i).await?;
        assert!(dir.join("config/DistantHorizons.toml").is_file());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
