use super::*;
use oauth2::{CsrfToken, PkceCodeChallenge, PkceCodeVerifier};
use reqwest::Url;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};

const MS: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin";

pub(super) fn app_id(value: &str) -> Result<String> {
    let id = value.trim();
    ensure!(!id.is_empty(),"Sentry belum memiliki Client ID Microsoft. Isi ID publik aplikasi Sentry agar login dapat dimulai.");
    let parsed = Uuid::parse_str(id)
        .context("Client ID harus berupa UUID publik aplikasi Microsoft Entra.")?;
    ensure!(
        id.len() == 36 && !parsed.is_nil(),
        "Client ID Microsoft tidak valid."
    );
    Ok(parsed.to_string())
}

struct Browser {
    listener: TcpListener,
    state: CsrfToken,
    verifier: PkceCodeVerifier,
    redirect: String,
    authorize: Url,
}
impl Browser {
    async fn new(id: &str) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .context("Tidak dapat menyiapkan login lokal. Coba kode perangkat.")?;
        let redirect = format!("http://localhost:{}", listener.local_addr()?.port());
        let state = CsrfToken::new_random();
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let mut authorize = Url::parse(&format!("{MS}/authorize"))?;
        authorize.query_pairs_mut().extend_pairs([
            ("client_id", id),
            ("response_type", "code"),
            ("redirect_uri", redirect.as_str()),
            ("response_mode", "query"),
            ("scope", SCOPE),
            ("state", state.secret().as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ]);
        Ok(Self {
            listener,
            state,
            verifier,
            redirect,
            authorize,
        })
    }
    async fn callback(&self) -> Result<String> {
        loop {
            let (mut stream, peer) = self.listener.accept().await?;
            if !peer.ip().is_loopback() {
                continue;
            }
            let Ok(Ok(reply)) = timeout(Duration::from_secs(3), self.read(&mut stream)).await
            else {
                continue;
            };
            let (status,body)=match &reply{
                Callback::Ignore=>("400 Bad Request","Tautan ini tidak cocok dengan sesi login Sentry."),
                Callback::Denied=>("200 OK","Login Microsoft dibatalkan. Kembali ke Sentry untuk mencoba lagi."),
                Callback::Code(_)=>("200 OK","Kembali ke Sentry untuk melihat hasil verifikasi akun Minecraft. Tab ini boleh ditutup.")
            };
            let html=format!("<!doctype html><html lang=\"id\"><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>Sentry Launcher</title><style>body{{color:#f4f3fa;background:#101015;font:18px/1.6 system-ui;margin:14vh auto;padding:24px;max-width:480px}}h1{{color:#b5a0ff}}</style><h1>Sentry Launcher</h1><p>{body}</p></html>");
            let response=format!("HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'\r\n\r\n{html}",html.len());
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
            match reply {
                Callback::Code(code) => return Ok(code),
                Callback::Denied => {
                    anyhow::bail!("Microsoft tidak memberikan izin. Coba lagi dengan akun pribadi.")
                }
                Callback::Ignore => continue,
            }
        }
    }
    async fn read(&self, stream: &mut TcpStream) -> Result<Callback> {
        let mut buf = [0u8; 16384];
        let mut n = 0;
        while n < buf.len() {
            let len = stream.read(&mut buf[n..]).await?;
            if len == 0 {
                break;
            }
            n += len;
            if buf[..n].windows(4).any(|s| s == b"\r\n\r\n") {
                break;
            }
        }
        let request = std::str::from_utf8(&buf[..n])?;
        let Some((header, _)) = request.split_once("\r\n\r\n") else {
            return Ok(Callback::Ignore);
        };
        let mut lines = header.lines();
        let first = lines.next().unwrap_or_default();
        let expected = &self.redirect["http://".len()..];
        if !lines
            .filter_map(|s| s.split_once(':'))
            .any(|(name, value)| {
                name.eq_ignore_ascii_case("host") && value.trim().eq_ignore_ascii_case(expected)
            })
        {
            return Ok(Callback::Ignore);
        }
        let Some(path) = first
            .strip_prefix("GET ")
            .and_then(|s| s.split_once(' '))
            .map(|x| x.0)
            .filter(|s| s.starts_with("/?"))
        else {
            return Ok(Callback::Ignore);
        };
        let callback = Url::parse(&format!("{}{path}", self.redirect))?;
        let mut states = callback.query_pairs().filter(|(key, _)| key == "state");
        if states
            .next()
            .is_none_or(|(_, s)| s != self.state.secret().as_str())
            || states.next().is_some()
        {
            return Ok(Callback::Ignore);
        }
        if callback.query_pairs().any(|(key, _)| key == "error") {
            return Ok(Callback::Denied);
        }
        let mut codes = callback.query_pairs().filter(|(key, _)| key == "code");
        match (codes.next(), codes.next()) {
            (Some((_, code)), None) if !code.is_empty() => Ok(Callback::Code(code.into_owned())),
            _ => Ok(Callback::Ignore),
        }
    }
}
enum Callback {
    Code(String),
    Denied,
    Ignore,
}

async fn token(c: &Core, fields: &[(&str, &str)]) -> Result<Value> {
    c.http
        .post(format!("{MS}/token"))
        .form(fields)
        .send()
        .await
        .context("Microsoft tidak dapat dihubungi.")?
        .json()
        .await
        .context("Respons login Microsoft tidak dapat dibaca.")
}
fn access_token(data: Value) -> Result<String> {
    if let Some(v) = data["access_token"].as_str().filter(|s| !s.is_empty()) {
        return Ok(v.into());
    }
    match data["error"].as_str(){
        Some("invalid_client"|"unauthorized_client"|"invalid_scope")=>anyhow::bail!("Aplikasi belum diizinkan untuk login Xbox. Periksa Client ID, akun personal, dan konfigurasi aplikasi publik di Microsoft Entra."),
        Some("access_denied"|"authorization_declined")=>anyhow::bail!("Login Microsoft dibatalkan."),
        Some("expired_token"|"invalid_grant")=>anyhow::bail!("Verifikasi Microsoft tidak berlaku lagi. Mulai login kembali."),
        _=>anyhow::bail!("Microsoft tidak menerbitkan sesi. Periksa Client ID dan coba lagi.")
    }
}
pub async fn browser(c: &Core, id: &str, attempt: &str) -> Result<String> {
    let flow = Browser::new(id).await?;
    account::step(c, attempt, "browser", None)?;
    open::that_detached(flow.authorize.as_str())
        .context("Browser tidak dapat dibuka. Coba kode perangkat.")?;
    let code = flow.callback().await?;
    account::step(c, attempt, "verify", None)?;
    let data = token(
        c,
        &[
            ("client_id", id),
            ("code", &code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", &flow.redirect),
            ("code_verifier", flow.verifier.secret()),
        ],
    )
    .await?;
    access_token(data)
}

pub async fn device(c: &Core, id: &str, attempt: &str) -> Result<String> {
    let result = c
        .http
        .post(format!("{MS}/devicecode"))
        .form(&[("client_id", id), ("scope", SCOPE)])
        .send()
        .await
        .context("Koneksi ke Microsoft gagal.")?;
    ensure!(result.status().is_success(),"Microsoft menolak permintaan kode perangkat (HTTP {}). Periksa Client ID dan izin public client di Entra.",result.status().as_u16());
    let data: Value = result.json().await?;
    let device = data["device_code"]
        .as_str()
        .context("Microsoft tidak mengirim kode perangkat.")?;
    let user = data["user_code"]
        .as_str()
        .context("Microsoft tidak mengirim kode verifikasi.")?;
    account::step(c, attempt, "device", Some(user.to_owned()))?;
    let mut interval = data["interval"].as_u64().unwrap_or(5).clamp(5, 60);
    let expires = std::time::Instant::now()
        + Duration::from_secs(data["expires_in"].as_u64().unwrap_or(900).min(900));
    loop {
        sleep(Duration::from_secs(interval)).await;
        ensure!(
            std::time::Instant::now() < expires,
            "Kode kedaluwarsa. Mulai login kembali."
        );
        let data = token(
            c,
            &[
                ("client_id", id),
                ("device_code", device),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ],
        )
        .await?;
        match data["error"].as_str() {
            Some("authorization_pending") => continue,
            Some("slow_down") => interval += 5,
            _ => return access_token(data),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_are_public_uuids() {
        assert!(app_id("").is_err());
        assert!(app_id("not-an-id").is_err());
        assert!(app_id(&Uuid::nil().to_string()).is_err());
        assert!(app_id(&Uuid::new_v4().to_string()).is_ok());
    }
    #[tokio::test]
    async fn loopback_pkce_only_accepts_current_session() -> Result<()> {
        let flow = Browser::new(&Uuid::new_v4().to_string()).await?;
        let url = flow.authorize.as_str();
        assert!(
            url.starts_with("https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?")
        );
        assert!(url.contains("code_challenge_method=S256"));
        assert!(!url.contains(flow.verifier.secret()));
        let addr = flow.listener.local_addr()?;
        assert!(addr.ip().is_loopback());
        let state = flow.state.secret().clone();
        let task = tokio::spawn(async move { flow.callback().await });
        for (s, expected) in [("wrong", 400), (state.as_str(), 200)] {
            let mut stream = TcpStream::connect(addr).await?;
            stream
                .write_all(
                    format!(
                        "GET /?state={s}&code=sample%2Bcode HTTP/1.1\r\nHost: localhost:{}\r\n\r\n",
                        addr.port()
                    )
                    .as_bytes(),
                )
                .await?;
            let mut out = String::new();
            stream.read_to_string(&mut out).await?;
            assert!(out.starts_with(&format!("HTTP/1.1 {expected}")));
            assert!(!out.contains("sample"));
        }
        assert_eq!(
            timeout(Duration::from_secs(3), task).await???,
            "sample+code"
        );
        Ok(())
    }
}
