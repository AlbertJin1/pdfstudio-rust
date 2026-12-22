//! Universal App Monitor client: usage sessions (open / heartbeat / close), device access policy,
//! verified updates and in-app reviews. Everything runs on one background thread; the UI reads a shared
//! snapshot and sends commands. Network failures never block or lock the app.
//!
//! Contract (same as the Electron and C# clients):
//! * All requests go through `<base>/client-gateway.php`; no API key is stored on the client.
//! * Both `/pdfstudio-monitor/api/` and `/pdfstudio-monitor/public/api/` deployments are tried.
//! * Unknown devices are enabled; a "disabled" answer locks the app and is cached on disk so the lock
//!   survives restarts while offline. Errors never change the current access state.
//! * Updates must carry a SHA-256 checksum; the downloaded file is verified before it is offered.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const BASE_URL: &str = "https://pdfstudio.shares.zrok.io/pdfstudio-monitor/api";
const APP_ID: &str = "pdfstudio";
const HEARTBEAT: Duration = Duration::from_secs(60);
const UPDATE_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const REVIEW_AFTER_SECONDS: u64 = 30 * 60;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Clone, Debug, Default)]
pub struct AccessState {
    pub locked: bool,
    pub reason: String,
    pub updated_by: String,
    pub checking: bool,
    pub last_message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(String),
    Downloading { version: String, fraction: f32 },
    Ready { version: String, notes: String },
    Applying,
    Error(String),
}

#[derive(Clone, Debug)]
pub struct ReadyUpdate {
    pub version: String,
    pub notes: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct MonitorSnapshot {
    pub access: AccessState,
    pub update: UpdateStatus,
    pub ready: Option<ReadyUpdate>,
    pub install_id: String,
    pub hostname: String,
    pub review_due: bool,
    pub last_check: Option<chrono::DateTime<chrono::Local>>,
    pub online: Option<bool>,
}

impl Default for MonitorSnapshot {
    fn default() -> Self {
        Self { access: AccessState::default(), update: UpdateStatus::Idle, ready: None, install_id: String::new(), hostname: hostname(), review_due: false, last_check: None, online: None }
    }
}

pub enum Command {
    CheckUpdates,
    RecheckAccess,
    SubmitReview { rating: u8, name: String, message: String, reply: Sender<Result<String, String>> },
    ReviewPromptShown,
    ReviewDecline { never: bool },
    Shutdown(Sender<()>),
}

#[derive(Clone)]
pub struct Monitor {
    pub state: Arc<Mutex<MonitorSnapshot>>,
    tx: Sender<Command>,
}

impl Monitor {
    pub fn start(ctx: egui::Context) -> Self {
        let state = Arc::new(Mutex::new(MonitorSnapshot::default()));
        let (tx, rx) = channel();
        let shared = state.clone();
        // Development/test runs can opt out of all Monitor traffic.
        if std::env::var_os("PDFSTUDIO_NO_MONITOR").is_some() {
            std::thread::spawn(move || {
                while let Ok(cmd) = rx.recv() {
                    if let Command::Shutdown(done) = cmd {
                        let _ = done.send(());
                    }
                }
            });
            return Self { state, tx };
        }
        std::thread::Builder::new().name("monitor".into()).spawn(move || Worker::new(shared, ctx).run(rx)).expect("monitor thread");
        Self { state, tx }
    }

    pub fn snapshot(&self) -> MonitorSnapshot {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn send(&self, command: Command) {
        let _ = self.tx.send(command);
    }

    /// Sends the session "close" event (waits briefly so it is not lost when the window closes).
    pub fn shutdown(&self) {
        let (tx, rx) = channel();
        if self.tx.send(Command::Shutdown(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(2500));
        }
    }
}

pub fn hostname() -> String {
    hostname::get().map(|h| h.to_string_lossy().to_string()).unwrap_or_else(|_| "unknown".into()).chars().take(64).collect()
}

fn local_ip() -> String {
    // Route lookup without sending traffic: the OS picks the outbound interface for a UDP "connection".
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_default()
}

fn os_label() -> String {
    if cfg!(windows) { "Windows".into() } else { std::env::consts::OS.to_string() }
}

fn gateway_candidates(params: &[(&str, String)]) -> Vec<String> {
    let query: String = params.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{}={}", k, urlencode(v))).collect::<Vec<_>>().join("&");
    let canonical = format!("{BASE_URL}/client-gateway.php?{query}");
    let direct = canonical.replace("/pdfstudio-monitor/api/", "/pdfstudio-monitor/public/api/");
    vec![canonical, direct]
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn agent(timeout: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(timeout)).max_redirects(0).user_agent(format!("PdfStudio/{}", version())).build();
    config.into()
}

enum Delivery {
    Delivered(Value),
    Retry(String),
    Permanent(String),
}

fn post_json(payload: &Value, timeout: Duration) -> Delivery {
    let candidates = gateway_candidates(&[("resource", "telemetry".into())]);
    let mut last = String::from("The Monitor could not be reached.");
    let mut last_status = 0u16;
    for (i, url) in candidates.iter().enumerate() {
        match agent(timeout).post(url).header("Accept", "application/json").header("ngrok-skip-browser-warning", "1").header("Content-Type", "application/json").send(payload.to_string()) {
            Ok(mut response) => {
                let status = response.status().as_u16();
                last_status = status;
                let body = response.body_mut().with_config().limit(1024 * 1024).read_to_string().unwrap_or_default();
                let parsed: Option<Value> = serde_json::from_str(&body).ok();
                if (200..300).contains(&status) && parsed.as_ref().and_then(|v| v.get("ok")).and_then(|v| v.as_bool()) == Some(true) {
                    return Delivery::Delivered(parsed.unwrap());
                }
                let detail = parsed.as_ref().and_then(|v| v.get("error")).and_then(|v| v.as_str()).unwrap_or("").to_string();
                last = format!("HTTP {status}{}", if detail.is_empty() { String::new() } else { format!(": {detail}") });
                if i + 1 < candidates.len() && (matches!(status, 301..=308 | 401 | 403 | 404 | 405) || (200..300).contains(&status)) {
                    continue;
                }
                break;
            }
            Err(error) => {
                last = format!("could not be reached: {error}");
                last_status = 0;
                break;
            }
        }
    }
    log(&format!("Monitor reporting: {last}"));
    if last_status == 0 || last_status >= 500 || matches!(last_status, 301..=308 | 408 | 425 | 429) { Delivery::Retry(last) } else { Delivery::Permanent(last) }
}

fn get_json(params: &[(&str, String)], timeout: Duration) -> Result<Value, String> {
    let mut last = String::from("The Monitor could not be reached.");
    for url in gateway_candidates(params) {
        match agent(timeout).get(&url).header("Accept", "application/json").header("ngrok-skip-browser-warning", "1").call() {
            Ok(mut response) => {
                let status = response.status().as_u16();
                let body = response.body_mut().with_config().limit(8 * 1024 * 1024).read_to_string().unwrap_or_default();
                match serde_json::from_str::<Value>(&body) {
                    Ok(v) if (200..300).contains(&status) => return Ok(v),
                    Ok(v) => last = format!("HTTP {status}: {}", v.get("error").and_then(|e| e.as_str()).unwrap_or("")),
                    Err(_) => last = format!("HTTP {status} without valid JSON"),
                }
            }
            Err(error) => return Err(format!("could not be reached: {error}")),
        }
    }
    Err(last)
}

pub fn log(message: &str) {
    let path = crate::paths::file("monitor-usage.log");
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 256 * 1024 {
            let _ = std::fs::rename(&path, path.with_extension("log.old"));
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let clean: String = message.chars().filter(|c| !c.is_control()).take(700).collect();
        let _ = writeln!(file, "{} | {clean}", chrono::Utc::now().to_rfc3339());
    }
}

// File names and formats match the Electron build (same %APPDATA%\PDF Studio folder), so an upgraded
// computer keeps its install ID, queued events and any cached access lock.
const IDENTITY_FILE: &str = "monitor-usage.json";
const QUEUE_FILE: &str = "monitor-usage-queue.json";
const ACCESS_FILE: &str = "monitor-access.json";
const REVIEW_FILE: &str = "review-state-rust.json";

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Identity {
    install_id: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AccessCache {
    enabled: bool,
    reason: String,
    updated_at: i64,
    updated_by: String,
    install_id: String,
    hostname: String,
    checked_at: i64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ReviewState {
    total_usage_seconds: u64,
    usage_seconds_at_review: u64,
    submitted_at: i64,
    prompt_shown_at: i64,
    snoozed_until: i64,
    never: bool,
    pending: Vec<Value>,
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    std::fs::read(crate::paths::file(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(name: &str, value: &T) {
    if let Ok(bytes) = serde_json::to_vec(value) {
        let _ = crate::paths::write_atomic(&crate::paths::file(name), &bytes);
    }
}

struct Worker {
    state: Arc<Mutex<MonitorSnapshot>>,
    ctx: egui::Context,
    install_id: String,
    session_id: String,
    started_at: i64,
    started: Instant,
    accounted: Instant,
    queue: Vec<Value>,
    review: ReviewState,
    access_poll: Duration,
    access_failures: u32,
}

impl Worker {
    fn new(state: Arc<Mutex<MonitorSnapshot>>, ctx: egui::Context) -> Self {
        let mut identity: Identity = read_json(IDENTITY_FILE);
        if identity.install_id.len() < 16 {
            identity.install_id = random_hex(16);
            write_json(IDENTITY_FILE, &identity);
        }
        let queue: Vec<Value> = read_json(QUEUE_FILE);
        let mut review: ReviewState = read_json(REVIEW_FILE);
        if !crate::paths::file(REVIEW_FILE).exists() {
            // Carry over the Electron build's review history once.
            if let Ok(old) = std::fs::read(crate::paths::file("review-state.json")).map(|b| serde_json::from_slice::<Value>(&b).unwrap_or_default()) {
                review.total_usage_seconds = old.get("totalUsageSeconds").and_then(|v| v.as_u64()).unwrap_or(0);
                if old.get("submittedAt").and_then(|v| v.as_i64()).unwrap_or(0) > 0 {
                    review.submitted_at = chrono::Utc::now().timestamp();
                }
                review.never = old.get("neverAskAgain").and_then(|v| v.as_bool()).unwrap_or(false);
            }
        }
        // A cached "disabled" policy locks immediately, even offline.
        let cache: Option<AccessCache> = std::fs::read(crate::paths::file(ACCESS_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
        if let Ok(mut s) = state.lock() {
            s.install_id = identity.install_id.clone();
            if let Some(cache) = cache {
                if !cache.enabled {
                    s.access.locked = true;
                    s.access.reason = cache.reason;
                    s.access.updated_by = cache.updated_by;
                }
            }
        }
        Self {
            state,
            ctx,
            install_id: identity.install_id,
            session_id: random_hex(16),
            started_at: chrono::Utc::now().timestamp(),
            started: Instant::now(),
            accounted: Instant::now(),
            queue,
            review,
            access_poll: Duration::from_secs(30),
            access_failures: 0,
        }
    }

    fn update<F: FnOnce(&mut MonitorSnapshot)>(&self, f: F) {
        if let Ok(mut s) = self.state.lock() {
            f(&mut s);
        }
        self.ctx.request_repaint();
    }

    fn payload(&self, event: &str) -> Value {
        json!({
            "event": event,
            "app_id": APP_ID,
            "app": APP_ID,
            "session_id": self.session_id,
            "install_id": self.install_id,
            "version": version(),
            "os": os_label(),
            "hostname": hostname(),
            "local_ip": local_ip(),
            "started_at": self.started_at,
            "seconds": self.started.elapsed().as_secs(),
        })
    }

    fn adopt_install_id(&mut self, value: &Value) {
        if let Some(id) = value.get("install_id").and_then(|v| v.as_str()) {
            let id = id.trim().to_lowercase();
            if id.len() >= 16 && id.len() <= 128 && id.chars().all(|c| c.is_ascii_hexdigit()) && id != self.install_id {
                self.install_id = id.clone();
                write_json(IDENTITY_FILE, &Identity { install_id: id.clone() });
                self.update(|s| s.install_id = id);
            }
        }
    }

    fn send_event(&mut self, payload: Value) {
        match post_json(&payload, Duration::from_secs(8)) {
            Delivery::Delivered(v) => {
                self.adopt_install_id(&v);
                self.update(|s| s.online = Some(true));
                self.flush_queue();
            }
            Delivery::Retry(_) => {
                self.update(|s| s.online = Some(false));
                let key = format!("{}:{}", payload["session_id"], payload["event"]);
                self.queue.retain(|item| format!("{}:{}", item["session_id"], item["event"]) != key);
                self.queue.push(payload);
                if self.queue.len() > 100 {
                    let excess = self.queue.len() - 100;
                    self.queue.drain(..excess);
                }
                write_json(QUEUE_FILE, &self.queue);
            }
            Delivery::Permanent(_) => {}
        }
    }

    fn flush_queue(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let mut remaining = Vec::new();
        let mut transient = false;
        for item in std::mem::take(&mut self.queue) {
            if transient {
                remaining.push(item);
                continue;
            }
            match post_json(&item, Duration::from_secs(6)) {
                Delivery::Delivered(_) => {}
                Delivery::Retry(_) => {
                    transient = true;
                    remaining.push(item);
                }
                Delivery::Permanent(_) => {}
            }
        }
        self.queue = remaining;
        write_json(QUEUE_FILE, &self.queue);
    }

    fn check_access(&mut self) {
        self.update(|s| s.access.checking = true);
        let params = [
            ("resource", "access".to_string()),
            ("app_id", APP_ID.to_string()),
            ("app", APP_ID.to_string()),
            ("install_id", self.install_id.clone()),
            ("version", version().to_string()),
            ("hostname", hostname()),
            ("local_ip", local_ip()),
        ];
        let result = get_json(&params, Duration::from_secs(8));
        match result.as_ref().ok().and_then(parse_policy) {
            Some((enabled, reason, updated_by, poll)) => {
                self.access_failures = 0;
                self.access_poll = Duration::from_secs(poll);
                if let Ok(v) = &result {
                    self.adopt_install_id(v);
                }
                write_json(
                    ACCESS_FILE,
                    &AccessCache {
                        enabled,
                        reason: reason.clone(),
                        updated_at: 0,
                        updated_by: updated_by.clone(),
                        install_id: self.install_id.clone(),
                        hostname: hostname(),
                        checked_at: chrono::Utc::now().timestamp_millis(),
                    },
                );
                self.update(|s| {
                    s.access.locked = !enabled;
                    s.access.reason = reason;
                    s.access.updated_by = updated_by;
                    s.access.checking = false;
                    s.access.last_message.clear();
                    s.online = Some(true);
                });
            }
            None => {
                self.access_failures += 1;
                let message = result.err().unwrap_or_else(|| "The Monitor returned an invalid access policy.".into());
                log(&format!("Access policy check failed (keeping the current state): {message}"));
                self.update(|s| {
                    s.access.checking = false;
                    s.access.last_message = message;
                });
            }
        }
    }

    fn access_delay(&self) -> Duration {
        if self.access_failures > 0 {
            let seconds = (30u64 * 2u64.pow((self.access_failures - 1).min(3))).min(60);
            Duration::from_secs(seconds)
        } else {
            self.access_poll
        }
    }

    fn check_updates(&mut self) {
        self.update(|s| {
            s.update = UpdateStatus::Checking;
            s.last_check = Some(chrono::Local::now());
        });
        match self.check_updates_inner() {
            Ok(status) => self.update(|s| s.update = status),
            Err(error) => {
                log(&format!("Update check failed: {error}"));
                self.update(|s| s.update = UpdateStatus::Error(error));
            }
        }
    }

    fn check_updates_inner(&mut self) -> Result<UpdateStatus, String> {
        let params = [
            ("resource", "update".to_string()),
            ("action", "latest".to_string()),
            ("app", APP_ID.to_string()),
            ("app_id", APP_ID.to_string()),
            ("version", version().to_string()),
            ("install_id", self.install_id.clone()),
            ("hostname", hostname()),
            ("local_ip", local_ip()),
        ];
        let data = get_json(&params, Duration::from_secs(15))?;
        if data.get("ok").and_then(|v| v.as_bool()) == Some(false) {
            return Err(data.get("error").and_then(|e| e.as_str()).unwrap_or("The Monitor returned an unexpected update response.").to_string());
        }
        let Some(latest) = data.get("latest").filter(|v| v.is_object()) else {
            let blocked = data.get("status").and_then(|s| s.as_str()) == Some("rollout_blocked");
            return Ok(UpdateStatus::UpToDate(if blocked {
                "The Monitor is holding this update until the required release is available.".into()
            } else {
                "No release is currently available on the update channel.".into()
            }));
        };
        let latest_version = latest.get("version").and_then(|v| v.as_str()).unwrap_or("").trim().trim_start_matches(['v', 'V']).to_string();
        if compare_versions(&latest_version, version()) != std::cmp::Ordering::Greater {
            return Ok(UpdateStatus::UpToDate(format!("PDF Studio {} is up to date (latest on Monitor: {}).", version(), if latest_version.is_empty() { version() } else { &latest_version })));
        }
        let notes = latest.get("notes").or_else(|| data.get("notes")).and_then(|n| n.as_str()).unwrap_or("").chars().take(24000).collect::<String>();
        let sha = latest.get("sha256").and_then(|v| v.as_str()).unwrap_or("").trim().trim_start_matches("sha256:").trim_start_matches("sha256=").to_lowercase();
        if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("The Monitor did not provide a valid SHA-256 checksum for this update.".into());
        }
        let size = latest.get("size").or_else(|| data.get("size")).and_then(|v| v.as_u64()).unwrap_or(0);
        if size == 0 || size > 1024 * 1024 * 1024 {
            return Err("The Monitor returned an invalid size for this update.".into());
        }
        // Already staged and verified?
        let dir = crate::paths::data_dir().join("updates");
        let _ = std::fs::create_dir_all(&dir);
        let target = dir.join(format!("PDF-Studio-{latest_version}-Portable.exe"));
        if target.exists() && file_sha256(&target).as_deref() == Some(sha.as_str()) {
            self.ready(&latest_version, &notes, target.clone());
            return Ok(UpdateStatus::Ready { version: latest_version, notes });
        }
        // Prefer the cached ZIP package when offered (smaller), falling back to the raw EXE.
        let package = latest.get("package").filter(|p| p.get("format").and_then(|f| f.as_str()) == Some("zip"));
        let mut downloaded = false;
        if let Some(pkg) = package {
            let pkg_sha = pkg.get("sha256").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let pkg_size = pkg.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            if pkg_sha.len() == 64 && pkg_size > 0 {
                let zip_path = dir.join(format!("PDF-Studio-{latest_version}.zip"));
                let params = [
                    ("resource", "update".to_string()),
                    ("action", "download".to_string()),
                    ("app", APP_ID.to_string()),
                    ("app_id", APP_ID.to_string()),
                    ("version", latest_version.clone()),
                    ("format", "zip".to_string()),
                ];
                if self.download(&params, &zip_path, &pkg_sha, pkg_size, &latest_version).is_ok() {
                    if extract_entry(&zip_path, "PdfStudio.exe", &target).is_ok() && file_sha256(&target).as_deref() == Some(sha.as_str()) {
                        downloaded = true;
                    }
                    let _ = std::fs::remove_file(&zip_path);
                }
            }
        }
        if !downloaded {
            let params = [("resource", "update".to_string()), ("action", "download".to_string()), ("app", APP_ID.to_string()), ("app_id", APP_ID.to_string()), ("version", latest_version.clone())];
            self.download(&params, &target, &sha, size, &latest_version)?;
        }
        self.ready(&latest_version, &notes, target);
        Ok(UpdateStatus::Ready { version: latest_version, notes })
    }

    fn ready(&self, version: &str, notes: &str, path: PathBuf) {
        let ready = ReadyUpdate { version: version.to_string(), notes: notes.to_string(), path };
        self.update(|s| s.ready = Some(ready));
    }

    fn download(&self, params: &[(&str, String)], target: &PathBuf, sha: &str, size: u64, version: &str) -> Result<(), String> {
        let part = target.with_extension("part");
        let mut last = String::from("The update could not be downloaded.");
        for url in gateway_candidates(params) {
            let response = agent(Duration::from_secs(30 * 60)).get(&url).header("ngrok-skip-browser-warning", "1").call();
            let mut response = match response {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    last = format!("HTTP {}", r.status().as_u16());
                    continue;
                }
                Err(e) => return Err(format!("Download failed: {e}")),
            };
            let mut reader = response.body_mut().with_config().limit(size + 1024).reader();
            let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
            let mut hasher = Sha256::new();
            let mut done = 0u64;
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
                if n == 0 {
                    break;
                }
                file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                hasher.update(&buf[..n]);
                done += n as u64;
                let fraction = done as f32 / size.max(1) as f32;
                let v = version.to_string();
                self.update(|s| s.update = UpdateStatus::Downloading { version: v, fraction });
            }
            drop(file);
            let digest = hex::encode(hasher.finalize());
            if digest != sha || done != size {
                let _ = std::fs::remove_file(&part);
                return Err("The downloaded update failed verification (checksum or size mismatch) and was discarded.".into());
            }
            let _ = std::fs::remove_file(target);
            std::fs::rename(&part, target).map_err(|e| e.to_string())?;
            return Ok(());
        }
        Err(last)
    }

    fn account_usage(&mut self) {
        let elapsed = self.accounted.elapsed().as_secs();
        self.accounted = Instant::now();
        self.review.total_usage_seconds += elapsed;
        let now = chrono::Utc::now().timestamp();
        let since_review = self.review.total_usage_seconds.saturating_sub(self.review.usage_seconds_at_review);
        let due = !self.review.never && self.review.submitted_at == 0 && now >= self.review.snoozed_until && since_review >= REVIEW_AFTER_SECONDS && self.review.prompt_shown_at == 0;
        write_json(REVIEW_FILE, &self.review);
        self.update(|s| s.review_due = due);
    }

    fn flush_reviews(&mut self) -> Result<usize, String> {
        let mut delivered = 0;
        let mut remaining = Vec::new();
        let mut error = None;
        for review in std::mem::take(&mut self.review.pending) {
            match post_json(&review, Duration::from_secs(10)) {
                Delivery::Delivered(_) => delivered += 1,
                Delivery::Retry(message) => {
                    error = Some(message);
                    remaining.push(review);
                }
                Delivery::Permanent(message) => error = Some(message),
            }
        }
        self.review.pending = remaining;
        write_json(REVIEW_FILE, &self.review);
        match (delivered, error) {
            (0, Some(e)) => Err(e),
            (n, _) => Ok(n),
        }
    }

    fn run(mut self, rx: Receiver<Command>) {
        self.flush_queue();
        let open = self.payload("open");
        self.send_event(open);
        self.check_access();
        let _ = self.flush_reviews();
        let mut next_heartbeat = Instant::now() + HEARTBEAT;
        let mut next_access = Instant::now() + self.access_delay();
        let mut next_update = Instant::now() + Duration::from_secs(20);
        loop {
            let now = Instant::now();
            let next = next_heartbeat.min(next_access).min(next_update);
            let wait = next.saturating_duration_since(now);
            match rx.recv_timeout(wait) {
                Ok(Command::CheckUpdates) => {
                    self.check_updates();
                    next_update = Instant::now() + UPDATE_INTERVAL;
                }
                Ok(Command::RecheckAccess) => {
                    self.check_access();
                    next_access = Instant::now() + self.access_delay();
                }
                Ok(Command::ReviewPromptShown) => {
                    self.review.prompt_shown_at = chrono::Utc::now().timestamp();
                    write_json(REVIEW_FILE, &self.review);
                    self.update(|s| s.review_due = false);
                }
                Ok(Command::ReviewDecline { never }) => {
                    if never {
                        self.review.never = true;
                    } else {
                        self.review.snoozed_until = chrono::Utc::now().timestamp() + 7 * 24 * 3600;
                        self.review.prompt_shown_at = 0;
                    }
                    write_json(REVIEW_FILE, &self.review);
                    self.update(|s| s.review_due = false);
                }
                Ok(Command::SubmitReview { rating, name, message, reply }) => {
                    self.account_usage();
                    let name = if name.trim().is_empty() { hostname() } else { name.trim().chars().filter(|c| !c.is_control()).take(60).collect() };
                    let message: String = message.chars().filter(|c| !c.is_control() || *c == '\n').take(1500).collect();
                    let review_id = random_hex(16);
                    let mut payload = self.payload("review");
                    payload["session_id"] = json!(review_id);
                    payload["client_review_id"] = json!(review_id);
                    payload["started_at"] = json!(chrono::Utc::now().timestamp());
                    payload["seconds"] = json!(0);
                    payload["rating"] = json!(rating.clamp(1, 5));
                    payload["name"] = json!(name);
                    payload["message"] = json!(message.trim());
                    self.review.pending.push(payload);
                    self.review.submitted_at = chrono::Utc::now().timestamp();
                    self.review.usage_seconds_at_review = self.review.total_usage_seconds;
                    write_json(REVIEW_FILE, &self.review);
                    let result = match self.flush_reviews() {
                        Ok(n) if n > 0 => Ok("Thank you! Your review was sent.".to_string()),
                        Ok(_) | Err(_) => Ok("Thank you! Your review is saved and will be sent when the Monitor is reachable.".to_string()),
                    };
                    self.update(|s| s.review_due = false);
                    let _ = reply.send(result);
                }
                Ok(Command::Shutdown(done)) => {
                    self.account_usage();
                    let close = self.payload("close");
                    match post_json(&close, Duration::from_millis(2000)) {
                        Delivery::Delivered(_) | Delivery::Permanent(_) => {}
                        Delivery::Retry(_) => {
                            self.queue.push(close);
                            write_json(QUEUE_FILE, &self.queue);
                        }
                    }
                    let _ = done.send(());
                    return;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            let now = Instant::now();
            if now >= next_heartbeat {
                self.account_usage();
                let beat = self.payload("heartbeat");
                self.send_event(beat);
                if !self.review.pending.is_empty() {
                    let _ = self.flush_reviews();
                }
                next_heartbeat = now + HEARTBEAT;
            }
            if now >= next_access {
                self.check_access();
                next_access = Instant::now() + self.access_delay();
            }
            if now >= next_update {
                let ready = self.state.lock().map(|s| s.ready.is_some()).unwrap_or(false);
                if !ready {
                    self.check_updates();
                }
                next_update = Instant::now() + UPDATE_INTERVAL;
            }
        }
    }
}

/// Validates a gateway access answer. Anything malformed returns `None` and never changes the lock state.
fn parse_policy(value: &Value) -> Option<(bool, String, String, u64)> {
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return None;
    }
    let app = value.get("app_id").or_else(|| value.get("app")).and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    if app != APP_ID {
        return None;
    }
    let state = value.get("access_state").and_then(|v| v.as_str());
    let mut enabled = match (value.get("enabled").and_then(|v| v.as_bool()), state) {
        (Some(e), _) => e,
        (None, Some("disabled")) => false,
        (None, Some("enabled")) => true,
        _ => return None,
    };
    if state == Some("disabled") {
        enabled = false;
    }
    let clean = |key: &str, max: usize| value.get(key).and_then(|v| v.as_str()).unwrap_or("").chars().filter(|c| !c.is_control()).take(max).collect::<String>();
    let poll = value.get("poll_after").and_then(|v| v.as_u64()).unwrap_or(30).clamp(15, 300);
    Some((enabled, clean("reason", 500), clean("updated_by", 120), poll))
}

pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| s.split(['.', '-', '+']).take(3).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parse(a).cmp(&parse(b))
}

fn random_hex(bytes: usize) -> String {
    let data: Vec<u8> = (0..bytes).map(|_| rand::random::<u8>()).collect();
    hex::encode(data)
}

fn file_sha256(path: &PathBuf) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

fn extract_entry(zip_path: &PathBuf, entry: &str, target: &PathBuf) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut inner = archive.by_name(entry).map_err(|e| e.to_string())?;
    let mut out = std::fs::File::create(target).map_err(|e| e.to_string())?;
    std::io::copy(&mut inner, &mut out).map_err(|e| e.to_string())?;
    Ok(())
}

/// Replaces the running portable EXE with the verified update and restarts (Windows): a small script waits
/// for this process to exit, swaps the files (keeping a backup until the new copy starts) and relaunches.
pub fn apply_update(ready: &ReadyUpdate) -> Result<(), String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    if !ready.path.exists() {
        return Err("The staged update file is missing. Check for updates again.".into());
    }
    #[cfg(windows)]
    {
        let script = crate::paths::data_dir().join("updates").join("apply-update.cmd");
        let backup = current.with_extension("exe.old");
        let pid = std::process::id();
        let body = format!(
            "@echo off\r\nsetlocal\r\n:wait\r\ntasklist /FI \"PID eq {pid}\" | find \"{pid}\" >nul && (timeout /t 1 /nobreak >nul & goto wait)\r\nmove /y \"{cur}\" \"{bak}\" >nul\r\ncopy /y \"{new}\" \"{cur}\" >nul || (move /y \"{bak}\" \"{cur}\" >nul & goto end)\r\nstart \"\" \"{cur}\"\r\ndel /q \"{new}\" >nul 2>&1\r\ntimeout /t 5 /nobreak >nul\r\ndel /q \"{bak}\" >nul 2>&1\r\n:end\r\ndel \"%~f0\"\r\n",
            cur = current.display(),
            bak = backup.display(),
            new = ready.path.display()
        );
        std::fs::write(&script, body).map_err(|e| e.to_string())?;
        crate::util::command("cmd").arg("/C").arg(&script).spawn().map_err(|e| format!("Could not start the updater: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = current;
        Err("Automatic update installation is available in the Windows build.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_parsing_fails_safe() {
        assert_eq!(parse_policy(&json!({"ok": true, "app_id": "pdfstudio", "enabled": true})).map(|p| p.0), Some(true));
        assert_eq!(parse_policy(&json!({"ok": true, "app_id": "pdfstudio", "enabled": true, "access_state": "disabled"})).map(|p| p.0), Some(false));
        assert!(parse_policy(&json!({"ok": true, "app_id": "other", "enabled": false})).is_none());
        assert!(parse_policy(&json!({"ok": false})).is_none());
        assert_eq!(parse_policy(&json!({"ok": true, "app": "pdfstudio", "access_state": "enabled", "poll_after": 5})).map(|p| p.3), Some(15));
    }

    #[test]
    fn versions() {
        assert_eq!(compare_versions("4.0.1", "4.0.0"), std::cmp::Ordering::Greater);
        assert_eq!(compare_versions("3.0.10", "4.0.0"), std::cmp::Ordering::Less);
        assert_eq!(compare_versions("4.0.0", "4.0.0"), std::cmp::Ordering::Equal);
    }

    #[test]
    fn gateway_urls() {
        let urls = gateway_candidates(&[("resource", "access".into()), ("hostname", "POS 1".into())]);
        assert!(urls[0].contains("/pdfstudio-monitor/api/client-gateway.php?resource=access&hostname=POS%201"));
        assert!(urls[1].contains("/pdfstudio-monitor/public/api/"));
    }
}
