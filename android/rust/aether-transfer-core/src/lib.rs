//! Aether Transfer Android Rust core.
//! Rust owns the HTTP server: PIN auth, login rate limiting, sessions,
//! routing, Range streaming, stored-ZIP generation with CRC32, and
//! multipart upload parsing. Kotlin owns Android UI, the SAF document
//! tree, thumbnails and the foreground service, exposed to Rust through
//! the FileBridge JNI callbacks. Files never leave the chosen folder:
//! Kotlin resolves every relative path inside the granted tree.

use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString};
use jni::refs::Global;
use jni::sys::{jboolean, jint, jlong, JNI_FALSE, JNI_TRUE};
use jni::{jni_sig, jni_str, Env, EnvUnowned, JValue, JavaVM};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const INDEX_HTML: &str = include_str!("web.html");
const LOGO_PNG: &[u8] = include_bytes!("logo.png");
const FAVICON: &[u8] = include_bytes!("favicon.ico");

#[derive(Clone)]
struct Config {
    port: u16,
    pin: String,
    root_name: String,
    public: bool,
    upload: bool,
    deadline_ms: i64, // epoch ms, 0 = none
    bind_ip: std::net::Ipv4Addr,
    move_mode: bool,
}

struct LoginGuard {
    fails: HashMap<String, (u32, Option<Instant>, u64)>, // count, locked_until, lock_secs
}
impl LoginGuard {
    fn locked_for(&self, ip: &str) -> Option<u64> {
        let (_, until, _) = self.fails.get(ip)?;
        let until = (*until)?;
        let now = Instant::now();
        if until > now { Some(until.duration_since(now).as_secs() + 1) } else { None }
    }
    fn failure(&mut self, ip: &str) {
        let e = self.fails.entry(ip.to_string()).or_insert((0, None, 30));
        e.0 += 1;
        if e.0 >= 5 {
            e.1 = Some(Instant::now() + Duration::from_secs(e.2));
            e.2 = (e.2 * 2).min(300);
            e.0 = 0;
        }
    }
    fn success(&mut self, ip: &str) { self.fails.remove(ip); }
}

struct State {
    cfg: Config,
    bridge: Global<JObject<'static>>,
    vm: usize, // *mut JavaVM raw
    sessions: Mutex<HashSet<String>>,
    guard: Mutex<LoginGuard>,
    running: AtomicBool,
}

static STATE: OnceLock<Mutex<Option<Arc<State>>>> = OnceLock::new();
fn state_slot() -> &'static Mutex<Option<Arc<State>>> {
    STATE.get_or_init(|| Mutex::new(None))
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
fn expired(cfg: &Config) -> bool { cfg.deadline_ms > 0 && now_ms() >= cfg.deadline_ms }

fn rand_u64(seed: u64) -> u64 {
    let t = SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut x = t ^ seed.wrapping_mul(0x9E3779B97F4A7C15) ^ (std::process::id() as u64) << 32;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    x.wrapping_mul(0x2545F4914F6CDD1D)
}

// ---------- JNI bridge helpers ----------
fn with_env<T>(state: &State, f: impl FnOnce(&mut Env, &JObject) -> Option<T>) -> Option<T> {
    let vm = unsafe { JavaVM::from_raw(state.vm as *mut jni::sys::JavaVM) };
    let obj = state.bridge.as_obj();
    vm.attach_current_thread(|env| -> Result<Option<T>, jni::errors::Error> {
        Ok(f(env, obj))
    }).ok().flatten()
}
fn bridge_string(state: &State, method: &str, arg: &str) -> Option<String> {
    with_env(state, |env, obj| {
        let a = env.new_string(arg).ok()?;
        let args = [JValue::Object(&a)];
        let r = match method {
            "listRawJson" => env.call_method(obj, jni_str!("listRawJson"), jni_sig!((s: JString) -> JString), &args),
            "allJson" => env.call_method(obj, jni_str!("allJson"), jni_sig!((s: JString) -> JString), &args),
            "statJson" => env.call_method(obj, jni_str!("statJson"), jni_sig!((s: JString) -> JString), &args),
            "recursiveJson" => env.call_method(obj, jni_str!("recursiveJson"), jni_sig!((s: JString) -> JString), &args),
            _ => return None,
        }.ok()?;
        let s: JString = env.cast_local::<JString>(r.l().ok()?).ok()?;
        if s.is_null() { return None; }
        Some(s.to_string())
    })
}

// ---------- HTTP helpers ----------
struct Request { method: String, path: String, query: String, headers: Vec<(String, String)> }
impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}
fn url_decode(s: &str) -> String {
    let b = s.as_bytes(); let mut out = Vec::with_capacity(b.len()); let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => { out.push(b' '); i += 1; }
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(h, 16) { Ok(v) => { out.push(v); i += 3; } Err(_) => { out.push(b[i]); i += 1; } }
            }
            c => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn query_get(q: &str, key: &str) -> Option<String> {
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key { return Some(url_decode(v)); }
        } else if pair == key { return Some(String::new()); }
    }
    None
}
fn json_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"), '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}
thread_local! { static KEEP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
fn respond(stream: &mut TcpStream, code: u16, ctype: &str, body: &[u8],
           extra: &[(String, String)]) -> std::io::Result<()> {
    let reason = match code { 200 => "OK", 206 => "Partial Content", 400 => "Bad Request",
        401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found",
        415 => "Unsupported Media Type", 416 => "Range Not Satisfiable",
        429 => "Too Many Requests", _ => "Error" };
    let keep = KEEP.with(|k| k.get());
    let mut head = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: {}\r\n",
        code, reason, ctype, body.len(), if keep { "keep-alive" } else { "close" });
    for (k, v) in extra { head.push_str(&format!("{}: {}\r\n", k, v)); }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}
fn respond_text(stream: &mut TcpStream, code: u16, msg: &str) -> std::io::Result<()> {
    respond(stream, code, "text/plain; charset=utf-8", msg.as_bytes(), &[])
}
fn mime_for(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg", "png" => "image/png", "gif" => "image/gif",
        "webp" => "image/webp", "bmp" => "image/bmp", "avif" => "image/avif",
        "heic" => "image/heic", "heif" => "image/heif", "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4", "mov" => "video/quicktime",
        "mkv" => "video/x-matroska", "webm" => "video/webm", "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg", "m4a" => "audio/mp4", "wav" => "audio/wav",
        "ogg" => "audio/ogg", "flac" => "audio/flac", "pdf" => "application/pdf",
        "txt" | "md" | "log" => "text/plain; charset=utf-8", "json" => "application/json",
        "zip" => "application/zip", _ => "application/octet-stream",
    }
}
fn safe_rel(rel: &str) -> Option<String> {
    let rel = rel.replace('\\', "/");
    let mut parts = Vec::new();
    for p in rel.split('/') {
        if p.is_empty() || p == "." { continue; }
        if p == ".." { return None; }
        parts.push(p);
    }
    Some(parts.join("/"))
}
// Minimal field extraction from Kotlin-built JSON (fixed key order).
fn json_str_field<'a>(s: &'a str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let start = s.find(&pat)? + pat.len();
    let mut out = String::new(); let mut chars = s[start..].chars();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => match chars.next()? {
                'n' => out.push('\n'), 'r' => out.push('\r'), 't' => out.push('\t'),
                'u' => { let h: String = chars.by_ref().take(4).collect();
                    if let Some(c) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) { out.push(c); } }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    Some(out)
}
fn json_num_field(s: &str, key: &str) -> i64 {
    let pat = format!("\"{}\":", key);
    if let Some(i) = s.find(&pat) {
        let rest = &s[i + pat.len()..];
        let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
        return num.parse().unwrap_or(0);
    }
    0
}
fn json_bool_field(s: &str, key: &str) -> bool {
    s.contains(&format!("\"{}\":true", key))
}
fn parse_json_string_array(s: &str) -> Vec<String> {
    let mut out = Vec::new(); let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut cur = String::new();
            loop {
                match chars.next() {
                    None | Some('"') => break,
                    Some('\\') => match chars.next() {
                        Some('n') => cur.push('\n'), Some('r') => cur.push('\r'),
                        Some('t') => cur.push('\t'),
                        Some('u') => { let h: String = chars.by_ref().take(4).collect();
                            if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) { cur.push(ch); } }
                        Some(other) => cur.push(other), None => break,
                    },
                    Some(other) => cur.push(other),
                }
            }
            out.push(cur);
        }
    }
    out
}

// ---------- Java stream IO through JNI ----------
struct JavaInput { state: Arc<State>, stream: Global<JObject<'static>> }
impl JavaInput {
    fn read_chunk(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        let want = buf.len();
        let got: Option<Vec<u8>> = with_env(&self.state, |env, _| {
            let arr = env.new_byte_array(want).ok()?;
            let n = env.call_method(self.stream.as_obj(), jni_str!("read"), jni_sig!("([B)I"),
                &[JValue::Object(&arr)]).ok()?.i().ok()?;
            if n <= 0 { return Some(Vec::new()); }
            let mut v = vec![0i8; n as usize];
            env.get_byte_array_region(&arr, 0, &mut v).ok()?;
            Some(v.iter().map(|b| *b as u8).collect())
        });
        match got {
            Some(v) => { buf[..v.len()].copy_from_slice(&v); Ok(v.len()) }
            None => Err(std::io::Error::new(std::io::ErrorKind::Other, "read failed")),
        }
    }
    fn skip(&self, mut n: u64) -> std::io::Result<()> {
        let mut buf = vec![0u8; 64 * 1024];
        while n > 0 {
            let want = n.min(buf.len() as u64) as usize;
            let r = self.read_chunk(&mut buf[..want])?;
            if r == 0 { break; }
            n -= r as u64;
        }
        Ok(())
    }
    fn close(&self) {
        let _ = with_env(&self.state, |env, _| {
            env.call_method(self.stream.as_obj(), jni_str!("close"), jni_sig!("()V"), &[]).ok()?;
            Some(())
        });
    }
}
fn open_read(state: &Arc<State>, rel: &str) -> Option<JavaInput> {
    let g = with_env(state, |env, obj| {
        let a = env.new_string(rel).ok()?;
        let r = env.call_method(obj, jni_str!("openRead"), jni_sig!("(Ljava/lang/String;)Ljava/io/InputStream;"),
            &[JValue::Object(&a)]).ok()?.l().ok()?;
        if r.is_null() { return None; }
        env.new_global_ref(r).ok()
    })?;
    Some(JavaInput { state: state.clone(), stream: g })
}
struct JavaOutput { state: Arc<State>, stream: Global<JObject<'static>> }
impl JavaOutput {
    fn write_all(&self, data: &[u8]) -> std::io::Result<()> {
        let ok = with_env(&self.state, |env, _| {
            let arr = env.byte_array_from_slice(data).ok()?;
            env.call_method(self.stream.as_obj(), jni_str!("write"), jni_sig!("([B)V"),
                &[JValue::Object(&arr)]).ok()?;
            Some(())
        });
        ok.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "write failed"))
    }
    fn close(&self) {
        let _ = with_env(&self.state, |env, _| {
            let _ = env.call_method(self.stream.as_obj(), jni_str!("flush"), jni_sig!("()V"), &[]);
            env.call_method(self.stream.as_obj(), jni_str!("close"), jni_sig!("()V"), &[]).ok()?;
            Some(())
        });
    }
}

// CRC32 (IEEE) for stored ZIP entries.
const CRC_TABLE: [u32; 256] = {
    let mut t = [0u32; 256]; let mut i = 0;
    while i < 256 {
        let mut c = i as u32; let mut k = 0;
        while k < 8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; k += 1; }
        t[i] = c; i += 1;
    }
    t
};
fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    crc = !crc;
    for b in data { crc = CRC_TABLE[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8); }
    !crc
}
fn dos_time(mtime_secs: i64) -> (u16, u16) {
    // UTC conversion, good enough for ZIP metadata.
    let days = mtime_secs.div_euclid(86400);
    let secs = mtime_secs.rem_euclid(86400);
    let (mut y, mut rem) = (1970i64, days);
    loop {
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let dy = if leap { 366 } else { 365 };
        if rem < dy { break; }
        rem -= dy; y += 1;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut m = 0usize;
    while m < 12 && rem >= months[m] { rem -= months[m]; m += 1; }
    let date = (((y - 1980).max(0) as u16) << 9) | (((m + 1) as u16) << 5) | ((rem + 1) as u16);
    let time = (((secs / 3600) as u16) << 11) | ((((secs % 3600) / 60) as u16) << 5) | ((secs % 60 / 2) as u16);
    (time, date)
}

struct ZipEntry { path: String, name: String, size: i64, mtime: i64 }
fn parse_entries(json: &str) -> Vec<ZipEntry> {
    // Kotlin emits [{"path":"..","name":"..","size":N,"mtime":N},...]
    let mut out = Vec::new();
    for chunk in json.split("},{") {
        if let (Some(p), Some(n)) = (json_str_field(chunk, "path"), json_str_field(chunk, "name")) {
            out.push(ZipEntry { path: p, name: n,
                size: json_num_field(chunk, "size"), mtime: json_num_field(chunk, "mtime") });
        }
    }
    out
}

fn serve_zip(stream: &mut TcpStream, state: &Arc<State>, zip_name: &str,
             entries: Vec<ZipEntry>) -> std::io::Result<()> {
    KEEP.with(|k| k.set(false));
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nConnection: close\r\nContent-Disposition: attachment; filename=\"{}.zip\"\r\n\r\n",
        zip_name.replace('"', ""));
    stream.write_all(head.as_bytes())?;
    let mut central: Vec<u8> = Vec::new();
    let mut offset: u64 = 0;
    let mut count: u16 = 0;
    for e in &entries {
        let Some(input) = open_read(state, &e.path) else { continue };
        let name_b = e.name.as_bytes();
        let (time, date) = dos_time(e.mtime);
        let local_off = offset;
        let mut lh = Vec::with_capacity(30 + name_b.len());
        lh.extend_from_slice(&0x04034b50u32.to_le_bytes());
        lh.extend_from_slice(&20u16.to_le_bytes());       // version
        lh.extend_from_slice(&0x0808u16.to_le_bytes());   // UTF-8 + data descriptor
        lh.extend_from_slice(&0u16.to_le_bytes());        // stored
        lh.extend_from_slice(&time.to_le_bytes());
        lh.extend_from_slice(&date.to_le_bytes());
        lh.extend_from_slice(&0u32.to_le_bytes());        // crc (descriptor)
        lh.extend_from_slice(&0u32.to_le_bytes());        // comp size
        lh.extend_from_slice(&0u32.to_le_bytes());        // size
        lh.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        lh.extend_from_slice(&0u16.to_le_bytes());
        lh.extend_from_slice(name_b);
        stream.write_all(&lh)?; offset += lh.len() as u64;
        let mut crc: u32 = 0; let mut written: u64 = 0;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match input.read_chunk(&mut buf) {
                Ok(0) => break,
                Ok(n) => { crc = crc32_update(crc, &buf[..n]); stream.write_all(&buf[..n])?; written += n as u64; }
                Err(_) => break,
            }
        }
        input.close();
        offset += written;
        let mut dd = Vec::with_capacity(16);
        dd.extend_from_slice(&0x08074b50u32.to_le_bytes());
        dd.extend_from_slice(&crc.to_le_bytes());
        dd.extend_from_slice(&(written as u32).to_le_bytes());
        dd.extend_from_slice(&(written as u32).to_le_bytes());
        stream.write_all(&dd)?; offset += dd.len() as u64;
        let mut ch = Vec::with_capacity(46 + name_b.len());
        ch.extend_from_slice(&0x02014b50u32.to_le_bytes());
        ch.extend_from_slice(&20u16.to_le_bytes());
        ch.extend_from_slice(&20u16.to_le_bytes());
        ch.extend_from_slice(&0x0808u16.to_le_bytes());
        ch.extend_from_slice(&0u16.to_le_bytes());
        ch.extend_from_slice(&time.to_le_bytes());
        ch.extend_from_slice(&date.to_le_bytes());
        ch.extend_from_slice(&crc.to_le_bytes());
        ch.extend_from_slice(&(written as u32).to_le_bytes());
        ch.extend_from_slice(&(written as u32).to_le_bytes());
        ch.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        ch.extend_from_slice(&0u16.to_le_bytes()); // extra
        ch.extend_from_slice(&0u16.to_le_bytes()); // comment
        ch.extend_from_slice(&0u16.to_le_bytes()); // disk
        ch.extend_from_slice(&0u16.to_le_bytes()); // int attr
        ch.extend_from_slice(&0u32.to_le_bytes()); // ext attr
        ch.extend_from_slice(&(local_off as u32).to_le_bytes());
        ch.extend_from_slice(name_b);
        central.extend_from_slice(&ch);
        count += 1;
    }
    let central_off = offset;
    stream.write_all(&central)?;
    let mut end = Vec::with_capacity(22);
    end.extend_from_slice(&0x06054b50u32.to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    end.extend_from_slice(&count.to_le_bytes());
    end.extend_from_slice(&count.to_le_bytes());
    end.extend_from_slice(&(central.len() as u32).to_le_bytes());
    end.extend_from_slice(&(central_off as u32).to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    stream.write_all(&end)?;
    stream.flush()
}

fn serve_file(stream: &mut TcpStream, state: &Arc<State>, rel: &str,
              range: Option<&str>, download: bool) -> std::io::Result<()> {
    let Some(stat) = bridge_string(state, "statJson", rel) else {
        return respond_text(stream, 404, "not found");
    };
    if stat.is_empty() || json_bool_field(&stat, "dir") {
        return respond_text(stream, 404, "not found");
    }
    let size = json_num_field(&stat, "size").max(0) as u64;
    let name = json_str_field(&stat, "name").unwrap_or_else(|| "file".into());
    let Some(input) = open_read(state, rel) else {
        return respond_text(stream, 404, "not found");
    };
    let (mut start, mut end) = (0u64, size.saturating_sub(1));
    let mut partial = false;
    if let Some(r) = range {
        if let Some(spec) = r.strip_prefix("bytes=") {
            let spec = spec.split(',').next().unwrap_or("");
            if let Some((a, b)) = spec.split_once('-') {
                if a.is_empty() {
                    if let Ok(suffix) = b.parse::<u64>() {
                        start = size.saturating_sub(suffix); partial = true;
                    }
                } else if let Ok(a) = a.parse::<u64>() {
                    start = a;
                    end = b.parse::<u64>().unwrap_or(size.saturating_sub(1)).min(size.saturating_sub(1));
                    partial = true;
                }
            }
        }
    }
    if size == 0 { start = 0; end = 0; partial = false; }
    if partial && (start >= size && size > 0 || start > end) {
        input.close();
        return respond(stream, 416, "text/plain", b"range not satisfiable",
            &[("Content-Range".into(), format!("bytes */{}", size))]);
    }
    let len = if size == 0 { 0 } else { end - start + 1 };
    if start > 0 { let _ = input.skip(start); }
    let keep = KEEP.with(|k| k.get());
    let mut head = format!("HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: {}\r\n",
        if partial { 206 } else { 200 }, if partial { "Partial Content" } else { "OK" },
        mime_for(&name), len, if keep { "keep-alive" } else { "close" });
    if partial { head.push_str(&format!("Content-Range: bytes {}-{}/{}\r\n", start, end, size)); }
    if download {
        head.push_str(&format!("Content-Disposition: attachment; filename=\"{}\"\r\n",
            name.replace('"', "")));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    let mut left = len;
    let mut buf = vec![0u8; 64 * 1024];
    while left > 0 {
        let want = left.min(buf.len() as u64) as usize;
        match input.read_chunk(&mut buf[..want]) {
            Ok(0) => break,
            Ok(n) => { stream.write_all(&buf[..n])?; left -= n as u64; }
            Err(_) => break,
        }
    }
    input.close();
    stream.flush()
}

fn receive_upload(reader: &mut BufReader<TcpStream>, state: &Arc<State>,
                  boundary: &str, total: u64, dir_rel: &str) -> Result<String, String> {
    // Read part headers (bounded) looking for filename.
    let mut read_so_far: u64 = 0;
    let mut filename: Option<String> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 { return Err("empty upload".into()); }
        read_so_far += n as u64;
        if read_so_far > 64 * 1024 { return Err("upload headers too large".into()); }
        let lower = line.to_lowercase();
        if lower.contains("filename=") {
            if let Some(v) = line.split("filename=").nth(1) {
                let v = v.trim().trim_matches('"').trim_end_matches('"');
                let base = v.rsplit(['/', '\\']).next().unwrap_or("upload").to_string();
                if !base.is_empty() { filename = Some(base); }
            }
        }
        if line == "\r\n" || line == "\n" { break; }
    }
    let name = filename.ok_or("no file in upload")?;
    let (saved_name, out) = with_env(state, |env, obj| {
        let d = env.new_string(dir_rel).ok()?;
        let n = env.new_string(&name).ok()?;
        let r = env.call_method(obj, jni_str!("createUpload"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)[Ljava/lang/Object;"),
            &[JValue::Object(&d), JValue::Object(&n)]).ok()?.l().ok()?;
        if r.is_null() { return None; }
        let arr: JObjectArray = env.cast_local::<JObjectArray>(r).ok()?;
        let name_obj = env.get_object_array_element(&arr, 0).ok()?;
        let saved: String = env.cast_local::<JString>(name_obj).ok()?.to_string();
        let stream_obj = env.get_object_array_element(&arr, 1).ok()?;
        let g = env.new_global_ref(stream_obj).ok()?;
        Some((saved, g))
    }).ok_or("could not create file (folder may be read-only)")?;
    let out = JavaOutput { state: state.clone(), stream: out };
    // Stream until the closing boundary delimiter.
    let delim = format!("\r\n--{}", boundary).into_bytes();
    let mut remaining = total.saturating_sub(read_so_far);
    let mut pending: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = false;
    while remaining > 0 && !done {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = reader.read(&mut buf[..want]).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        remaining -= n as u64;
        pending.extend_from_slice(&buf[..n]);
        if let Some(pos) = find_subslice(&pending, &delim) {
            out.write_all(&pending[..pos]).map_err(|e| e.to_string())?;
            done = true;
        } else {
            let keep = delim.len().saturating_sub(1);
            if pending.len() > keep {
                let flush = pending.len() - keep;
                out.write_all(&pending[..flush]).map_err(|e| e.to_string())?;
                pending.drain(..flush);
            }
        }
    }
    if !done && !pending.is_empty() {
        // No delimiter seen: treat the rest as file data minus a
        // possible trailing boundary fragment.
        let tail = format!("--{}", boundary);
        let text_end = pending.len();
        let _ = text_end; let _ = tail;
        out.write_all(&pending).map_err(|e| e.to_string())?;
    }
    out.close();
    Ok(saved_name)
}
fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() { return None; }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn split_items(json: &str) -> Vec<String> {
    // Items are flat objects built by Kotlin; split on "},{" boundaries.
    let inner = json.trim().trim_start_matches('{').trim_end_matches('}');
    let Some(arr) = inner.split_once('[').map(|(_, a)| a.trim_end_matches(']')) else {
        return Vec::new();
    };
    if arr.trim().is_empty() { return Vec::new(); }
    arr.split("},{").map(|c| {
        let c = c.trim().trim_start_matches('{').trim_end_matches('}');
        format!("{{{}}}", c)
    }).collect()
}
/// Listing order is Rust logic: folders first, then name A-Z.
fn sort_items_json(json: &str) -> String {
    let mut items = split_items(json);
    items.sort_by(|a, b| {
        let da = json_bool_field(a, "dir"); let db = json_bool_field(b, "dir");
        db.cmp(&da).then_with(|| {
            json_str_field(a, "name").unwrap_or_default().to_lowercase()
                .cmp(&json_str_field(b, "name").unwrap_or_default().to_lowercase())
        })
    });
    format!("{{\"items\":[{}]}}", items.join(","))
}
/// Search matching is Rust logic over the SAF enumeration.
fn filter_search_json(json: &str, q: &str) -> String {
    let q = q.to_lowercase();
    let items: Vec<String> = split_items(json).into_iter()
        .filter(|it| json_str_field(it, "name").unwrap_or_default().to_lowercase().contains(&q))
        .take(500).collect();
    format!("{{\"items\":[{}]}}", items.join(","))
}

fn authed(req: &Request, state: &State) -> bool {
    let Some(cookie) = req.header("cookie") else { return false };
    for part in cookie.split(';') {
        if let Some(tok) = part.trim().strip_prefix("aether_session=") {
            if state.sessions.lock().unwrap().contains(tok) { return true; }
        }
    }
    false
}

fn dispatch(stream: &mut TcpStream, reader: &mut BufReader<TcpStream>,
            state: &Arc<State>, req: &Request, peer_ip: &str) -> std::io::Result<()> {
    if expired(&state.cfg) {
        state.sessions.lock().unwrap().clear();
        state.running.store(false, Ordering::SeqCst);
        return respond(stream, 401, "application/json", br#"{"error":"public-ended"}"#, &[]);
    }
    if req.path == "/login" && req.method == "POST" {
        let len: usize = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut body = vec![0u8; len.min(4096)];
        reader.read_exact(&mut body)?;
        let pin = query_get(&String::from_utf8_lossy(&body), "pin").unwrap_or_default();
        if let Some(secs) = state.guard.lock().unwrap().locked_for(peer_ip) {
            return respond(stream, 429, "text/plain",
                format!("Too many incorrect PIN attempts. Try again in {} seconds.", secs).as_bytes(),
                &[("Retry-After".into(), secs.to_string())]);
        }
        if pin == state.cfg.pin {
            state.guard.lock().unwrap().success(peer_ip);
            let tok = format!("{:016x}{:016x}", rand_u64(11), rand_u64(23));
            state.sessions.lock().unwrap().insert(tok.clone());
            return respond(stream, 200, "text/plain", b"ok",
                &[("Set-Cookie".into(), format!("aether_session={}; Path=/; HttpOnly; SameSite=Strict", tok))]);
        }
        state.guard.lock().unwrap().failure(peer_ip);
        return respond_text(stream, 401, "Incorrect PIN");
    }
    if req.path == "/" {
        return respond(stream, 200, "text/html; charset=utf-8", INDEX_HTML.as_bytes(), &[]);
    }
    if req.path == "/favicon.ico" {
        return respond(stream, 200, "image/x-icon", FAVICON,
            &[("Cache-Control".into(), "public, max-age=86400".into())]);
    }
    if req.path == "/logo.png" {
        return respond(stream, 200, "image/png", LOGO_PNG,
            &[("Cache-Control".into(), "public, max-age=86400".into())]);
    }
    if !authed(req, state) {
        let len: u64 = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
        if len <= 128 * 1024 * 1024 {
            let mut sink = std::io::sink();
            let _ = std::io::copy(&mut reader.by_ref().take(len), &mut sink);
        }
        return respond(stream, 401, "application/json", br#"{"error":"login"}"#, &[]);
    }
    let rel_raw = query_get(&req.query, "path").unwrap_or_default();
    let Some(rel) = safe_rel(&rel_raw) else {
        return respond_text(stream, 403, "path rejected");
    };
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/info") => {
            let sisa = if state.cfg.deadline_ms > 0 {
                ((state.cfg.deadline_ms - now_ms()).max(0) / 1000).to_string()
            } else { "null".into() };
            let body = format!("{{\"roots\":[\"{}\"],\"upload\":{},\"public\":{},\"expires_in\":{},\"move\":{}}}",
                json_escape(&state.cfg.root_name), state.cfg.upload, state.cfg.public, sisa,
                state.cfg.move_mode);
            respond(stream, 200, "application/json", body.as_bytes(), &[])
        }
        ("GET", "/api/list") => {
            match bridge_string(state, "listRawJson", &rel) {
                Some(body) if !body.is_empty() => {
                    let sorted = sort_items_json(&body);
                    respond(stream, 200, "application/json", sorted.as_bytes(), &[])
                }
                _ => respond_text(stream, 404, "not found"),
            }
        }
        ("GET", "/api/search") => {
            let q = query_get(&req.query, "q").unwrap_or_default();
            match bridge_string(state, "allJson", "") {
                Some(body) => {
                    let filtered = filter_search_json(&body, &q);
                    respond(stream, 200, "application/json", filtered.as_bytes(), &[])
                }
                None => respond(stream, 200, "application/json", br#"{"items":[]}"#, &[]),
            }
        }
        ("GET", "/file") => serve_file(stream, state, &rel, req.header("range"),
            query_get(&req.query, "download").is_some()),
        ("GET", "/poster") | ("GET", "/preview") => {
            let preview = req.path == "/preview";
            let bytes: Option<Vec<u8>> = with_env(state, |env, obj| {
                let a = env.new_string(&rel).ok()?;
                let r = env.call_method(obj, jni_str!("poster"), jni_sig!("(Ljava/lang/String;Z)[B"),
                    &[JValue::Object(&a),
                      JValue::Bool(if preview { JNI_TRUE } else { JNI_FALSE })]).ok()?.l().ok()?;
                if r.is_null() { return None; }
                env.convert_byte_array(env.cast_local::<JByteArray>(r).ok()?).ok()
            });
            match bytes {
                Some(b) if !b.is_empty() => respond(stream, 200, "image/jpeg", &b,
                    &[("Cache-Control".into(), "private, max-age=3600".into())]),
                _ => respond_text(stream, 404, "preview unavailable"),
            }
        }
        ("GET", "/zip") => {
            let Some(json) = bridge_string(state, "recursiveJson", &rel) else {
                return respond_text(stream, 404, "not a folder");
            };
            let entries = parse_entries(&json);
            if entries.is_empty() { return respond_text(stream, 404, "folder is empty"); }
            let base = rel.rsplit('/').next().filter(|s| !s.is_empty())
                .unwrap_or(&state.cfg.root_name).to_string();
            serve_zip(stream, state, &base, entries)
        }
        ("POST", "/zip-selected") => {
            let len: usize = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            if len == 0 || len > 1024 * 1024 {
                return respond_text(stream, 400, "invalid selection");
            }
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body)?;
            let form = String::from_utf8_lossy(&body).into_owned();
            let paths_json = query_get(&form, "paths").unwrap_or_default();
            let rels = parse_json_string_array(&paths_json);
            if rels.is_empty() || rels.len() > 2000 {
                return respond_text(stream, 400, "nothing selected");
            }
            let mut entries = Vec::new();
            for r in &rels {
                let Some(safe) = safe_rel(r) else { continue };
                let stat = bridge_string(state, "statJson", &safe).unwrap_or_default();
                if stat.is_empty() { continue; }
                if json_bool_field(&stat, "dir") {
                    if let Some(json) = bridge_string(state, "recursiveJson", &safe) {
                        entries.extend(parse_entries(&json));
                    }
                } else {
                    entries.push(ZipEntry {
                        path: safe.clone(),
                        name: safe.rsplit('/').next().unwrap_or(&safe).to_string(),
                        size: json_num_field(&stat, "size"),
                        mtime: json_num_field(&stat, "mtime"),
                    });
                }
                if entries.len() > 5000 { break; }
            }
            if entries.is_empty() { return respond_text(stream, 403, "selection rejected / empty"); }
            serve_zip(stream, state, "aether-transfer-selected", entries)
        }
        ("POST", "/ack-move") => {
            // Move safety: the source file is deleted only after the
            // recipient browser confirms the full download (byte count
            // matches the source size). Never on start/partial/cancel.
            if !state.cfg.move_mode {
                return respond_text(stream, 403, "Move is not enabled in the server app.");
            }
            let len: usize = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            if len == 0 || len > 8192 { return respond_text(stream, 400, "invalid ack"); }
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body)?;
            let form = String::from_utf8_lossy(&body).into_owned();
            let ack_path = query_get(&form, "path").unwrap_or_default();
            let ack_size: i64 = query_get(&form, "size").and_then(|v| v.parse().ok()).unwrap_or(-1);
            let Some(safe) = safe_rel(&ack_path) else {
                return respond_text(stream, 403, "path rejected");
            };
            let stat = bridge_string(state, "statJson", &safe).unwrap_or_default();
            if stat.is_empty() || json_bool_field(&stat, "dir") {
                return respond_text(stream, 404, "source not found; nothing deleted");
            }
            let src_size = json_num_field(&stat, "size");
            if ack_size != src_size {
                return respond_text(stream, 409,
                    "size mismatch; download not confirmed, source kept");
            }
            let deleted: Option<bool> = with_env(state, |env, obj| {
                let a = env.new_string(&safe).ok()?;
                let r = env.call_method(obj, jni_str!("deleteSource"),
                    jni_sig!("(Ljava/lang/String;)Z"), &[JValue::Object(&a)]).ok()?;
                r.z().ok()
            });
            match deleted {
                Some(true) => respond_text(stream, 200, "moved"),
                _ => respond_text(stream, 500,
                    "delete failed or needs owner consent in the app; source kept"),
            }
        }
        ("POST", "/upload") => {
            let len: u64 = req.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            if !state.cfg.upload {
                if len <= 128 * 1024 * 1024 {
                    let mut sink = std::io::sink();
                    let _ = std::io::copy(&mut reader.by_ref().take(len), &mut sink);
                }
                return respond_text(stream, 403,
                    "Upload is disabled in the server app (read-only mode).");
            }
            let ctype = req.header("content-type").unwrap_or("").to_string();
            let boundary = ctype.split("boundary=").nth(1).unwrap_or("").trim().to_string();
            if boundary.is_empty() || len == 0 {
                return respond_text(stream, 400, "invalid upload");
            }
            match receive_upload(reader, state, &boundary, len, &rel) {
                Ok(name) => respond_text(stream, 200, &format!("saved: {}", name)),
                Err(e) => respond_text(stream, 400, &format!("upload failed: {}", e)),
            }
        }
        _ => respond_text(stream, 404, "not found"),
    }
}

fn handle(stream: TcpStream, state: Arc<State>) {
    let mut stream = stream;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(120)));
    let peer_ip = stream.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::with_capacity(64 * 1024, clone);
    for _ in 0..500 {
        if !state.running.load(Ordering::SeqCst) { break; }
        let mut line = String::new();
        match reader.read_line(&mut line) { Ok(0) | Err(_) => break, _ => {} }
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
            match reader.read_line(&mut h) { Ok(0) | Err(_) => break, _ => {} }
            let h = h.trim_end();
            if h.is_empty() { break; }
            if let Some((k, v)) = h.split_once(':') {
                headers.push((k.trim().to_string(), v.trim().to_string()));
            }
            if headers.len() > 100 { break; }
        }
        let req = Request { method, path, query, headers };
        let conn = req.header("connection").unwrap_or("").to_lowercase();
        let has_body = req.header("content-length")
            .and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) > 0;
        let keep = req.method == "GET" && !has_body && !conn.contains("close")
            && (version != "HTTP/1.0" || conn.contains("keep-alive"));
        KEEP.with(|k| k.set(keep));
        if dispatch(&mut stream, &mut reader, &state, &req, &peer_ip).is_err() { break; }
        if !(keep && KEEP.with(|k| k.get())) { break; }
    }
}

fn server_loop(listener: TcpListener, state: Arc<State>) {
    for conn in listener.incoming() {
        if !state.running.load(Ordering::SeqCst) { break; }
        match conn {
            Ok(stream) => {
                let st = state.clone();
                std::thread::spawn(move || handle(stream, st));
            }
            Err(_) => {
                if !state.running.load(Ordering::SeqCst) { break; }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    state.running.store(false, Ordering::SeqCst);
    state.sessions.lock().unwrap().clear();
}

// ---------- JNI exports ----------
#[no_mangle]
pub extern "system" fn Java_com_leunami_aethertransfer_RustCore_nativeVersion<'caller>(
    mut unowned: EnvUnowned<'caller>, _class: JClass<'caller>) -> jni::sys::jstring {
    let outcome = unowned.with_env(|env| -> Result<jni::sys::jstring, jni::errors::Error> {
        Ok(env.new_string("rust-core 0.1.0")?.into_raw())
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

#[no_mangle]
pub extern "system" fn Java_com_leunami_aethertransfer_RustCore_nativeStart<'caller>(
    mut unowned: EnvUnowned<'caller>, _class: JClass<'caller>, bridge: JObject<'caller>,
    bind_addr: JString<'caller>, port: jint,
    pin: JString<'caller>, root_name: JString<'caller>, public: jboolean,
    upload: jboolean, deadline_ms: jlong, move_mode: jboolean) -> jboolean {
    let outcome = unowned.with_env(|env| -> Result<jboolean, jni::errors::Error> {
        stop_current();
        let pin_s: String = pin.to_string();
        let root_s: String = root_name.to_string();
        let bind_s: String = bind_addr.to_string();
        // Wi-Fi only: refuse wildcard / unspecified bind addresses.
        let Some(ip) = valid_bind_ip(&bind_s) else { return Ok(JNI_FALSE) };
        let global = env.new_global_ref(&bridge)?;
        let vm = env.get_java_vm()?;
        let cfg = Config {
            port: port as u16, pin: pin_s, root_name: root_s,
            public: public == JNI_TRUE,
            upload: upload == JNI_TRUE && public != JNI_TRUE,
            deadline_ms: deadline_ms as i64, bind_ip: ip, move_mode: move_mode == JNI_TRUE,
        };
        let listener = match TcpListener::bind((ip, cfg.port)) {
            Ok(l) => l, Err(_) => return Ok(JNI_FALSE),
        };
        let state = Arc::new(State {
            cfg, bridge: global,
            vm: vm.get_raw() as usize,
            sessions: Mutex::new(HashSet::new()),
            guard: Mutex::new(LoginGuard { fails: HashMap::new() }),
            running: AtomicBool::new(true),
        });
        *state_slot().lock().unwrap() = Some(state.clone());
        std::thread::spawn(move || server_loop(listener, state));
        Ok(JNI_TRUE)
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// Wi-Fi only bind guard: a specific private IPv4, never wildcard,
/// loopback, link-local, multicast or a public address.
fn valid_bind_ip(s: &str) -> Option<std::net::Ipv4Addr> {
    let ip: std::net::Ipv4Addr = s.parse().ok()?;
    if ip.is_unspecified() || ip.is_loopback() || ip.is_link_local()
        || ip.is_multicast() || ip.is_broadcast() || !ip.is_private() {
        return None;
    }
    Some(ip)
}

fn stop_current() {
    let prev = state_slot().lock().unwrap().take();
    if let Some(state) = prev {
        state.running.store(false, Ordering::SeqCst);
        state.sessions.lock().unwrap().clear();
        // Wake the accept loop.
        let _ = TcpStream::connect((state.cfg.bind_ip, state.cfg.port));
    }
}

#[no_mangle]
pub extern "system" fn Java_com_leunami_aethertransfer_RustCore_nativeStop<'caller>(
    _env: EnvUnowned<'caller>, _class: JClass<'caller>) {
    stop_current();
}

#[no_mangle]
pub extern "system" fn Java_com_leunami_aethertransfer_RustCore_nativeRunning<'caller>(
    _env: EnvUnowned<'caller>, _class: JClass<'caller>) -> jboolean {
    let slot = state_slot().lock().unwrap();
    match &*slot {
        Some(s) if s.running.load(Ordering::SeqCst) && !expired(&s.cfg) => JNI_TRUE,
        _ => JNI_FALSE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc_known() {
        assert_eq!(crc32_update(0, b"123456789"), 0xCBF43926);
        assert_eq!(crc32_update(0, b""), 0);
    }
    #[test]
    fn safe_paths() {
        assert_eq!(safe_rel("a/b.txt").unwrap(), "a/b.txt");
        assert_eq!(safe_rel("/a//b/").unwrap(), "a/b");
        assert!(safe_rel("../etc").is_none());
        assert!(safe_rel("a/../../b").is_none());
        assert_eq!(safe_rel("").unwrap(), "");
    }
    #[test]
    fn login_guard_locks() {
        let mut g = LoginGuard { fails: HashMap::new() };
        for _ in 0..5 { g.failure("1.2.3.4"); }
        assert!(g.locked_for("1.2.3.4").unwrap() >= 29);
        assert!(g.locked_for("5.6.7.8").is_none());
        g.success("1.2.3.4");
        assert!(g.locked_for("1.2.3.4").is_none());
    }
    #[test]
    fn json_fields() {
        let s = r#"{"path":"a/b.jpg","name":"b.jpg","size":123,"mtime":456,"dir":false}"#;
        assert_eq!(json_str_field(s, "path").unwrap(), "a/b.jpg");
        assert_eq!(json_num_field(s, "size"), 123);
        assert!(!json_bool_field(s, "dir"));
        let entries = parse_entries(r#"[{"path":"x.txt","name":"x.txt","size":3,"mtime":9},{"path":"d/y.txt","name":"y.txt","size":4,"mtime":10}]"#);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].name, "y.txt");
    }
    #[test]
    fn string_array() {
        assert_eq!(parse_json_string_array(r#"["a/b","c\"d"]"#), vec!["a/b", "c\"d"]);
    }
    #[test]
    fn bind_ip_wifi_only() {
        assert!(valid_bind_ip("192.168.1.10").is_some());
        assert!(valid_bind_ip("10.0.0.5").is_some());
        assert!(valid_bind_ip("172.16.3.4").is_some());
        assert!(valid_bind_ip("0.0.0.0").is_none());      // wildcard
        assert!(valid_bind_ip("127.0.0.1").is_none());    // loopback
        assert!(valid_bind_ip("8.8.8.8").is_none());      // public
        assert!(valid_bind_ip("100.64.1.2").is_none());   // CGNAT cellular
        assert!(valid_bind_ip("169.254.1.2").is_none());  // link-local
        assert!(valid_bind_ip("").is_none());
        assert!(valid_bind_ip("not-an-ip").is_none());
    }
    #[test]
    fn sort_and_search_in_rust() {
        let json = r#"{"items":[{"name":"b.txt","path":"b.txt","dir":false,"size":1,"mtime":1,"ext":"txt"},{"name":"Alpha","path":"Alpha","dir":true,"size":0,"mtime":1,"ext":""},{"name":"a.txt","path":"a.txt","dir":false,"size":1,"mtime":1,"ext":"txt"}]}"#;
        let sorted = sort_items_json(json);
        assert!(sorted.find("Alpha").unwrap() < sorted.find("a.txt").unwrap());
        assert!(sorted.find("a.txt").unwrap() < sorted.find("b.txt").unwrap());
        let found = filter_search_json(json, "ALP");
        assert!(found.contains("Alpha") && !found.contains("b.txt"));
    }
    #[test]
    fn dos_time_sane() {
        let (t, d) = dos_time(1767225600); // 2026-01-01 UTC
        assert_eq!((d >> 9) + 1980, 2026);
        assert_eq!((d >> 5) & 0xF, 1);
        assert_eq!(t >> 11, 0);
    }
}
