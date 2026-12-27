//! Cover video dan preview HEIC/HEIF.
//!
//! HEIC/HEIF: jalur utama Windows Imaging Component (WIC) memakai
//! ekstensi HEIF/HEVC Windows yang terpasang di server, di-scale ke
//! ukuran thumbnail/preview, dikonversi ke 32bppBGRA, orientasi EXIF
//! diterapkan, lalu di-encode JPEG untuk browser. Fallback: thumbnail
//! shell Windows (IShellItemImageFactory) dengan beberapa kombinasi
//! flag. Cover video: thumbnail shell saja (cover tertanam/frame
//! first). Tanpa FFmpeg/codec besar, file asli tidak diubah.
//!
//! Ekstraksi dibatasi 2 bersamaan lewat antrean (bukan ditolak):
//! thumbnail grid menunggu giliran, preview klik diprioritaskan.
//! Kegagalan dicatat ke %APPDATA%\AetherTransfer\aether-transfer.log
//! (tahap + HRESULT + ekstensi saja, tanpa nama file/PIN/isi).

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;
const MAX_CACHE_ENTRIES: usize = 64;
const MAX_CONCURRENT: usize = 2;
const FAIL_CACHE_SECS: u64 = 30;

// ---------- diagnostik ----------

fn log_path() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return std::path::PathBuf::from(appdata).join("AetherTransfer").join("aether-transfer.log");
    }
    crate::config::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".aether-transfer").join("aether-transfer.log")
}

/// Catat satu baris diagnostik poster/preview. Hanya tahap, ekstensi,
/// dan HRESULT yang dicatat; nama file dan isi tidak pernah ditulis.
pub fn diag(stage: &str, ext: &str, hr: Option<i32>) {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let _guard = LOCK.get_or_init(|| Mutex::new(())).lock().unwrap();
    let path = log_path();
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    // Putar log sederhana supaya tidak tumbuh tanpa batas di C: yang sempit.
    if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 512 * 1024 {
        let _ = std::fs::write(&path, b"");
    }
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let hr_text = hr.map(|h| format!(" hr=0x{:08X}", h as u32)).unwrap_or_default();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} poster stage={} ext={}{}", secs, stage, ext, hr_text);
    }
}

// ---------- cache + antrean ekstraksi ----------

struct Cache {
    map: HashMap<String, Arc<Vec<u8>>>,
    order: VecDeque<String>,
    bytes: usize,
    failed: HashMap<String, Instant>,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Cache {
        map: HashMap::new(), order: VecDeque::new(), bytes: 0, failed: HashMap::new(),
    }))
}

struct GateState { active: usize, waiting_preview: usize }
struct Gate { state: Mutex<GateState>, cv: Condvar }

fn gate() -> &'static Gate {
    static GATE: OnceLock<Gate> = OnceLock::new();
    GATE.get_or_init(|| Gate {
        state: Mutex::new(GateState { active: 0, waiting_preview: 0 }),
        cv: Condvar::new(),
    })
}

struct Permit;
impl Drop for Permit {
    fn drop(&mut self) {
        let g = gate();
        g.state.lock().unwrap().active -= 1;
        g.cv.notify_all();
    }
}

/// Ambil izin ekstraksi; menunggu dalam antrean sampai ada slot.
/// Preview (klik pengguna) melompati thumbnail grid yang menunggu.
/// None hanya bila menunggu melewati batas waktu antrean.
fn acquire(priority: bool, wait: Duration) -> Option<Permit> {
    let g = gate();
    let deadline = Instant::now() + wait;
    let mut st = g.state.lock().unwrap();
    if priority { st.waiting_preview += 1; }
    loop {
        if st.active < MAX_CONCURRENT && (priority || st.waiting_preview == 0) {
            if priority { st.waiting_preview -= 1; }
            st.active += 1;
            return Some(Permit);
        }
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            if priority { st.waiting_preview -= 1; }
            return None;
        };
        let (next, _) = g.cv.wait_timeout(st, left).unwrap();
        st = next;
    }
}

fn ext_of(name: &str) -> String {
    name.rsplit('.').next().unwrap_or("").to_lowercase()
}

pub fn is_video(name: &str) -> bool {
    matches!(ext_of(name).as_str(), "mp4" | "m4v" | "mov" | "mkv" | "webm" | "avi" | "wmv" | "mpg" | "mpeg" | "3gp" | "ts" | "m2ts")
}

pub fn is_heif(name: &str) -> bool {
    matches!(ext_of(name).as_str(), "heic" | "heif" | "heics" | "heifs")
}

/// Foto biasa yang thumbnail grid-nya juga dibuat server (JPEG kecil),
/// supaya grid folder besar tidak menarik file asli multi-MB.
pub fn is_thumb_image(name: &str) -> bool {
    matches!(ext_of(name).as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif" | "avif")
}

#[derive(Clone, Copy, PartialEq)]
enum Format { Bmp, Jpeg(u8) }

#[derive(Clone, Copy, PartialEq)]
enum Kind { Video, HeifThumb, HeifPreview, ImageThumb }

/// BMP cover video 360x270 dari shell Windows, atau None bila gagal.
pub fn video_poster_bmp(file: &Path, cache_key: &str, force: bool) -> Option<Arc<Vec<u8>>> {
    cached_image(file, cache_key, Kind::Video, 360, 270, Format::Bmp, force)
}

/// Thumbnail grid HEIC/HEIF sebagai JPEG kecil (WIC utama).
pub fn heif_thumbnail_jpeg(file: &Path, cache_key: &str, force: bool) -> Option<Arc<Vec<u8>>> {
    cached_image(file, cache_key, Kind::HeifThumb, 480, 360, Format::Jpeg(82), force)
}

/// Preview HEIC/HEIF sebagai JPEG maks 2048x2048 (WIC utama),
/// diprioritaskan di antrean ekstraksi.
pub fn heif_preview_jpeg(file: &Path, cache_key: &str) -> Option<Arc<Vec<u8>>> {
    cached_image(file, cache_key, Kind::HeifPreview, 2048, 2048, Format::Jpeg(88), true)
}

/// Thumbnail grid foto biasa (JPG/PNG/WebP/dll) sebagai JPEG kecil
/// lewat WIC/shell, antrean dan cache yang sama dengan HEIC.
pub fn image_thumbnail_jpeg(file: &Path, cache_key: &str, force: bool) -> Option<Arc<Vec<u8>>> {
    cached_image(file, cache_key, Kind::ImageThumb, 480, 360, Format::Jpeg(80), force)
}

fn cached_image(file: &Path, cache_key: &str, kind: Kind, width: i32, height: i32,
                format: Format, force: bool) -> Option<Arc<Vec<u8>>> {
    let ext = ext_of(&file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    {
        let c = cache().lock().unwrap();
        if let Some(hit) = c.map.get(cache_key).cloned() { return Some(hit); }
        // Kegagalan baru-baru ini tidak diulang untuk thumbnail grid
        // (folder besar tidak menghantam decoder berulang-ulang);
        // preview klik selalu mencoba lagi.
        // Retry eksplisit dari browser (force) melewati cache gagal:
        // kegagalan sesaat tidak mengunci thumbnail jadi badge.
        if kind != Kind::HeifPreview && !force {
            if let Some(at) = c.failed.get(cache_key) {
                if at.elapsed() < Duration::from_secs(FAIL_CACHE_SECS) {
                    drop(c); diag("fail_cache", &ext, None); return None;
                }
            }
        }
    }
    let priority = kind == Kind::HeifPreview;
    // Batas tunggu total (antre + ekstraksi). Worker yang melewati
    // batas tetap menyelesaikan dan mengisi cache untuk permintaan
    // berikutnya, jadi thumbnail grid akhirnya muncul juga.
    let wait_secs = if priority { 30 } else { 60 };
    let path = file.to_path_buf();
    let key = cache_key.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let out = extract_and_cache(&path, &key, kind, width, height, format, &ext);
        let _ = tx.send(out);
    });
    match rx.recv_timeout(Duration::from_secs(wait_secs)) {
        Ok(out) => out,
        Err(_) => {
            diag("wait_timeout", &ext_of(&file.file_name()
                .map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), None);
            None
        }
    }
}

fn extract_and_cache(file: &Path, cache_key: &str, kind: Kind, width: i32, height: i32,
                     format: Format, ext: &str) -> Option<Arc<Vec<u8>>> {
    let priority = kind == Kind::HeifPreview;
    let Some(_permit) = acquire(priority, Duration::from_secs(55)) else {
        diag("queue_timeout", ext, None);
        return None;
    };
    // Worker lain mungkin sudah mengisi cache selagi kita antre.
    if let Some(hit) = cache().lock().unwrap().map.get(cache_key).cloned() {
        return Some(hit);
    }
    let pixels = match kind {
        Kind::Video => shell_pixels(file, width, height, ext),
        Kind::HeifThumb | Kind::HeifPreview | Kind::ImageThumb => {
            wic_pixels(file, width, height, ext)
                .or_else(|| shell_pixels(file, width, height, ext))
        }
    };
    let bytes = pixels.and_then(|(w, h, px)| match format {
        Format::Bmp => Some(encode_bmp(w, h, &px)),
        Format::Jpeg(q) => encode_jpeg(w, h, &px, q),
    });
    match bytes {
        Some(bytes) => {
            let arc = Arc::new(bytes);
            let mut c = cache().lock().unwrap();
            c.failed.remove(cache_key);
            if arc.len() <= MAX_CACHE_BYTES {
                if let Some(old) = c.map.remove(cache_key) { c.bytes -= old.len(); }
                c.order.retain(|k| k != cache_key);
                c.bytes += arc.len();
                c.map.insert(cache_key.to_string(), arc.clone());
                c.order.push_back(cache_key.to_string());
                while c.bytes > MAX_CACHE_BYTES || c.map.len() > MAX_CACHE_ENTRIES {
                    let Some(old) = c.order.pop_front() else { break };
                    if let Some(v) = c.map.remove(&old) { c.bytes -= v.len(); }
                }
            }
            Some(arc)
        }
        None => {
            cache().lock().unwrap().failed.insert(cache_key.to_string(), Instant::now());
            diag("extract_failed", ext, None);
            None
        }
    }
}

fn encode_bmp(w: i32, h: i32, pixels: &[u8]) -> Vec<u8> {
    let mut bmp = Vec::with_capacity(54 + pixels.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((54 + pixels.len()) as u32).to_le_bytes());
    bmp.extend_from_slice(&[0u8; 4]);
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&w.to_le_bytes());
    bmp.extend_from_slice(&(-h).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&32u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    bmp.extend_from_slice(&[0u8; 16]);
    bmp.extend_from_slice(pixels);
    bmp
}

fn encode_jpeg(w: i32, h: i32, bgra: &[u8], quality: u8) -> Option<Vec<u8>> {
    if w <= 0 || h <= 0 || w > u16::MAX as i32 || h > u16::MAX as i32 { return None; }
    if bgra.len() < (w as usize) * (h as usize) * 4 { return None; }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality)
        .encode(bgra, w as u16, h as u16, jpeg_encoder::ColorType::Bgra).ok()?;
    Some(out)
}

/// Ukuran target fit-di-dalam-kotak tanpa upscale.
fn fit_size(src_w: u32, src_h: u32, max_w: i32, max_h: i32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 { return (0, 0); }
    let scale = (max_w as f64 / src_w as f64).min(max_h as f64 / src_h as f64).min(1.0);
    let w = ((src_w as f64 * scale).round() as u32).max(1);
    let h = ((src_h as f64 * scale).round() as u32).max(1);
    (w, h)
}

/// Terapkan orientasi EXIF (1-8) ke piksel BGRA. Mengembalikan
/// (lebar, tinggi, piksel) baru; orientasi 1/tidak dikenal apa adanya.
fn apply_orientation(w: i32, h: i32, px: &[u8], orientation: u16) -> (i32, i32, Vec<u8>) {
    if !(2..=8).contains(&orientation) || w <= 0 || h <= 0 {
        return (w, h, px.to_vec());
    }
    let swap = orientation >= 5;
    let (nw, nh) = if swap { (h, w) } else { (w, h) };
    let mut out = vec![0u8; px.len()];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = match orientation {
                2 => (w - 1 - x, y),           // flip horizontal
                3 => (w - 1 - x, h - 1 - y),   // putar 180
                4 => (x, h - 1 - y),           // flip vertikal
                5 => (y, x),                   // transpose
                6 => (h - 1 - y, x),           // putar 90 CW
                7 => (h - 1 - y, w - 1 - x),   // transverse
                8 => (y, w - 1 - x),           // putar 90 CCW
                _ => (x, y),
            };
            let src = ((y * w + x) * 4) as usize;
            let dst = ((dy * nw + dx) * 4) as usize;
            out[dst..dst + 4].copy_from_slice(&px[src..src + 4]);
        }
    }
    (nw, nh, out)
}

/// Bitmap yang sebagian besar transparan hampir pasti ikon file,
/// bukan foto/cover. Jangan tampilkan ikon menyamar jadi foto.
fn looks_like_icon(w: i32, h: i32, px: &[u8]) -> bool {
    if w > 256 || h > 256 { return false; }
    let total = (w * h) as usize;
    if total == 0 || px.len() < total * 4 { return true; }
    let transparent = (0..total).filter(|i| px[i * 4 + 3] == 0).count();
    transparent * 2 > total
}

// ---------- WIC (utama untuk HEIC/HEIF) ----------

#[cfg(not(windows))]
fn wic_pixels(_file: &Path, _width: i32, _height: i32, _ext: &str) -> Option<(i32, i32, Vec<u8>)> { None }

#[cfg(windows)]
fn wic_pixels(file: &Path, width: i32, height: i32, ext: &str) -> Option<(i32, i32, Vec<u8>)> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{Interface, PCWSTR, PROPVARIANT};
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize,
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };

    fn hr_of<T>(r: &windows::core::Result<T>) -> Option<i32> {
        r.as_ref().err().map(|e| e.code().0)
    }

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // RPC_E_CHANGED_MODE: COM sudah init mode lain di thread ini,
        // tetap bisa dipakai; jangan CoUninitialize milik orang lain.
        let own_com = hr.is_ok();
        if hr.is_err() && hr.0 != 0x80010106u32 as i32 {
            diag("wic_coinit", ext, Some(hr.0));
            return None;
        }
        let result = (|| -> Option<(i32, i32, Vec<u8>)> {
            let factory: IWICImagingFactory = match CoCreateInstance(
                &CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) {
                Ok(f) => f,
                Err(e) => { diag("wic_factory", ext, Some(e.code().0)); return None; }
            };
            let wide: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
            let decoder = match factory.CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand) {
                Ok(d) => d,
                Err(e) => { diag("wic_decoder", ext, Some(e.code().0)); return None; }
            };
            let frame = match decoder.GetFrame(0) {
                Ok(f) => f,
                Err(e) => { diag("wic_frame", ext, Some(e.code().0)); return None; }
            };
            let (mut src_w, mut src_h) = (0u32, 0u32);
            let sized = frame.GetSize(&mut src_w, &mut src_h);
            if sized.is_err() || src_w == 0 || src_h == 0 {
                diag("wic_size", ext, hr_of(&sized));
                return None;
            }
            // Orientasi EXIF bila metadata reader menyediakannya.
            let mut orientation = 1u16;
            if let Ok(reader) = frame.GetMetadataQueryReader() {
                for name in ["/app1/ifd/{ushort=274}", "/ifd/{ushort=274}",
                             "/app1/ifd/exif/{ushort=274}"] {
                    let wname: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
                    let mut value = PROPVARIANT::new();
                    if reader.GetMetadataByName(PCWSTR(wname.as_ptr()),
                        &mut value as *mut PROPVARIANT).is_ok() {
                        let raw = value.as_raw();
                        let vt = raw.Anonymous.Anonymous.vt;
                        let v = match vt {
                            18 => raw.Anonymous.Anonymous.Anonymous.uiVal, // VT_UI2
                            2 => raw.Anonymous.Anonymous.Anonymous.iVal as u16, // VT_I2
                            19 => raw.Anonymous.Anonymous.Anonymous.ulVal as u16, // VT_UI4
                            _ => 1,
                        };
                        if (1..=8).contains(&v) { orientation = v; break; }
                    }
                }
            }
            let (tw, th) = fit_size(src_w, src_h, width, height);
            // Scale dulu (bila perlu) supaya decode foto besar tidak
            // membebani PC server, baru konversi format ke 32bppBGRA.
            let source: IWICBitmapSource = if tw != src_w || th != src_h {
                let scaler = match factory.CreateBitmapScaler() {
                    Ok(s) => s,
                    Err(e) => { diag("wic_scaler_create", ext, Some(e.code().0)); return None; }
                };
                if let Err(e) = scaler.Initialize(&frame, tw, th, WICBitmapInterpolationModeFant) {
                    diag("wic_scaler_init", ext, Some(e.code().0));
                    return None;
                }
                match scaler.cast::<IWICBitmapSource>() {
                    Ok(s) => s,
                    Err(e) => { diag("wic_scaler_cast", ext, Some(e.code().0)); return None; }
                }
            } else {
                match frame.cast::<IWICBitmapSource>() {
                    Ok(s) => s,
                    Err(e) => { diag("wic_frame_cast", ext, Some(e.code().0)); return None; }
                }
            };
            let converter = match factory.CreateFormatConverter() {
                Ok(c) => c,
                Err(e) => { diag("wic_converter_create", ext, Some(e.code().0)); return None; }
            };
            if let Err(e) = converter.Initialize(&source, &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom) {
                diag("wic_converter_init", ext, Some(e.code().0));
                return None;
            }
            let stride = tw * 4;
            let mut pixels = vec![0u8; (stride * th) as usize];
            if let Err(e) = converter.CopyPixels(std::ptr::null(), stride, &mut pixels) {
                diag("wic_copy_pixels", ext, Some(e.code().0));
                return None;
            }
            diag("wic_ok", ext, None);
            Some(apply_orientation(tw as i32, th as i32, &pixels, orientation))
        })();
        if own_com { CoUninitialize(); }
        result
    }
}

// ---------- thumbnail shell (fallback HEIF + cover video) ----------

#[cfg(not(windows))]
fn shell_pixels(_file: &Path, _width: i32, _height: i32, _ext: &str) -> Option<(i32, i32, Vec<u8>)> { None }

#[cfg(windows)]
fn shell_pixels(file: &Path, width: i32, height: i32, ext: &str) -> Option<(i32, i32, Vec<u8>)> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct Guid { d1: u32, d2: u16, d3: u16, d4: [u8; 8] }
    #[repr(C)]
    struct Size { cx: i32, cy: i32 }
    #[repr(C)]
    struct Bitmap {
        bm_type: i32, bm_width: i32, bm_height: i32, bm_width_bytes: i32,
        bm_planes: u16, bm_bits_pixel: u16, bm_bits: *mut std::ffi::c_void,
    }
    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32, width: i32, height: i32, planes: u16, bit_count: u16,
        compression: u32, size_image: u32, x_pels: i32, y_pels: i32,
        clr_used: u32, clr_important: u32,
    }
    type HResult = i32;
    #[repr(C)]
    struct FactoryVTable {
        query_interface: usize, add_ref: usize, release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32,
        get_image: unsafe extern "system" fn(*mut std::ffi::c_void, Size, i32, *mut isize) -> HResult,
    }
    #[repr(C)]
    struct Factory { vtbl: *const FactoryVTable }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut std::ffi::c_void, coinit: u32) -> HResult;
        fn CoUninitialize();
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHCreateItemFromParsingName(path: *const u16, bind_ctx: *mut std::ffi::c_void,
            riid: *const Guid, ppv: *mut *mut std::ffi::c_void) -> HResult;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn GetObjectW(handle: isize, bytes: i32, object: *mut std::ffi::c_void) -> i32;
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
        fn GetDIBits(dc: isize, bitmap: isize, start: u32, lines: u32,
            bits: *mut std::ffi::c_void, info: *mut BitmapInfoHeader, usage: u32) -> i32;
        fn DeleteObject(handle: isize) -> i32;
    }

    const IID_FACTORY: Guid = Guid { d1: 0xbcc18b79, d2: 0xba16, d3: 0x442f,
        d4: [0x80, 0xc4, 0x8a, 0x59, 0xc3, 0x0c, 0x46, 0x3b] };
    const SIIGBF_RESIZETOFIT: i32 = 0x0;
    const SIIGBF_BIGGERSIZEOK: i32 = 0x1;
    const SIIGBF_THUMBNAILONLY: i32 = 0x8;
    const SIIGBF_SCALEUP: i32 = 0x100;
    // Urutan percobaan: thumbnail murni dulu; percobaan terakhir tanpa
    // THUMBNAILONLY hanya diterima bila hasilnya bukan ikon.
    const ATTEMPTS: [(i32, bool); 4] = [
        (SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY, true),
        (SIIGBF_BIGGERSIZEOK | SIIGBF_THUMBNAILONLY, true),
        (SIIGBF_SCALEUP | SIIGBF_THUMBNAILONLY, true),
        (SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK, false),
    ];

    unsafe {
        let hr = CoInitializeEx(std::ptr::null_mut(), 0x2); // COINIT_APARTMENTTHREADED
        let own_com = hr >= 0;
        if hr < 0 && hr != 0x80010106u32 as i32 {
            diag("shell_coinit", ext, Some(hr));
            return None;
        }
        let wide: Vec<u16> = OsStr::new(file).encode_wide().chain(Some(0)).collect();
        let mut factory: *mut Factory = std::ptr::null_mut();
        let hr = SHCreateItemFromParsingName(wide.as_ptr(), std::ptr::null_mut(),
            &IID_FACTORY, &mut factory as *mut _ as *mut *mut std::ffi::c_void);
        if hr < 0 || factory.is_null() {
            diag("shell_create_item", ext, Some(hr));
            if own_com { CoUninitialize(); }
            return None;
        }
        let mut result = None;
        for (flags, thumbnail_only) in ATTEMPTS {
            let mut hbitmap: isize = 0;
            let hr = ((*(*factory).vtbl).get_image)(factory as *mut _,
                Size { cx: width, cy: height }, flags, &mut hbitmap);
            if hr < 0 || hbitmap == 0 {
                diag(&format!("shell_get_image_{flags:#x}"), ext, Some(hr));
                continue;
            }
            let mut bm: Bitmap = std::mem::zeroed();
            let got = GetObjectW(hbitmap, std::mem::size_of::<Bitmap>() as i32,
                &mut bm as *mut _ as *mut std::ffi::c_void);
            if got == 0 || bm.bm_width <= 0 || bm.bm_height <= 0
                || bm.bm_width > 4096 || bm.bm_height > 4096 {
                diag("shell_bitmap_size", ext, None);
                DeleteObject(hbitmap);
                continue;
            }
            let (w, h) = (bm.bm_width, bm.bm_height);
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let mut info = BitmapInfoHeader {
                size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                width: w, height: -h, planes: 1, bit_count: 32, compression: 0,
                size_image: pixels.len() as u32, x_pels: 0, y_pels: 0,
                clr_used: 0, clr_important: 0,
            };
            let dc = GetDC(0);
            let lines = GetDIBits(dc, hbitmap, 0, h as u32,
                pixels.as_mut_ptr() as *mut _, &mut info, 0);
            ReleaseDC(0, dc);
            DeleteObject(hbitmap);
            if lines == 0 {
                diag("shell_get_dibits", ext, None);
                continue;
            }
            if !thumbnail_only && looks_like_icon(w, h, &pixels) {
                diag("shell_icon_rejected", ext, None);
                continue;
            }
            diag("shell_ok", ext, None);
            result = Some((w, h, pixels));
            break;
        }
        ((*(*factory).vtbl).release)(factory as *mut _);
        if own_com { CoUninitialize(); }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klasifikasi_heif_dan_video() {
        assert!(is_heif("IMG_0975.HEIC"));
        assert!(is_heif("foto.heif"));
        assert!(is_heif("burst.heics"));
        assert!(!is_heif("foto.jpg"));
        assert!(is_video("clip.MKV"));
        assert!(!is_video("IMG_0975.HEIC"));
        assert!(is_thumb_image("foto.JPG"));
        assert!(is_thumb_image("gambar.webp"));
        assert!(is_thumb_image("scan.png"));
        assert!(!is_thumb_image("IMG_0975.HEIC"));
        assert!(!is_thumb_image("clip.mp4"));
    }

    #[test]
    fn jpeg_dari_piksel_bgra() {
        let px = vec![0u8, 0, 255, 255].repeat(16 * 16);
        let jpg = encode_jpeg(16, 16, &px, 88).unwrap();
        assert_eq!(&jpg[0..2], &[0xFF, 0xD8]);
        assert_eq!(&jpg[jpg.len() - 2..], &[0xFF, 0xD9]);
        assert!(encode_jpeg(0, 16, &px, 88).is_none());
    }

    #[test]
    fn fit_size_tanpa_upscale() {
        assert_eq!(fit_size(4032, 3024, 480, 360), (480, 360));
        assert_eq!(fit_size(3024, 4032, 2048, 2048), (1536, 2048));
        assert_eq!(fit_size(800, 600, 2048, 2048), (800, 600));
        assert_eq!(fit_size(0, 600, 480, 360), (0, 0));
    }

    #[test]
    fn orientasi_exif() {
        // 2x1: piksel merah lalu hijau (BGRA).
        let px = vec![0, 0, 255, 255, 0, 255, 0, 255];
        let (w, h, out) = apply_orientation(2, 1, &px, 1);
        assert_eq!((w, h), (2, 1));
        assert_eq!(out, px);
        // Putar 90 CW: jadi 1x2, merah di atas.
        let (w, h, out) = apply_orientation(2, 1, &px, 6);
        assert_eq!((w, h), (1, 2));
        assert_eq!(&out[0..4], &[0, 0, 255, 255]);
        assert_eq!(&out[4..8], &[0, 255, 0, 255]);
        // Flip horizontal: hijau dulu.
        let (_, _, out) = apply_orientation(2, 1, &px, 2);
        assert_eq!(&out[0..4], &[0, 255, 0, 255]);
    }

    #[test]
    fn ikon_transparan_ditolak() {
        let icon = vec![0u8; 256 * 256 * 4];
        assert!(looks_like_icon(256, 256, &icon));
        let photo = vec![10u8, 20, 30, 255].repeat(256 * 256);
        assert!(!looks_like_icon(256, 256, &photo));
        assert!(!looks_like_icon(480, 360, &icon));
    }

    #[test]
    fn antrean_preview_mendahului_thumbnail() {
        // Isi kedua slot, lalu antre thumbnail dan preview; slot bebas
        // berikutnya harus diambil preview lebih dulu.
        let p1 = acquire(false, Duration::from_secs(1)).unwrap();
        let p2 = acquire(false, Duration::from_secs(1)).unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<&str>();
        let tx2 = tx.clone();
        let thumb = std::thread::spawn(move || {
            let _p = acquire(false, Duration::from_secs(5)).unwrap();
            tx.send("thumb").unwrap();
            std::thread::sleep(Duration::from_millis(50));
        });
        std::thread::sleep(Duration::from_millis(50));
        let preview = std::thread::spawn(move || {
            let _p = acquire(true, Duration::from_secs(5)).unwrap();
            tx2.send("preview").unwrap();
            std::thread::sleep(Duration::from_millis(50));
        });
        std::thread::sleep(Duration::from_millis(50));
        drop(p1);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "preview");
        drop(p2);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "thumb");
        thumb.join().unwrap();
        preview.join().unwrap();
    }
}
