use super::*;
use lyceris::auth::AuthMethod;
use std::time::Instant;
const MC: &str = "https://api.minecraftservices.com";
pub struct Login {
    attempt: String,
    stage: &'static str,
    user_code: Option<String>,
    _cancel: tokio::sync::oneshot::Sender<()>,
}

pub fn configured_id() -> String {
    std::env::var("SENTRY_CLIENT_ID")
        .ok()
        .or_else(|| option_env!("SENTRY_CLIENT_ID").map(str::to_owned))
        .or_else(|| std::env::var("RIMBA_CLIENT_ID").ok())
        .or_else(|| option_env!("RIMBA_CLIENT_ID").map(str::to_owned))
        .and_then(|value| microsoft::app_id(&value).ok())
        .unwrap_or_default()
}
pub fn status(c: &Core, attempt: &str) -> Value {
    c.login
        .lock()
        .unwrap()
        .as_ref()
        .filter(|l| l.attempt == attempt)
        .map(|l| json!({"stage":l.stage,"code":l.user_code}))
        .unwrap_or(Value::Null)
}
pub fn step(c: &Core, attempt: &str, stage: &'static str, code: Option<String>) -> Result<()> {
    let mut guard = c.login.lock().unwrap();
    let l = guard
        .as_mut()
        .filter(|l| l.attempt == attempt)
        .context("Login dibatalkan.")?;
    l.stage = stage;
    l.user_code = code;
    Ok(())
}
pub fn cancel(c: &Core, attempt: &str) -> Value {
    let mut guard = c.login.lock().unwrap();
    if guard.as_ref().is_some_and(|l| l.attempt == attempt) {
        *guard = None
    }
    Value::Null
}

pub async fn sign_in(c: &Core, client: &str, method: &str, attempt: &str) -> Result<Value> {
    check_id(attempt)?;
    let client = microsoft::app_id(client)?;
    ensure!(
        matches!(method, "browser" | "device"),
        "Metode masuk tidak valid."
    );
    let (tx, rx) = tokio::sync::oneshot::channel();
    *c.login.lock().unwrap() = Some(Login {
        attempt: attempt.to_owned(),
        stage: "starting",
        user_code: None,
        _cancel: tx,
    });
    let auth = async {
        let token = if method == "browser" {
            microsoft::browser(c, &client, attempt).await?
        } else {
            microsoft::device(c, &client, attempt).await?
        };
        exchange(c, &token, attempt, &client).await
    };
    let result = tokio::select! {
        _=rx=>Err(anyhow::anyhow!("Login dibatalkan.")),
        response=tokio::time::timeout(Duration::from_secs(if method=="browser"{300}else{900}),auth)=>
            response.unwrap_or_else(|_|Err(anyhow::anyhow!("Waktu login habis. Coba lagi.")))
    };
    let mut pending = c.login.lock().unwrap();
    ensure!(
        pending.as_ref().is_some_and(|l| l.attempt == attempt),
        "Login dibatalkan."
    );
    *pending = None;
    let session = result?;
    let name = session.name.clone();
    *c.session.lock().unwrap() = Some(session);
    Ok(json!({"name":name}))
}
#[derive(Clone)]
pub struct Session {
    pub client_id: String,
    name: String,
    id: String,
    xuid: String,
    token: String,
    end: Instant,
}
impl Session {
    pub fn auth(&self) -> AuthMethod {
        AuthMethod::Microsoft {
            username: self.name.clone(),
            uuid: self.id.clone(),
            xuid: self.xuid.clone(),
            access_token: self.token.clone(),
            refresh_token: String::new(),
        }
    }
}
pub fn username(c: &Core) -> Option<String> {
    current(c).ok().map(|u| u.name)
}
pub fn current(c: &Core) -> Result<Session> {
    c.session
        .lock()
        .unwrap()
        .clone()
        .filter(|s| s.end > Instant::now())
        .context("Masuk kembali dengan akun Microsoft pemilik Minecraft Java.")
}
fn field<'a>(data: &'a Value, key: &str) -> Result<&'a str> {
    data[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("Respons layanan akun tidak lengkap.")
}
async fn post(c: &Core, url: &str, body: Value, msg: &str) -> Result<Value> {
    let r = c.http.post(url).json(&body).send().await?;
    ensure!(r.status().is_success(), "{msg} (HTTP {})", r.status());
    Ok(r.json().await?)
}
async fn exchange(c: &Core, token: &str, attempt: &str, client_id: &str) -> Result<Session> {
    step(c, attempt, "xbox", None)?;
    let ticket = format!("d={token}");
    let xbox=post(c,"https://user.auth.xboxlive.com/user/authenticate",json!({
        "Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":ticket},
        "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"
    }),"Login Xbox gagal. Periksa profil Xbox dan izin aplikasi.").await?;
    let xsts = post(
        c,
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        json!({
            "Properties":{"SandboxId":"RETAIL","UserTokens":[field(&xbox,"Token")?]},
            "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"
        }),
        "Xbox menolak akses. Periksa profil dan izin keluarga.",
    )
    .await?;
    let claims = &xsts["DisplayClaims"]["xui"][0];
    let identity = format!(
        "XBL3.0 x={};{}",
        field(claims, "uhs")?,
        field(&xsts, "Token")?
    );
    step(c, attempt, "minecraft", None)?;
    let mc = post(
        c,
        &format!("{MC}/authentication/login_with_xbox"),
        json!({"identityToken":identity}),
        "Minecraft menolak akses. Periksa persetujuan API untuk Client ID.",
    )
    .await?;
    let token = field(&mc, "access_token")?;
    step(c, attempt, "profile", None)?;
    let profile = c
        .http
        .get(format!("{MC}/minecraft/profile"))
        .bearer_auth(token)
        .send()
        .await?;
    match profile.status().as_u16() {
        200 => {}
        404 => anyhow::bail!(
            "Belum ada profil Java. Periksa kepemilikan dan lengkapi profil di Minecraft.net."
        ),
        401 | 403 => {
            anyhow::bail!("Izin profil ditolak. Periksa persetujuan API Java untuk aplikasi ini.")
        }
        status => anyhow::bail!("Profil Java tidak dapat dibaca (HTTP {status})."),
    }
    let data: Value = profile.json().await?;
    let session = Session {
        client_id: client_id.to_owned(),
        name: field(&data, "name")?.into(),
        id: field(&data, "id")?.into(),
        token: token.into(),
        xuid: claims["xid"].as_str().unwrap_or_default().into(),
        end: Instant::now()
            + Duration::from_secs(
                mc["expires_in"]
                    .as_u64()
                    .unwrap_or(3600)
                    .min(86400)
                    .saturating_sub(60),
            ),
    };
    ensure!(
        Uuid::parse_str(&session.id).is_ok() && session.end > Instant::now(),
        "Profil atau sesi Java tidak valid."
    );
    Ok(session)
}
pub async fn skin(c: &Core, p: &Value) -> Result<Value> {
    let session = current(c)?;
    let variant = field(p, "variant")?;
    ensure!(matches!(variant, "classic" | "slim"), "Model tidak valid.");
    let bytes: Vec<u8> = serde_json::from_value(p["bytes"].clone())?;
    ensure!(
        bytes.len() >= 24
            && bytes.len() <= 1024 * 1024
            && bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            && bytes[16..20] == 64u32.to_be_bytes()
            && [32u32, 64].iter().any(|v| bytes[20..24] == v.to_be_bytes()),
        "Pilih PNG 64 × 64 atau 64 × 32, maksimal 1 MB."
    );
    let file = reqwest::multipart::Part::bytes(bytes)
        .file_name("skin.png")
        .mime_str("image/png")?;
    let form = reqwest::multipart::Form::new()
        .text("variant", variant.to_owned())
        .part("file", file);
    let response = c
        .http
        .post(format!("{MC}/minecraft/profile/skins"))
        .bearer_auth(session.token)
        .multipart(form)
        .send()
        .await?;
    ensure!(
        response.status().is_success(),
        "Minecraft menolak skin ({}). Periksa format dan sesi.",
        response.status()
    );
    Ok(Value::Null)
}
