use crate::paths::AppPaths;
use chrono::Utc;
use oauth2::PkceCodeChallenge;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    net::TcpListener,
    process::Command,
    time::{Duration, SystemTime},
};

/// Cache format version. Bumped when the stored shape changes incompatibly.
const CACHE_VERSION: u8 = 1;

/// A cached access token is reused only while it is still valid for at least
/// this many seconds. The buffer absorbs clock skew and network latency.
const EXPIRY_BUFFER_SECS: i64 = 300;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error(
        "environmentUrl ist nicht gesetzt; zuerst 'worklog config set environmentUrl <URL>' ausführen"
    )]
    MissingEnvironment,
    #[error("Anmeldung fehlgeschlagen: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Token-Cache konnte nicht verarbeitet werden: {0}")]
    Io(#[from] io::Error),
    #[error("OAuth-Fehler: {0}")]
    OAuth(String),
    #[error("Browser-Anmeldung fehlgeschlagen: {0}")]
    BrowserFlow(String),
    #[error(
        "Anmeldung konnte nicht erneuert werden – bitte erneut 'worklog login' ausführen ({0})"
    )]
    RefreshFailed(String),
    #[error("Nicht angemeldet; zuerst 'worklog login' ausführen")]
    LoginRequired,
}

#[derive(Debug, Serialize, Deserialize)]
struct Cache {
    version: u8,
    refresh_token: String,
    /// Cached access token reused until shortly before `expires_at`. Both are
    /// optional so that token caches written by older versions still parse.
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    expires_at: Option<i64>,
}

fn authority(config: &Value) -> String {
    let t = config["tenantId"].as_str().unwrap_or("");
    format!(
        "https://login.microsoftonline.com/{}",
        if t.is_empty() { "organizations" } else { t }
    )
}

fn client(config: &Value) -> &str {
    config["clientId"].as_str().unwrap_or("")
}

fn scope(config: &Value) -> Result<String, AuthError> {
    let e = config["environmentUrl"]
        .as_str()
        .unwrap_or("")
        .trim_end_matches('/');
    if e.is_empty() {
        Err(AuthError::MissingEnvironment)
    } else {
        Ok(format!("{e}/user_impersonation offline_access"))
    }
}

async fn token_request(
    http: &reqwest::Client,
    url: String,
    form: &[(&str, &str)],
) -> Result<Value, AuthError> {
    // OAuth returns expected polling states such as authorization_pending as
    // HTTP 400 JSON responses, so decode the body before considering status.
    let response = http.post(url).form(form).send().await?;
    let status = response.status();
    let body = response.text().await?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| AuthError::OAuth(format!("HTTP {status}: {body}")))?;
    if let Some(error) = value.get("error") {
        return Err(AuthError::OAuth(format!(
            "{}: {}",
            error,
            value.get("error_description").unwrap_or(error)
        )));
    }
    if !status.is_success() {
        return Err(AuthError::OAuth(format!("HTTP {status}: {body}")));
    }
    Ok(value)
}

fn read_cache(paths: &AppPaths) -> Option<Cache> {
    let raw = fs::read(&paths.token_cache_file).ok()?;
    serde_json::from_slice(&raw).ok()
}

/// Returns the cached access token when it is still valid beyond the buffer.
fn valid_cached_token(cache: &Cache, now: i64) -> Option<&str> {
    cache
        .expires_at
        .filter(|expires_at| *expires_at > now + EXPIRY_BUFFER_SECS)
        .and(cache.access_token.as_deref())
}

/// Builds the cache from a token response. `previous_refresh` is kept when the
/// identity provider does not rotate the refresh token on this response.
fn build_cache(response: &Value, previous_refresh: &str, now: i64) -> Cache {
    let refresh_token = response["refresh_token"]
        .as_str()
        .unwrap_or(previous_refresh)
        .to_owned();
    let access_token = response["access_token"].as_str().map(str::to_owned);
    let expires_at = response["expires_in"]
        .as_i64()
        .filter(|seconds| *seconds > 0)
        .map(|seconds| now + seconds);
    Cache {
        version: CACHE_VERSION,
        refresh_token,
        access_token,
        expires_at,
    }
}

fn save(paths: &AppPaths, cache: &Cache) -> Result<(), io::Error> {
    paths.ensure_app_dir()?;
    // Write to a temporary file first so a crash never leaves a truncated or
    // partially written token cache behind.
    let tmp = paths.token_cache_file.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec(cache).expect("serializable"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    if paths.token_cache_file.exists() {
        fs::remove_file(&paths.token_cache_file)?;
    }
    fs::rename(&tmp, &paths.token_cache_file)?;
    Ok(())
}

pub async fn access_token(
    paths: &AppPaths,
    config: &Value,
    force: bool,
    device_code: bool,
    browser: Option<&str>,
) -> Result<String, AuthError> {
    let http = reqwest::Client::new();
    let a = authority(config);
    let scope = scope(config)?;
    let now = Utc::now().timestamp();

    if !force {
        let cache = read_cache(paths).ok_or(AuthError::LoginRequired)?;

        // Reuse a still-valid access token without a network round trip.
        if let Some(token) = valid_cached_token(&cache, now) {
            return Ok(token.to_owned());
        }

        // Rotate the access token by exchanging the refresh token. Normal
        // Dataverse commands must never fall back to an interactive login.
        let response = match token_request(
            &http,
            format!("{a}/oauth2/v2.0/token"),
            &[
                ("client_id", client(config)),
                ("grant_type", "refresh_token"),
                ("refresh_token", &cache.refresh_token),
                ("scope", &scope),
            ],
        )
        .await
        {
            Ok(response) => response,
            Err(AuthError::OAuth(error)) => return Err(AuthError::RefreshFailed(error)),
            Err(error) => return Err(error),
        };
        let rotated = build_cache(&response, &cache.refresh_token, now);
        let access_token = rotated
            .access_token
            .clone()
            .ok_or_else(|| AuthError::OAuth("kein access_token erhalten".into()))?;
        save(paths, &rotated)?;
        return Ok(access_token);
    }

    let response = if device_code {
        device_code_flow(&http, &a, client(config), &scope).await?
    } else {
        browser_flow(&http, &a, client(config), &scope, browser).await?
    };
    let cache = build_cache(&response, "", Utc::now().timestamp());
    if cache.refresh_token.is_empty() {
        return Err(AuthError::OAuth("kein refresh_token erhalten".into()));
    }
    let access_token = cache
        .access_token
        .clone()
        .ok_or_else(|| AuthError::OAuth("kein access_token erhalten".into()))?;
    save(paths, &cache)?;
    Ok(access_token)
}

/// Starts the default Authorization Code Flow + PKCE in the system browser.
async fn browser_flow(
    http: &reqwest::Client,
    authority: &str,
    client_id: &str,
    scope: &str,
    browser: Option<&str>,
) -> Result<Value, AuthError> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| {
        AuthError::BrowserFlow(format!("lokaler Port nicht verfügbar: {error}"))
    })?;
    listener
        .set_nonblocking(true)
        .map_err(|error| AuthError::BrowserFlow(error.to_string()))?;
    let port = listener
        .local_addr()
        .map_err(|error| AuthError::BrowserFlow(error.to_string()))?
        .port();
    let redirect_uri = format!("http://localhost:{port}");
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let auth_url = format!(
        "{authority}/oauth2/v2.0/authorize?client_id={}&response_type=code&redirect_uri={}&response_mode=query&scope={}&code_challenge={}&code_challenge_method=S256",
        urlencode(client_id),
        urlencode(&redirect_uri),
        urlencode(scope),
        challenge.as_str(),
    );

    eprintln!("\nBrowser für die Anmeldung wird geöffnet …");
    open_browser(&auth_url, browser).map_err(|error| {
        AuthError::BrowserFlow(format!("Browser konnte nicht geöffnet werden: {error}"))
    })?;

    let code =
        tokio::task::spawn_blocking(move || wait_for_code(listener, Duration::from_secs(300)))
            .await
            .map_err(|error| AuthError::BrowserFlow(error.to_string()))??;

    token_request(
        http,
        format!("{authority}/oauth2/v2.0/token"),
        &[
            ("client_id", client_id),
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect_uri),
            ("code_verifier", verifier.secret()),
            ("scope", scope),
        ],
    )
    .await
}

async fn device_code_flow(
    http: &reqwest::Client,
    authority: &str,
    client_id: &str,
    scope: &str,
) -> Result<Value, AuthError> {
    let device = token_request(
        http,
        format!("{authority}/oauth2/v2.0/devicecode"),
        &[("client_id", client_id), ("scope", scope)],
    )
    .await?;
    println!(
        "{}",
        device["message"]
            .as_str()
            .unwrap_or("Bitte Device-Code-Login abschließen.")
    );
    let code = device["device_code"]
        .as_str()
        .ok_or_else(|| AuthError::OAuth("kein device_code erhalten".into()))?
        .to_owned();
    let interval = device["interval"].as_u64().unwrap_or(5);
    loop {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        match token_request(
            http,
            format!("{authority}/oauth2/v2.0/token"),
            &[
                ("client_id", client_id),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", &code),
            ],
        )
        .await
        {
            Ok(response) => return Ok(response),
            Err(AuthError::OAuth(error))
                if error.contains("authorization_pending") || error.contains("slow_down") =>
            {
                continue;
            }
            Err(error) => return Err(error),
        }
    }
}

fn urlencode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

fn urldecode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let high = (bytes[index + 1] as char).to_digit(16);
                let low = (bytes[index + 2] as char).to_digit(16);
                if let (Some(high), Some(low)) = (high, low) {
                    decoded.push((high * 16 + low) as u8);
                    index += 3;
                    continue;
                }
                decoded.push(b'%');
                index += 1;
            }
            b'+' => {
                decoded.push(b' ');
                index += 1;
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(any(target_os = "windows", test))]
fn wide_null_terminated(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn open_with_system_browser(url: &str) -> io::Result<()> {
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    let operation = wide_null_terminated("open");
    let url = wide_null_terminated(url);
    // ShellExecuteW delegates the URL directly to Windows' registered HTTP handler.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            operation.as_ptr(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    } as isize;

    if result > 32 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Windows konnte den Standardbrowser nicht öffnen (ShellExecuteW: {result})"
        )))
    }
}

/// Opens the authorization URL with `$BROWSER` or the platform browser launcher.
fn open_browser(url: &str, browser: Option<&str>) -> io::Result<()> {
    if let Some(browser) = browser {
        #[cfg(target_os = "macos")]
        let result = {
            let app = match browser {
                "edge" => "Microsoft Edge",
                "chrome" => "Google Chrome",
                "firefox" => "Firefox",
                "safari" => "Safari",
                _ => unreachable!("browser is restricted by clap"),
            };
            Command::new("open").args(["-a", app, url]).spawn()
        };
        #[cfg(target_os = "windows")]
        let result = {
            let executable = match browser {
                "edge" => "msedge",
                "chrome" => "chrome",
                "firefox" => "firefox",
                "safari" => "safari",
                _ => unreachable!("browser is restricted by clap"),
            };
            Command::new("cmd")
                .args(["/C", "start", "", executable, url])
                .spawn()
        };
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        let result = {
            let executable = match browser {
                "edge" => "microsoft-edge",
                "chrome" => "google-chrome",
                "firefox" => "firefox",
                "safari" => "safari",
                _ => unreachable!("browser is restricted by clap"),
            };
            Command::new(executable).arg(url).spawn()
        };
        return result.map(|_| ());
    }
    if let Ok(browser) = std::env::var("BROWSER") {
        let mut parts = browser.split_whitespace();
        if let Some(program) = parts.next() {
            let mut command = Command::new(program);
            command.args(parts).arg(url);
            if command.spawn().is_ok() {
                return Ok(());
            }
        }
    }

    #[cfg(target_os = "windows")]
    return open_with_system_browser(url);

    #[cfg(not(target_os = "windows"))]
    {
        #[cfg(target_os = "macos")]
        let candidates: &[&str] = &["open"];
        #[cfg(not(target_os = "macos"))]
        let candidates: &[&str] = &["xdg-open", "open"];

        for program in candidates {
            if Command::new(program).arg(url).spawn().is_ok() {
                return Ok(());
            }
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "kein Browser-Launcher gefunden (BROWSER setzen)",
        ))
    }
}

fn wait_for_code(listener: TcpListener, timeout: Duration) -> Result<String, AuthError> {
    let deadline = SystemTime::now() + timeout;
    let mut buffer = [0u8; 4096];
    loop {
        if SystemTime::now() > deadline {
            return Err(AuthError::BrowserFlow(
                "Zeitüberschreitung beim Warten auf die Browser-Antwort".into(),
            ));
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let count = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..count]);
                let target = request
                    .lines()
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("");
                let query = target.split_once('?').map(|(_, query)| query).unwrap_or("");
                let mut code = None;
                let mut error = None;
                for pair in query.split('&') {
                    let mut parts = pair.splitn(2, '=');
                    match (parts.next(), parts.next()) {
                        (Some("code"), Some(value)) => code = Some(urldecode(value)),
                        (Some("error"), Some(value)) => error = Some(urldecode(value)),
                        _ => {}
                    }
                }

                let body = "<html><body><h3>Anmeldung abgeschlossen. Du kannst dieses Fenster schließen.</h3></body></html>";
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.flush();

                if let Some(error) = error {
                    return Err(AuthError::OAuth(error));
                }
                if let Some(code) = code {
                    return Ok(code);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => return Err(AuthError::BrowserFlow(error.to_string())),
        }
    }
}

/// Returns a cached or silently refreshed token without starting a login.
///
/// Use this for regular Dataverse operations. Only `worklog login` should call
/// [`access_token`] with `force` set to `true`.
pub async fn get_access_token_silent(
    paths: &AppPaths,
    config: &Value,
) -> Result<String, AuthError> {
    access_token(paths, config, false, false, None).await
}

pub fn logout(paths: &AppPaths) -> io::Result<()> {
    match fs::remove_file(&paths.token_cache_file) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn windows_browser_url_is_passed_without_shell_interpretation() {
        let url = "https://login.example/authorize?a=one%2Ftwo&b=ä";
        let wide = wide_null_terminated(url);
        assert_eq!(wide.last(), Some(&0));
        assert_eq!(String::from_utf16(&wide[..wide.len() - 1]).unwrap(), url);
    }

    #[test]
    fn scope_requests_dataverse_delegated_permission_and_offline_access() {
        let config = json!({"environmentUrl": "https://org.crm4.dynamics.com/"});
        assert_eq!(
            scope(&config).expect("scope is configured"),
            "https://org.crm4.dynamics.com/user_impersonation offline_access"
        );
    }

    #[tokio::test]
    async fn silent_token_requires_login_when_cache_is_missing() {
        let home = tempfile::tempdir().expect("temporary home");
        let paths = AppPaths::for_home(home.path().to_path_buf());
        let config = json!({
            "clientId": "client-id",
            "environmentUrl": "https://org.crm4.dynamics.com"
        });

        let error = get_access_token_silent(&paths, &config)
            .await
            .expect_err("missing cache requires an explicit login");
        assert!(matches!(error, AuthError::LoginRequired));
    }

    #[test]
    fn legacy_cache_without_access_token_deserializes() {
        let cache: Cache = serde_json::from_str(r#"{"version":1,"refresh_token":"rt"}"#)
            .expect("legacy cache parses");
        assert_eq!(cache.refresh_token, "rt");
        assert!(cache.access_token.is_none());
        assert!(cache.expires_at.is_none());
    }

    #[test]
    fn valid_token_is_reused_before_buffer() {
        let now = 1_700_000_000;
        let cache = Cache {
            version: CACHE_VERSION,
            refresh_token: "rt".into(),
            access_token: Some("at".into()),
            expires_at: Some(now + EXPIRY_BUFFER_SECS + 1),
        };
        assert_eq!(valid_cached_token(&cache, now), Some("at"));
    }

    #[test]
    fn token_within_buffer_is_not_reused() {
        let now = 1_700_000_000;
        let cache = Cache {
            version: CACHE_VERSION,
            refresh_token: "rt".into(),
            access_token: Some("at".into()),
            expires_at: Some(now + EXPIRY_BUFFER_SECS - 1),
        };
        assert_eq!(valid_cached_token(&cache, now), None);
    }

    #[test]
    fn missing_expiry_is_not_reused() {
        let cache = Cache {
            version: CACHE_VERSION,
            refresh_token: "rt".into(),
            access_token: Some("at".into()),
            expires_at: None,
        };
        assert_eq!(valid_cached_token(&cache, 1_700_000_000), None);
    }

    #[test]
    fn build_cache_uses_rotated_refresh_token_and_expiry() {
        let now = 1_700_000_000;
        let response = json!({
            "access_token": "at",
            "refresh_token": "rt-new",
            "expires_in": 3600,
        });
        let cache = build_cache(&response, "rt-old", now);
        assert_eq!(cache.refresh_token, "rt-new");
        assert_eq!(cache.access_token.as_deref(), Some("at"));
        assert_eq!(cache.expires_at, Some(now + 3600));
    }

    #[test]
    fn build_cache_keeps_previous_refresh_token_when_not_rotated() {
        let now = 1_700_000_000;
        let response = json!({"access_token": "at", "expires_in": 3600});
        let cache = build_cache(&response, "rt-old", now);
        assert_eq!(cache.refresh_token, "rt-old");
    }
}
