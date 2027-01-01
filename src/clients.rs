use super::*;
use winreg::{
    enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER},
    RegKey,
};

fn protocol(name: &str) -> bool {
    RegKey::predef(HKEY_CLASSES_ROOT).open_subkey(name).is_ok()
        || RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(format!(
                r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{name}\UserChoice"
            ))
            .is_ok()
}
fn store_launcher() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\ActivatableClasses\Package")
        .is_ok_and(|packages| {
            packages.enum_keys().flatten().any(|key| {
                key.starts_with("Microsoft.4297127D64EC6_") && key.ends_with("_8wekyb3d8bbwe")
            })
        })
}
fn names(client: &str) -> Result<&'static [&'static str]> {
    Ok(match client {
        "prism" => &[
            "PrismLauncher/prismlauncher.exe",
            "Programs/PrismLauncher/prismlauncher.exe",
        ],
        "lunar" => &[
            "Programs/lunarclient/Lunar Client.exe",
            "Programs/Lunar Client/Lunar Client.exe",
            "Lunar Client/Lunar Client.exe",
        ],
        "feather" => &[
            "Programs/Feather Launcher/Feather Launcher.exe",
            "Programs/feather/Feather Launcher.exe",
            "Programs/Feather/Feather.exe",
        ],
        "dawn" => &["Programs/Dawn/Dawn.exe", "Dawn/Dawn.exe"],
        "official" => &["Minecraft Launcher/MinecraftLauncher.exe"],
        _ => anyhow::bail!("Klien tidak dikenal."),
    })
}
fn find(c: &Core, client: &str) -> Option<PathBuf> {
    let paths = names(client).ok()?;
    if let Ok(raw) = fs::read_to_string(c.root.join(format!("client-{client}.json"))) {
        if let Ok(path) = serde_json::from_str::<PathBuf>(&raw) {
            if path.is_absolute()
                && path.is_file()
                && path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            {
                return Some(path);
            }
        }
    }
    for root in ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
    {
        for folder in paths {
            let path = PathBuf::from(&root).join(folder);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}
pub fn available(c: &Core) -> Value {
    let mut map = json!({"bedrock":protocol("minecraft"),"rimba":true});
    for key in ["prism", "lunar", "feather", "dawn", "official"] {
        map[key] = json!(
            find(c, key).is_some()
                || (key == "official" && (protocol("minecraft-launcher") || store_launcher()))
        );
    }
    map
}

pub async fn choose(c: &Core, key: &str) -> Result<Value> {
    names(key)?;
    if let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Pilih program klien tepercaya")
        .add_filter("Program Windows", &["exe"])
        .pick_file()
        .await
    {
        let path = file.path();
        ensure!(
            path.is_absolute()
                && path.is_file()
                && path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("exe")),
            "Pilih berkas EXE."
        );
        write_file(
            &c.root.join(format!("client-{key}.json")),
            serde_json::to_vec(&path)?,
        )?;
    }
    Ok(available(c))
}
pub fn link(target: &str) -> Result<Value> {
    let url = match target {
        "prism" => "https://prismlauncher.org/download/windows/",
        "lunar" => "https://www.lunarclient.com/download",
        "feather" => "https://feathermc.com/",
        "dawn" => "https://dawn.gg/",
        "official" | "bedrock" => "https://www.minecraft.net/download",
        "skin" => "https://www.minecraft.net/msaprofile/mygames/editskin",
        "device" => "https://microsoft.com/devicelogin",
        "entra" => {
            "https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade"
        }
        "register" => {
            "https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app"
        }
        "minecraft" => "https://www.minecraft.net/login",
        "market" => "https://www.minecraft.net/marketplace",
        "help" => "https://help.minecraft.net/hc/en-us/articles/16254801392141",
        "modrinth" => "https://modrinth.com/",
        _ => anyhow::bail!("Alamat tidak didukung."),
    };
    open::that_detached(url)?;
    Ok(Value::Null)
}
fn prism_files(dir: &Path, i: &Instance) -> Result<()> {
    let mut parts = vec![json!({"uid":"net.minecraft","version":i.version,"important":true})];
    let loader = match i.loader.as_str() {
        "fabric" => "net.fabricmc.fabric-loader",
        "forge" => "net.minecraftforge",
        "neoforge" => "net.neoforged",
        "quilt" => "org.quiltmc.quilt-loader",
        _ => "",
    };
    if !loader.is_empty() {
        if matches!(i.loader.as_str(), "fabric" | "quilt") {
            parts.push(json!({"uid":"net.fabricmc.intermediary","version":i.version}));
        }
        parts.push(json!({"uid":loader,"version":i.build}));
    }
    let manifest = json!({"formatVersion":1,"components":parts});
    write_file(
        &dir.join("mmc-pack.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    let cfg = dir.join("instance.cfg");
    let existing = fs::read_to_string(&cfg).unwrap_or_default();
    let mut other = String::new();
    for line in existing.lines() {
        if !matches!(
            line.split('=').next(),
            Some(
                "name"
                    | "InstanceType"
                    | "OverrideMemory"
                    | "MinMemAlloc"
                    | "MaxMemAlloc"
                    | "[General]"
            )
        ) {
            other.push_str(line);
            other.push('\n');
        }
    }
    let name = i.name.replace(['\\', '[', ']', '='], " ");
    write_file(&cfg,format!("[General]\nInstanceType=OneSix\nname={name}\nOverrideMemory=true\nMinMemAlloc=512\nMaxMemAlloc={}\n{other}",i.ram*1024))
}
pub async fn run(c: &Core, client: &str, instance: Option<&mut Instance>) -> Result<Value> {
    if client == "bedrock" {
        ensure!(
            protocol("minecraft"),
            "Minecraft for Windows belum terdeteksi. Pasang atau perbarui dari Microsoft Store."
        );
        open::that_detached("minecraft://")?;
        return Ok(Value::Null);
    }
    if client == "official" && find(c, client).is_none() {
        if store_launcher() {
            let explorer = PathBuf::from(
                std::env::var_os("WINDIR").context("Folder Windows tidak tersedia.")?,
            )
            .join("explorer.exe");
            let mut child = tokio::process::Command::new(explorer)
                .arg(r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft")
                .spawn()?;
            tokio::spawn(async move {
                let _ = child.wait().await;
            });
        } else {
            ensure!(
                protocol("minecraft-launcher"),
                "Minecraft Launcher belum terdeteksi."
            );
            open::that_detached("minecraft-launcher://")?;
        }
        return Ok(Value::Null);
    }
    let path = find(c, client)
        .context("Klien belum terdeteksi. Buka menu Klien lalu pilih berkas EXE.")?;
    let mut cmd = tokio::process::Command::new(&path);
    if let Some(parent) = path.parent() {
        cmd.current_dir(parent);
    }
    let mut result = Value::Null;
    if client == "prism" {
        fs::create_dir_all(c.root.join("prism"))?;
        cmd.arg("-d").arg(c.root.join("prism"));
        if let Some(i) = instance {
            game::resolve(c, i).await?;
            let dir = game::configure(c, i).await?;
            prism_files(dir.parent().unwrap(), i)?;
            cmd.arg("-l").arg(&i.id);
            result = json!(i)
        }
    }
    let mut child = cmd.spawn()?;
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prism_layout() -> Result<()> {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let c = Core::new(root.clone());
        let i = Instance {
            id: Uuid::new_v4().to_string(),
            name: "Uji".into(),
            version: "1.21.1".into(),
            loader: "fabric".into(),
            build: "0.16.9".into(),
            ram: 4,
            distance: 12,
            lod: 0,
            art: 0,
        };
        let path = c.instance(&i.id)?;
        let parent = path.parent().unwrap();
        prism_files(parent, &i)?;
        let json: Value = serde_json::from_slice(&fs::read(parent.join("mmc-pack.json"))?)?;
        assert_eq!(json["components"][2]["uid"], "net.fabricmc.fabric-loader");
        assert_eq!(json["components"][2]["version"], "0.16.9");
        assert!(fs::read_to_string(parent.join("instance.cfg"))?.contains("MaxMemAlloc=4096"));
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
