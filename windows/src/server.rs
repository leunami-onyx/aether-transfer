//! Server HTTP std-only: streaming file besar, Range, ZIP store,
//! upload multipart streaming, PIN + sesi, anti path-traversal.

use crate::config::{rand_u64, Config};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

pub struct ServerState {
    pub cfg: Mutex<Config>,
    sessions: Mutex<HashSet<String>>,
    pub running: AtomicBool,
    pub requests: std::sync::atomic::AtomicU64,
    /// Mode Publik: satu folder khusus, read-only, PIN segar,
    /// berhenti sendiri saat deadline lewat.
    pub public: bool,
    pub deadline: Option<Instant>,
    login_guard: Mutex<LoginGuard>,
}

/// Rate-limit login per alamat IP: 5 Incorrect PIN beruntun mengunci
/// percobaan berikutnya, kunci berlipat 30 dtk -> maks 5 menit.
/// PIN benar (di luar masa kunci) mereset hitungan.
#[derive(Default)]
pub struct LoginGuard {
    entries: HashMap<String, (u32, Option<Instant>, u32)>, // gagal, terkunci s/d, level kunci
}

impl LoginGuard {
    /// Sisa kunci dalam detik bila IP sedang terkunci.
    pub fn locked_for(&self, ip: &str, now: Instant) -> Option<u64> {
        let (_, until, _) = self.entries.get(ip)?;
        let until = (*until)?;
        if until > now { Some((until - now).as_secs() + 1) } else { None }
    }
    pub fn record_failure(&mut self, ip: &str, now: Instant) {
        let e = self.entries.entry(ip.to_string()).or_insert((0, None, 0));
        e.0 += 1;
        if e.0 >= 5 {
            e.0 = 0;
            e.2 = (e.2 + 1).min(5);
            let secs = (30u64 << (e.2 - 1)).min(300);
            e.1 = Some(now + Duration::from_secs(secs));
        }
    }
    pub fn record_success(&mut self, ip: &str) { self.entries.remove(ip); }
}

pub fn expired(deadline: Option<Instant>, now: Instant) -> bool {
    deadline.map(|d| now >= d).unwrap_or(false)
}

pub struct ServerHandle {
    pub state: Arc<ServerState>,
    pub port: u16,
}

pub fn start(cfg: Config) -> std::io::Result<ServerHandle> {
    start_mode(cfg, false, None)
}

/// Mode Publik: server berhenti sendiri setelah `minutes` menit,
/// sesi dibersihkan. PIN segar dibuat pemanggil (tidak disimpan).
pub fn start_public(cfg: Config, minutes: u64) -> std::io::Result<ServerHandle> {
    start_mode(cfg, true, Some(Duration::from_secs(minutes.max(1) * 60)))
}

fn start_mode(cfg: Config, public: bool, ttl: Option<Duration>) -> std::io::Result<ServerHandle> {
    let listener = TcpListener::bind(("0.0.0.0", cfg.port))?;
    let port = listener.local_addr()?.port();
    let deadline = ttl.map(|t| Instant::now() + t);
    let state = Arc::new(ServerState {
        cfg: Mutex::new(cfg),
        sessions: Mutex::new(HashSet::new()),
        running: AtomicBool::new(true),
        requests: std::sync::atomic::AtomicU64::new(0),
        public,
        deadline,
        login_guard: Mutex::new(LoginGuard::default()),
    });
    if let Some(ttl) = ttl {
        // Auto-stop: sesudah tenggat, sesi dibuang dan accept
        // dibangunkan supaya thread listener keluar.
        let st = state.clone();
        std::thread::spawn(move || {
            std::thread::sleep(ttl);
            st.sessions.lock().unwrap().clear();
            st.running.store(false, Ordering::SeqCst);
            let _ = TcpStream::connect(("127.0.0.1", port));
        });
    }
    let st = state.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if !st.running.load(Ordering::SeqCst) { break; }
            if let Ok(s) = stream {
                let st2 = st.clone();
                std::thread::spawn(move || { let _ = handle(s, st2); });
            }
        }
    });
    Ok(ServerHandle { state, port })
}

impl ServerHandle {
    pub fn stop(&self) {
        // Sesi lama tidak berlaku lagi sesudah berhenti / ganti mode.
        self.state.sessions.lock().unwrap().clear();
        self.state.running.store(false, Ordering::SeqCst);
        // Bangunkan accept() supaya thread keluar.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

// ---------- util ----------

pub fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(v) = u8::from_str_radix(hex, 16) { out.push(v); i += 3; }
                else { out.push(bytes[i]); i += 1; }
            }
            b'+' => { out.push(b' '); i += 1; }
            b => { out.push(b); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_get(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key { return Some(url_decode(v)); }
        }
    }
    None
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Selesaikan `rel` di dalam `root`. Tolak `..`, path absolut, dan
/// symlink yang keluar root (canonicalize + starts_with).
pub fn resolve(root: &Path, rel: &str) -> Option<PathBuf> {
    let root_canon = root.canonicalize().ok()?;
    let mut joined = root_canon.clone();
    for part in rel.replace('\\', "/").split('/') {
        if part.is_empty() || part == "." { continue; }
        if part == ".." { return None; }
        let p = Path::new(part);
        if p.components().count() != 1 { return None; }
        if let Some(Component::Normal(_)) = p.components().next() {
            joined.push(part);
        } else { return None; }
    }
    // Untuk upload file baru, canonicalize target bisa gagal:
    // periksa induk terdekat yang ada.
    let mut check = joined.clone();
    loop {
        if let Ok(canon) = check.canonicalize() {
            if canon.starts_with(&root_canon) { return Some(joined); }
            return None;
        }
        if !check.pop() { return None; }
    }
}

pub fn parse_range(header: &str, len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    if len == 0 { return None; }
    if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        if n == 0 { return None; }
        return Some((len.saturating_sub(n), len - 1));
    }
    let start: u64 = a.parse().ok()?;
    if start >= len { return None; }
    let end: u64 = if b.is_empty() { len - 1 } else { b.parse::<u64>().ok()?.min(len - 1) };
    if end < start { return None; }
    Some((start, end))
}

fn mime(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg", "png" => "image/png", "gif" => "image/gif",
        "webp" => "image/webp", "bmp" => "image/bmp", "avif" => "image/avif",
        "heic" => "image/heic", "heif" => "image/heif",
        "heics" => "image/heic-sequence", "heifs" => "image/heif-sequence",
        "mp4" | "m4v" => "video/mp4", "webm" => "video/webm", "mov" => "video/quicktime",
        "mkv" => "video/x-matroska", "mp3" => "audio/mpeg", "wav" => "audio/wav",
        "m4a" => "audio/mp4", "ogg" => "audio/ogg", "flac" => "audio/flac",
        "pdf" => "application/pdf", "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// MIME video yang benar + petunjuk codec dari isi MP4/MOV
/// (hvc1/hev1 = H.265/HEVC, avc1 = H.264) supaya browser bisa
/// memutuskan decode native. MKV tetap x-matroska: banyak browser
/// menolak kontainernya walau codec-nya H.265.
pub fn mime_for_file(file: &Path, name: &str) -> String {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    if matches!(ext.as_str(), "mp4" | "m4v" | "mov") {
        let base = if ext == "mov" { "video/quicktime" } else { "video/mp4" };
        return match sniff_mp4_codec(file) {
            Some(codec) => format!("{}; codecs=\"{}\"", base, codec),
            None => base.to_string(),
        };
    }
    mime(name).to_string()
}

fn sniff_mp4_codec(file: &Path) -> Option<&'static str> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(file).ok()?;
    let len = f.metadata().ok()?.len();
    let mut buf = vec![0u8; (len.min(4 * 1024 * 1024)) as usize];
    f.read_exact(&mut buf).ok()?;
    let mut found = codec_in(&buf);
    if found.is_none() && len > buf.len() as u64 {
        // moov sering di akhir file hasil rekaman.
        let tail = (len.min(4 * 1024 * 1024)) as usize;
        let mut tbuf = vec![0u8; tail];
        f.seek(SeekFrom::Start(len - tail as u64)).ok()?;
        f.read_exact(&mut tbuf).ok()?;
        found = codec_in(&tbuf);
    }
    found
}

fn codec_in(buf: &[u8]) -> Option<&'static str> {
    let has = |tag: &[u8]| buf.windows(tag.len()).any(|w| w == tag);
    if has(b"hvc1") || has(b"hev1") { Some("hvc1") }
    else if has(b"avc1") { Some("avc1") }
    else if has(b"av01") { Some("av01") }
    else { None }
}

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    crc = !crc;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB88320 } else { crc >> 1 };
        }
    }
    !crc
}

// ---------- HTTP ----------

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

thread_local! {
    /// Koneksi HTTP saat ini boleh dipakai ulang (keep-alive).
    /// Di-set per request oleh handle(); respons membaca dari sini
    /// supaya ratusan thumbnail tidak membuka koneksi baru terus.
    static KEEP_ALIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn conn_header() -> &'static str {
    if KEEP_ALIVE.with(|k| k.get()) { "keep-alive" } else { "close" }
}

fn respond(stream: &mut TcpStream, code: u16, ctype: &str, body: &[u8], extra: &[(&str, String)]) -> std::io::Result<()> {
    let reason = match code { 200 => "OK", 206 => "Partial Content", 400 => "Bad Request",
        401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 416 => "Range Not Satisfiable",
        429 => "Too Many Requests",
        _ => "Error" };
    let cache = if extra.iter().any(|(k, _)| k.eq_ignore_ascii_case("cache-control")) {
        String::new()
    } else { "Cache-Control: no-store\r\n".to_string() };
    let mut head = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: {}\r\n{}",
        code, reason, ctype, body.len(), conn_header(), cache);
    for (k, v) in extra { head.push_str(&format!("{}: {}\r\n", k, v)); }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

fn authed(req: &Request, state: &ServerState) -> bool {
    if let Some(cookie) = req.header("cookie") {
        for part in cookie.split(';') {
            if let Some(tok) = part.trim().strip_prefix("aether_session=") {
                if state.sessions.lock().unwrap().contains(tok) { return true; }
            }
        }
    }
    false
}

fn handle(stream: TcpStream, state: Arc<ServerState>) -> std::io::Result<()> {
    let mut stream = stream;
    let _ = stream.set_nodelay(true);
    // Batas idle antar-request keep-alive dan batas tulis supaya
    // koneksi thumbnail yang menggantung tidak menumpuk thread.
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(120)));
    let peer_ip = stream.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let mut reader = BufReader::with_capacity(64 * 1024, stream.try_clone()?);
    // Keep-alive: satu koneksi melayani banyak GET (thumbnail/list),
    // mengurangi ratusan koneksi TIME_WAIT di folder besar.
    for _ in 0..500 {
        match handle_one(&mut stream, &mut reader, &state, &peer_ip) {
            Ok(true) => continue,
            _ => break,
        }
    }
    Ok(())
}

/// Satu request. Ok(true) = koneksi boleh dipakai request berikutnya.
fn handle_one(stream: &mut TcpStream, reader: &mut BufReader<TcpStream>,
              state: &Arc<ServerState>, peer_ip: &str) -> std::io::Result<bool> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 { return Ok(false); }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let version = parts.next().unwrap_or("HTTP/1.1").to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (url_decode(p), q.to_string()),
        None => (url_decode(&target), String::new()),
    };
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 { break; }
        let h = h.trim_end();
        if h.is_empty() { break; }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
        if headers.len() > 100 { break; }
    }
    let req = Request { method, path, query, headers };
    state.requests.fetch_add(1, Ordering::Relaxed);
    // Keep-alive hanya GET tanpa body: POST (login/upload/ZIP pilihan)
    // selalu tutup supaya body yang belum terbaca tidak mengacaukan
    // request berikutnya di koneksi yang sama.
    let conn = req.header("connection").unwrap_or("").to_lowercase();
    let has_body = req.header("content-length")
        .and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) > 0;
    let keep = req.method == "GET" && !has_body
        && !conn.contains("close")
        && (version != "HTTP/1.0" || conn.contains("keep-alive"));
    KEEP_ALIVE.with(|k| k.set(keep));
    let result = dispatch(stream, reader, state, &req, peer_ip);
    let still = KEEP_ALIVE.with(|k| k.get());
    result.map(|_| keep && still)
}

fn dispatch(stream: &mut TcpStream, reader: &mut BufReader<TcpStream>,
            state: &Arc<ServerState>, req: &Request, peer_ip: &str) -> std::io::Result<()> {

    // Mode Publik lewat tenggat: semua akses ditolak, sesi dibuang.
    if expired(state.deadline, Instant::now()) {
        state.sessions.lock().unwrap().clear();
        state.running.store(false, Ordering::SeqCst);
        return respond(stream, 401, "application/json",
            br#"{"error":"publik-berakhir"}"#, &[]);
    }

    // Login tidak butuh sesi.
    if req.path == "/login" && req.method == "POST" {
        let len: usize = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut body = vec![0u8; len.min(4096)];
        reader.read_exact(&mut body)?;
        let pin = query_get(&String::from_utf8_lossy(&body), "pin").unwrap_or_default();
        if let Some(secs) = state.login_guard.lock().unwrap().locked_for(peer_ip, Instant::now()) {
            return respond(stream, 429, "text/plain",
                format!("Too many incorrect PIN attempts. Try again in {} seconds.", secs).as_bytes(),
                &[("Retry-After", secs.to_string())]);
        }
        let ok = pin == state.cfg.lock().unwrap().pin;
        if ok {
            state.login_guard.lock().unwrap().record_success(peer_ip);
            let tok = format!("{:016x}{:016x}", rand_u64(11), rand_u64(23));
            state.sessions.lock().unwrap().insert(tok.clone());
            return respond(stream, 200, "text/plain", b"ok",
                &[("Set-Cookie", format!("aether_session={}; Path=/; HttpOnly; SameSite=Strict", tok))]);
        }
        state.login_guard.lock().unwrap().record_failure(peer_ip, Instant::now());
        return respond(stream, 401, "text/plain", "Incorrect PIN".as_bytes(), &[]);
    }

    if req.path == "/" {
        return respond(stream, 200, "text/html; charset=utf-8",
            crate::web::INDEX_HTML.as_bytes(), &[]);
    }

    if req.path == "/favicon.ico" {
        return respond(stream, 200, "image/x-icon",
            include_bytes!("../assets/icon.ico"), &[("Cache-Control", "public, max-age=86400".into())]);
    }
    if req.path == "/logo.png" {
        return respond(stream, 200, "image/png",
            include_bytes!("../assets/logo.png"), &[("Cache-Control", "public, max-age=86400".into())]);
    }

    if !authed(&req, &state) {
        // Buang body kecil dulu supaya klien menerima 401 bersih.
        let len: u64 = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
        if len <= 128 * 1024 * 1024 {
            let mut sink = std::io::sink();
            let _ = std::io::copy(&mut reader.by_ref().take(len), &mut sink);
        }
        return respond(stream, 401, "application/json", br#"{"error":"login"}"#, &[]);
    }

    let cfg = state.cfg.lock().unwrap().clone();
    let root_idx: usize = query_get(&req.query, "root").and_then(|v| v.parse().ok()).unwrap_or(0);
    let rel = query_get(&req.query, "path").unwrap_or_default();

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/info") => {
            let roots: Vec<String> = cfg.folders.iter()
                .map(|f| format!("\"{}\"", json_escape(&f.display().to_string()))).collect();
            let sisa = state.deadline.map(|d| d.saturating_duration_since(Instant::now()).as_secs());
            let body = format!("{{\"roots\":[{}],\"upload\":{},\"public\":{},\"expires_in\":{}}}",
                roots.join(","), cfg.allow_upload, state.public,
                sisa.map(|v| v.to_string()).unwrap_or_else(|| "null".into()));
            respond(stream, 200, "application/json", body.as_bytes(), &[])
        }
        ("GET", "/api/list") => {
            let Some(root) = cfg.folders.get(root_idx) else {
                return respond(stream, 404, "text/plain", b"folder not found", &[]);
            };
            let Some(dir) = resolve(root, &rel) else {
                return respond(stream, 403, "text/plain", b"path rejected", &[]);
            };
            match list_json(&dir, &rel) {
                Ok(body) => respond(stream, 200, "application/json", body.as_bytes(), &[]),
                Err(_) => respond(stream, 404, "text/plain", b"not found", &[]),
            }
        }
        ("GET", "/api/search") => {
            let Some(root) = cfg.folders.get(root_idx) else {
                return respond(stream, 404, "text/plain", b"folder not found", &[]);
            };
            let q = query_get(&req.query, "q").unwrap_or_default().to_lowercase();
            let mut items = Vec::new();
            search(root, root, &q, &mut items, 0);
            let body = format!("{{\"items\":[{}]}}", items.join(","));
            respond(stream, 200, "application/json", body.as_bytes(), &[])
        }
        ("GET", "/file") => {
            let Some(root) = cfg.folders.get(root_idx) else {
                return respond(stream, 404, "text/plain", b"folder not found", &[]);
            };
            let Some(file) = resolve(root, &rel) else {
                return respond(stream, 403, "text/plain", b"path rejected", &[]);
            };
            serve_file(stream, &file, req.header("range"),
                       query_get(&req.query, "download").is_some())
        }
        ("GET", "/poster") | ("GET", "/preview") => {
            let preview = req.path == "/preview";
            let Some(root) = cfg.folders.get(root_idx) else {
                return respond(stream, 404, "text/plain", b"folder not found", &[]);
            };
            let Some(file) = resolve(root, &rel) else {
                crate::poster::diag("poster_path_rejected",
                    rel.rsplit('.').next().unwrap_or(""), None);
                return respond(stream, 403, "text/plain", b"path rejected", &[]);
            };
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let heif = crate::poster::is_heif(&name);
            let video = crate::poster::is_video(&name);
            let image = crate::poster::is_thumb_image(&name);
            if !file.is_file() || (preview && !heif) || (!preview && !heif && !video && !image) {
                crate::poster::diag("poster_type_rejected",
                    name.rsplit('.').next().unwrap_or(""), None);
                return respond(stream, 415, "text/plain",
                    if preview { b"not a HEIC/HEIF photo" } else { b"not a video / photo" }, &[]);
            }
            let meta = std::fs::metadata(&file).ok();
            let kind = if preview { "heif-preview" } else if heif { "heif-thumb" }
                else if image { "image-thumb" } else { "video-poster" };
            let key = format!("{}|{}|{}|{}|{}", kind, root_idx, rel,
                meta.as_ref().map(|m| m.len()).unwrap_or(0),
                meta.and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs()).unwrap_or(0));
            let force = query_get(&req.query, "retry").is_some();
            let (img, ctype) = if preview {
                (crate::poster::heif_preview_jpeg(&file, &key), "image/jpeg")
            } else if heif {
                (crate::poster::heif_thumbnail_jpeg(&file, &key, force), "image/jpeg")
            } else if image {
                (crate::poster::image_thumbnail_jpeg(&file, &key, force), "image/jpeg")
            } else {
                (crate::poster::video_poster_bmp(&file, &key, force), "image/bmp")
            };
            match img {
                Some(bytes) => respond(stream, 200, ctype, &bytes,
                    &[("Cache-Control", "private, max-age=3600".to_string())]),
                None => respond(stream, 404, "text/plain",
                    if heif || image { b"photo thumbnail unavailable" } else { b"cover unavailable" }, &[]),
            }
        }
        ("GET", "/zip") => {
            let Some(root) = cfg.folders.get(root_idx) else {
                return respond(stream, 404, "text/plain", b"folder not found", &[]);
            };
            let Some(dir) = resolve(root, &rel) else {
                return respond(stream, 403, "text/plain", b"path rejected", &[]);
            };
            if !dir.is_dir() {
                return respond(stream, 404, "text/plain", b"not a folder", &[]);
            }
            serve_zip(stream, &dir)
        }
        ("POST", "/zip-selected") => {
            let len: usize = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            if len == 0 || len > 1024 * 1024 {
                return respond(stream, 400, "text/plain", b"invalid selection", &[]);
            }
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body)?;
            let form = String::from_utf8_lossy(&body).into_owned();
            let sel_root: usize = query_get(&form, "root").and_then(|v| v.parse().ok()).unwrap_or(root_idx);
            let Some(root) = cfg.folders.get(sel_root) else {
                return respond(stream, 404, "text/plain", b"folder not found", &[]);
            };
            let paths_json = query_get(&form, "paths").unwrap_or_default();
            let rels = parse_json_string_array(&paths_json);
            if rels.is_empty() || rels.len() > 2000 {
                return respond(stream, 400, "text/plain", b"nothing selected", &[]);
            }
            match selected_zip_entries(root, &rels) {
                Some(files) if !files.is_empty() => serve_zip_entries(stream, "aether-transfer-pilihan", files),
                _ => respond(stream, 403, "text/plain", b"selection rejected / empty", &[]),
            }
        }
        ("POST", "/upload") => {
            if !cfg.allow_upload {
                // Buang body dulu supaya browser menerima 403,
                // bukan koneksi reset.
                let len: u64 = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
                if len <= 128 * 1024 * 1024 {
                    let mut sink = std::io::sink();
                    let _ = std::io::copy(&mut reader.by_ref().take(len), &mut sink);
                }
                return respond(stream, 403, "text/plain",
                    "Upload is disabled in the server app (read-only mode).".as_bytes(), &[]);
            }
            let Some(root) = cfg.folders.get(root_idx) else {
                return respond(stream, 404, "text/plain", b"folder not found", &[]);
            };
            let Some(dir) = resolve(root, &rel) else {
                return respond(stream, 403, "text/plain", b"path rejected", &[]);
            };
            if !dir.is_dir() {
                return respond(stream, 404, "text/plain", b"destination folder not found", &[]);
            }
            let ctype = req.header("content-type").unwrap_or("").to_string();
            let boundary = ctype.split("boundary=").nth(1).unwrap_or("").trim().to_string();
            let len: u64 = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            if boundary.is_empty() || len == 0 {
                return respond(stream, 400, "text/plain", b"invalid upload", &[]);
            }
            match receive_upload(reader, &boundary, len, &dir) {
                Ok(name) => respond(stream, 200, "text/plain",
                    format!("saved: {}", name).as_bytes(), &[]),
                Err(e) => respond(stream, 400, "text/plain",
                    format!("upload failed: {}", e).as_bytes(), &[]),
            }
        }
        _ => respond(stream, 404, "text/plain", b"not found", &[]),
    }
}

fn entry_json(path: &Path, rel: &str) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mtime = meta.modified().ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs()).unwrap_or(0);
    Some(format!("{{\"name\":\"{}\",\"path\":\"{}\",\"dir\":{},\"size\":{},\"mtime\":{},\"ext\":\"{}\"}}",
        json_escape(&name), json_escape(rel), meta.is_dir(),
        if meta.is_dir() { 0 } else { meta.len() }, mtime, json_escape(&ext)))
}

fn list_json(dir: &Path, rel: &str) -> std::io::Result<String> {
    let mut items = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        let child_rel = if rel.is_empty() { name.clone() } else { format!("{}/{}", rel.trim_end_matches('/'), name) };
        if let Some(j) = entry_json(&e.path(), &child_rel) { items.push(j); }
    }
    Ok(format!("{{\"items\":[{}]}}", items.join(",")))
}

fn search(root: &Path, dir: &Path, q: &str, out: &mut Vec<String>, depth: usize) {
    if depth > 12 || out.len() >= 500 { return; }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        if out.len() >= 500 { return; }
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.to_lowercase().contains(q) {
            if let Ok(rel) = p.strip_prefix(root) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if let Some(j) = entry_json(&p, &rel) { out.push(j); }
            }
        }
        if p.is_dir() { search(root, &p, q, out, depth + 1); }
    }
}

/// Parse array JSON string sederhana: ["a","b\\"c"] dengan escape dasar.
pub fn parse_json_string_array(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '"' { continue; }
        let mut cur = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => cur.push('\n'),
                    Some('t') => cur.push('\t'),
                    Some('r') => cur.push('\r'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Ok(n) = u32::from_str_radix(&hex, 16) {
                            if let Some(ch) = char::from_u32(n) { cur.push(ch); }
                        }
                    }
                    Some(other) => cur.push(other),
                    None => break,
                },
                c => cur.push(c),
            }
        }
        out.push(cur);
        if out.len() > 2000 { break; }
    }
    out
}

/// Entri ZIP dari pilihan campuran file+folder: validasi traversal,
/// deduplikasi, dan anak yang sudah tercakup folder induk dilewati.
pub fn selected_zip_entries(root: &Path, rels: &[String]) -> Option<Vec<(PathBuf, String)>> {
    let mut chosen: Vec<String> = Vec::new();
    for rel in rels {
        let rel = rel.replace('\\', "/").trim_matches('/').to_string();
        let resolved = resolve(root, &rel)?;
        if !resolved.exists() { return None; }
        if !chosen.contains(&rel) { chosen.push(rel); }
    }
    // Buang pilihan yang berada di dalam folder pilihan lain.
    let mut top: Vec<String> = Vec::new();
    for rel in &chosen {
        let covered = chosen.iter().any(|other| {
            other != rel && (other.is_empty() || rel.starts_with(&format!("{}/", other)))
                && resolve(root, other).map(|p| p.is_dir()).unwrap_or(false)
        });
        if !covered { top.push(rel.clone()); }
    }
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for rel in &top {
        let resolved = resolve(root, rel)?;
        if resolved.is_dir() {
            let mut inner = Vec::new();
            collect(&resolved, &resolved, &mut inner, 0);
            for (path, inner_rel) in inner {
                let entry = if rel.is_empty() { inner_rel } else { format!("{}/{}", rel, inner_rel) };
                if seen.insert(entry.clone()) { files.push((path, entry)); }
            }
        } else if resolved.is_file() {
            let entry = if rel.is_empty() {
                resolved.file_name()?.to_string_lossy().into_owned()
            } else { rel.clone() };
            if seen.insert(entry.clone()) { files.push((resolved, entry)); }
        }
    }
    Some(files)
}

fn serve_file(stream: &mut TcpStream, file: &Path, range: Option<&str>, download: bool) -> std::io::Result<()> {
    let meta = match std::fs::metadata(file) {
        Ok(m) if m.is_file() => m,
        _ => return respond(stream, 404, "text/plain", b"file not found", &[]),
    };
    let len = meta.len();
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let disp = if download { "attachment" } else { "inline" };
    let (start, end, code) = match range {
        Some(r) => match parse_range(r, len) {
            Some((a, b)) => (a, b, 206),
            None => {
                return respond(stream, 416, "text/plain", b"invalid range",
                    &[("Content-Range", format!("bytes */{}", len))]);
            }
        },
        None => (0, len.saturating_sub(1), 200),
    };
    let count = if len == 0 { 0 } else { end - start + 1 };
    let mut head = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: {}\r\nContent-Disposition: {}; filename=\"{}\"\r\n",
        code, if code == 206 { "Partial Content" } else { "OK" },
        mime_for_file(file, &name), count, conn_header(), disp, name.replace('"', ""));
    if code == 206 {
        head.push_str(&format!("Content-Range: bytes {}-{}/{}\r\n", start, end, len));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    let mut f = std::fs::File::open(file)?;
    use std::io::Seek;
    f.seek(std::io::SeekFrom::Start(start))?;
    let mut remaining = count;
    let mut buf = vec![0u8; 512 * 1024];
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = f.read(&mut buf[..want])?;
        if n == 0 { break; }
        stream.write_all(&buf[..n])?;
        remaining -= n as u64;
    }
    stream.flush()
}

/// ZIP metode store (tanpa kompresi): cepat, streaming satu pass,
/// cocok untuk foto/video yang memang sudah terkompresi.
fn serve_zip(stream: &mut TcpStream, dir: &Path) -> std::io::Result<()> {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "folder".into());
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    collect(dir, dir, &mut files, 0);
    serve_zip_entries(stream, &name, files)
}

fn serve_zip_entries(stream: &mut TcpStream, name: &str, files: Vec<(PathBuf, String)>) -> std::io::Result<()> {
    // ZIP tanpa Content-Length: koneksi harus ditutup di akhir.
    KEEP_ALIVE.with(|k| k.set(false));
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nConnection: close\r\nContent-Disposition: attachment; filename=\"{}.zip\"\r\n\r\n",
        name.replace('"', ""));
    stream.write_all(head.as_bytes())?;
    let mut central: Vec<u8> = Vec::new();
    let mut offset: u64 = 0;
    let mut buf = vec![0u8; 512 * 1024];
    for (path, rel) in &files {
        let name_bytes = rel.as_bytes();
        let local_offset = offset;
        let mut local = Vec::new();
        local.extend_from_slice(&0x04034b50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes()); // version
        local.extend_from_slice(&0x0808u16.to_le_bytes()); // UTF-8 + data descriptor
        local.extend_from_slice(&0u16.to_le_bytes()); // store
        local.extend_from_slice(&0u16.to_le_bytes()); // time
        local.extend_from_slice(&0x21u16.to_le_bytes()); // date 1980-01-01
        local.extend_from_slice(&0u32.to_le_bytes()); // crc (descriptor)
        local.extend_from_slice(&0u32.to_le_bytes()); // compressed
        local.extend_from_slice(&0u32.to_le_bytes()); // uncompressed
        local.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(name_bytes);
        stream.write_all(&local)?;
        offset += local.len() as u64;
        let mut crc = 0u32;
        let mut size: u64 = 0;
        let mut f = std::fs::File::open(path)?;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 { break; }
            crc = crc32_update(crc, &buf[..n]);
            stream.write_all(&buf[..n])?;
            size += n as u64;
        }
        offset += size;
        let mut desc = Vec::new();
        desc.extend_from_slice(&0x08074b50u32.to_le_bytes());
        desc.extend_from_slice(&crc.to_le_bytes());
        desc.extend_from_slice(&(size as u32).to_le_bytes());
        desc.extend_from_slice(&(size as u32).to_le_bytes());
        stream.write_all(&desc)?;
        offset += desc.len() as u64;
        // central directory
        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0808u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(size as u32).to_le_bytes());
        central.extend_from_slice(&(size as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attr
        central.extend_from_slice(&0u32.to_le_bytes()); // external attr
        central.extend_from_slice(&(local_offset as u32).to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let central_offset = offset;
    stream.write_all(&central)?;
    let mut end = Vec::new();
    end.extend_from_slice(&0x06054b50u32.to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    end.extend_from_slice(&(files.len() as u16).to_le_bytes());
    end.extend_from_slice(&(files.len() as u16).to_le_bytes());
    end.extend_from_slice(&(central.len() as u32).to_le_bytes());
    end.extend_from_slice(&(central_offset as u32).to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    stream.write_all(&end)?;
    stream.flush()
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, String)>, depth: usize) {
    if depth > 16 { return; }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() { collect(root, &p, out, depth + 1); }
            else if p.is_file() {
                if let Ok(rel) = p.strip_prefix(root) {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    out.push((p, rel));
                }
            }
        }
    }
}

/// Terima satu file multipart, streaming ke disk (file besar tidak
/// masuk RAM). Nama dibersihkan, tidak menimpa file lama.
fn receive_upload(reader: &mut BufReader<TcpStream>, boundary: &str, total: u64, dir: &Path)
    -> Result<String, String>
{
    let mut remaining = total;
    // Baca header part sampai baris kosong, cari filename.
    let mut filename: Option<String> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 { return Err("connection closed".into()); }
        remaining = remaining.saturating_sub(n as u64);
        if line.trim().is_empty() { break; }
        if let Some(idx) = line.find("filename=\"") {
            let rest = &line[idx + 10..];
            if let Some(end) = rest.find('"') {
                filename = Some(rest[..end].to_string());
            }
        }
        if remaining == 0 { return Err("incomplete upload header".into()); }
    }
    let raw = filename.ok_or("missing file name")?;
    let base = raw.replace('\\', "/").rsplit('/').next().unwrap_or("file").trim().to_string();
    if base.is_empty() || base == "." || base == ".." { return Err("invalid file name".into()); }
    let mut dest = dir.join(&base);
    if dest.exists() {
        let stem = Path::new(&base).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(base.clone());
        let ext = Path::new(&base).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        for i in 1..1000 {
            let cand = dir.join(format!("{} ({}){}", stem, i, ext));
            if !cand.exists() { dest = cand; break; }
        }
    }
    let marker = format!("\r\n--{}", boundary).into_bytes();
    let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    let mut pending: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 128 * 1024];
    let mut found = false;
    while remaining > 0 && !found {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = reader.read(&mut buf[..want]).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        remaining -= n as u64;
        pending.extend_from_slice(&buf[..n]);
        if let Some(pos) = find_subslice(&pending, &marker) {
            out.write_all(&pending[..pos]).map_err(|e| e.to_string())?;
            found = true;
            break;
        }
        // Tulis semua kecuali ekor yang mungkin awal marker.
        let keep = marker.len();
        if pending.len() > keep {
            let cut = pending.len() - keep;
            out.write_all(&pending[..cut]).map_err(|e| e.to_string())?;
            pending.drain(..cut);
        }
    }
    if !found {
        let _ = std::fs::remove_file(&dest);
        return Err("batas upload not found".into());
    }
    out.flush().map_err(|e| e.to_string())?;
    Ok(dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(base))
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() { return None; }
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_parse() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=2000-", 1000), None);
        assert_eq!(parse_range("bytes=0-9999", 1000), Some((0, 999)));
    }

    #[test]
    fn traversal_ditolak() {
        let dir = std::env::temp_dir().join(format!("at-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/a.txt"), b"hi").unwrap();
        assert!(resolve(&dir, "sub/a.txt").is_some());
        assert!(resolve(&dir, "../etc/passwd").is_none());
        assert!(resolve(&dir, "sub/../../etc").is_none());
        assert!(resolve(&dir, "/etc/passwd").is_some()); // diperlakukan relatif ke root
        assert!(resolve(&dir, "").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pilihan_campuran_dedupe() {
        let dir = std::env::temp_dir().join(format!("at-sel-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("foto")).unwrap();
        std::fs::write(dir.join("foto/a.jpg"), b"a").unwrap();
        std::fs::write(dir.join("v.mp4"), b"v").unwrap();
        let rels = parse_json_string_array(r#"["foto","foto/a.jpg","v.mp4","v.mp4"]"#);
        let files = selected_zip_entries(&dir, &rels).unwrap();
        let names: Vec<&str> = files.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(names, vec!["foto/a.jpg", "v.mp4"]);
        assert!(selected_zip_entries(&dir, &["../x".into()]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn login_guard_mengunci_dan_backoff() {
        let mut g = LoginGuard::default();
        let t0 = Instant::now();
        for _ in 0..4 { g.record_failure("1.2.3.4", t0); }
        assert!(g.locked_for("1.2.3.4", t0).is_none(), "4x salah belum kunci");
        g.record_failure("1.2.3.4", t0);
        let sisa = g.locked_for("1.2.3.4", t0).expect("5x salah harus terkunci");
        assert!((29..=31).contains(&sisa), "kunci first ~30 dtk: {}", sisa);
        assert!(g.locked_for("5.6.7.8", t0).is_none(), "IP lain tidak ikut terkunci");
        // sesudah kunci lewat, 5 salah lagi -> kunci berlipat
        let t1 = t0 + Duration::from_secs(31);
        assert!(g.locked_for("1.2.3.4", t1).is_none());
        for _ in 0..5 { g.record_failure("1.2.3.4", t1); }
        let sisa2 = g.locked_for("1.2.3.4", t1).unwrap();
        assert!((59..=61).contains(&sisa2), "kunci kedua ~60 dtk: {}", sisa2);
        g.record_success("1.2.3.4");
        assert!(g.locked_for("1.2.3.4", t1).is_none());
    }

    #[test]
    fn auto_stop_deadline() {
        let t0 = Instant::now();
        assert!(!expired(None, t0));
        assert!(!expired(Some(t0 + Duration::from_secs(900)), t0));
        assert!(expired(Some(t0), t0 + Duration::from_secs(1)));
    }

    #[test]
    fn crc_dikenal() {
        assert_eq!(crc32_update(0, b"123456789"), 0xCBF43926);
    }
}
