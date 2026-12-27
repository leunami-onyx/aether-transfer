use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct Config {
    pub folders: Vec<PathBuf>,
    pub port: u16,
    pub pin: String,
    pub allow_upload: bool,
    pub autostart: bool,
    /// Folder khusus Mode Publik. Hanya folder ini yang dibagikan
    /// saat mode publik, tidak pernah seluruh drive.
    pub public_folder: Option<PathBuf>,
    /// Durasi Mode Publik sebelum server berhenti sendiri (menit).
    pub public_minutes: u64,
    /// Mode terakhir selected di picker (picker tetap tampil saat
    /// aplikasi dibuka manual; autostart langsung memakai ini).
    pub last_mode_public: bool,
}

pub fn rand_u64(seed: u64) -> u64 {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut x = t ^ seed.wrapping_mul(0x9E3779B97F4A7C15) ^ (std::process::id() as u64) << 32;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    x.wrapping_mul(0x2545F4914F6CDD1D)
}

pub fn new_pin() -> String { format!("{:06}", rand_u64(7) % 1_000_000) }

impl Default for Config {
    fn default() -> Self {
        let mut folders = Vec::new();
        if let Some(home) = home_dir() {
            for name in ["Pictures", "Videos"] {
                let p = home.join(name);
                if p.is_dir() { folders.push(p); }
            }
            if folders.is_empty() { folders.push(home); }
        }
        Config { folders, port: 8765, pin: new_pin(), allow_upload: false, autostart: false,
                 public_folder: None, public_minutes: 30, last_mode_public: false }
    }
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)
}

pub fn config_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("AetherTransfer").join("config.txt");
    }
    home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".aether-transfer").join("config.txt")
}

impl Config {
    pub fn load() -> Config {
        let mut cfg = Config::default();
        if let Ok(text) = std::fs::read_to_string(config_path()) {
            cfg.folders.clear();
            for line in text.trim_start_matches('\u{feff}').lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "folder" => cfg.folders.push(PathBuf::from(v.trim())),
                        "port" => if let Ok(p) = v.trim().parse() { cfg.port = p; },
                        "pin" => if v.trim().len() == 6 { cfg.pin = v.trim().to_string(); },
                        "upload" => cfg.allow_upload = v.trim() == "1",
                        "autostart" => cfg.autostart = v.trim() == "1",
                        "public_folder" => {
                            let v = v.trim();
                            if !v.is_empty() { cfg.public_folder = Some(PathBuf::from(v)); }
                        }
                        "last_mode" => cfg.last_mode_public = v.trim() == "publik",
                        "public_minutes" => if let Ok(m) = v.trim().parse::<u64>() {
                            if [15, 30, 60].contains(&m) { cfg.public_minutes = m; }
                        }
                        _ => {}
                    }
                }
            }
            if cfg.folders.is_empty() { cfg.folders = Config::default().folders; }
        }
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path();
        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
        let mut s = String::new();
        for f in &self.folders { s.push_str(&format!("folder={}\n", f.display())); }
        s.push_str(&format!("port={}\npin={}\nupload={}\nautostart={}\n",
            self.port, self.pin, self.allow_upload as u8, self.autostart as u8));
        // Mode Publik: folder + timer disimpan, PIN publik TIDAK
        // pernah disimpan (selalu acak baru tiap server publik mulai).
        if let Some(f) = &self.public_folder {
            s.push_str(&format!("public_folder={}\n", f.display()));
        }
        s.push_str(&format!("public_minutes={}\nlast_mode={}\n", self.public_minutes,
            if self.last_mode_public { "publik" } else { "rumah" }));
        std::fs::write(path, s)
    }
}


/// Folder publik bawaan: Documents\\Aether Transfer Public.
pub fn default_public_folder() -> Option<PathBuf> {
    home_dir().map(|h| h.join("Documents").join("Aether Transfer Public"))
}

/// Folder publik tidak boleh akar drive (D:\\, E:\\, /) supaya
/// mode publik tidak pernah membagikan satu drive penuh.
pub fn is_drive_root(p: &std::path::Path) -> bool {
    use std::path::Component;
    // Bentuk teks akar drive Windows, juga terdeteksi saat tes di
    // non-Windows: "D:", "D:\\", "D:/".
    let text = p.to_string_lossy();
    let t = text.trim();
    let b = t.as_bytes();
    if (b.len() == 2 || (b.len() == 3 && (b[2] == b'\\' || b[2] == b'/')))
        && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return true;
    }
    let comps: Vec<Component> = p.components().collect();
    comps.len() <= 2 && comps.iter().all(|c| matches!(c,
        Component::Prefix(_) | Component::RootDir))
        || p.parent().is_none()
}

impl Config {
    /// Konfigurasi efektif Mode Publik: HANYA folder publik,
    /// hanya-baca paksa, PIN segar yang diberikan pemanggil.
    /// Folder rumah (D:\\, E:\\) dan izin upload rumah tidak ikut.
    pub fn public_effective(&self, fresh_pin: String) -> Option<Config> {
        let folder = self.public_folder.clone().or_else(default_public_folder)?;
        if is_drive_root(&folder) { return None; }
        let mut cfg = self.clone();
        cfg.folders = vec![folder];
        cfg.allow_upload = false;
        cfg.pin = fresh_pin;
        Some(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publik_hanya_folder_khusus_dan_read_only() {
        let mut cfg = Config::default();
        cfg.folders = vec![PathBuf::from("D:\\"), PathBuf::from("E:\\")];
        cfg.allow_upload = true;
        cfg.pin = "111111".into();
        cfg.public_folder = Some(PathBuf::from("C:\\Users\\x\\Documents\\Aether Transfer Public"));
        let eff = cfg.public_effective("654321".into()).unwrap();
        assert_eq!(eff.folders.len(), 1);
        assert!(eff.folders[0].to_string_lossy().ends_with("Aether Transfer Public"));
        assert!(!eff.allow_upload, "upload harus mati paksa di mode publik");
        assert_eq!(eff.pin, "654321");
        // konfigurasi rumah tidak berubah
        assert_eq!(cfg.folders.len(), 2);
        assert!(cfg.allow_upload);
    }

    #[test]
    fn publik_tolak_akar_drive() {
        assert!(is_drive_root(&PathBuf::from("D:\\")));
        assert!(is_drive_root(&PathBuf::from("/")));
        assert!(!is_drive_root(&PathBuf::from("D:\\UPLOAD")));
        let mut cfg = Config::default();
        cfg.public_folder = Some(PathBuf::from("E:\\"));
        assert!(cfg.public_effective("123456".into()).is_none());
    }
}

#[derive(Clone, Debug)]
pub struct Iface {
    pub name: String,
    pub ip: String,
    pub wired: bool,
    pub speed: String,
}

impl Iface {
    pub fn label(&self) -> String {
        let kind = if self.wired { "Ethernet cable (preferred)" } else { "Wi-Fi" };
        if self.speed.is_empty() { format!("{} · {}", kind, self.name) }
        else { format!("{} · {} · {}", kind, self.name, self.speed) }
    }
    pub fn url(&self, port: u16) -> String { format!("http://{}:{}", self.ip, port) }
}

/// Deteksi interface jaringan rumah yang aktif. Ethernet kabel
/// selalu diurutkan first (server idealnya kabel ke router,
/// klien boleh Wi-Fi 5 GHz ke router yang sama).
pub fn interfaces() -> Vec<Iface> {
    let mut out: Vec<Iface> = Vec::new();
    #[cfg(windows)]
    {
        let script = "Get-NetAdapter | Where-Object Status -eq 'Up' | ForEach-Object { $ip = Get-NetIPAddress -InterfaceIndex $_.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue | Select-Object -First 1; if ($ip) { \"$($_.Name)|$($ip.IPAddress)|$($_.PhysicalMediaType)|$($_.LinkSpeed)\" } }";
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
        if let Ok(o) = cmd.output() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let parts: Vec<&str> = line.trim().split('|').collect();
                if parts.len() >= 3 && parts[1].starts_with("192.168.")
                    || parts.len() >= 3 && (parts[1].starts_with("10.") || parts[1].starts_with("172."))
                {
                    out.push(Iface {
                        name: parts[0].to_string(),
                        ip: parts[1].to_string(),
                        wired: parts[2].contains("802.3"),
                        speed: parts.get(3).unwrap_or(&"").to_string(),
                    });
                }
            }
        }
    }
    if out.is_empty() {
        // Fallback: IP LAN utama lewat trik UDP connect.
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect("192.168.1.1:80").is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    out.push(Iface { name: "LAN".into(), ip: addr.ip().to_string(),
                                     wired: true, speed: String::new() });
                }
            }
        }
    }
    out.sort_by_key(|i| !i.wired);
    out
}

/// Alamat jaringan rumah saja, Ethernet kabel first.
pub fn addresses(port: u16) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = interfaces().iter()
        .map(|i| (i.label(), i.url(port))).collect();
    if let Ok(host) = std::env::var("COMPUTERNAME") {
        out.push(("Computer name".into(), format!("http://{}:{}", host.to_lowercase(), port)));
    }
    out.push(("This computer only".into(), format!("http://127.0.0.1:{}", port)));
    out
}

#[derive(Clone, Debug)]
pub struct Drive { pub letter: String, pub label: String, pub free_gb: f64 }

/// Drive Windows berhuruf saja (partisi tanpa huruf tidak pernah
/// disentuh). E: DATA ditandai disarankan untuk media di GUI.
pub fn drives() -> Vec<Drive> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        let script = "Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3' | ForEach-Object { \"$($_.DeviceID)|$($_.VolumeName)|$([math]::Round($_.FreeSpace/1GB,1))\" }";
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
        if let Ok(o) = cmd.output() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let parts: Vec<&str> = line.trim().split('|').collect();
                if parts.len() >= 3 {
                    out.push(Drive { letter: parts[0].to_string(),
                        label: parts[1].to_string(),
                        free_gb: parts[2].parse().unwrap_or(0.0) });
                }
            }
        }
    }
    out
}
