//! Installer bawaan per-pengguna (tanpa admin): exe yang sama
//! memasang dirinya ke %LOCALAPPDATA%\Programs\Aether Transfer,
//! shortcut Start Menu + Desktop, entri uninstall HKCU.
//! Berkas bernama *setup* menjalankan installer.

use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "Aether Transfer";
pub const EXE_NAME: &str = "aether-transfer.exe";
const UNINSTALL_KEY: &str =
    r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\AetherTransfer";
const RUN_KEY: &str = r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Run";

pub struct Paths { pub dir: PathBuf, pub exe: PathBuf, pub start: PathBuf, pub desktop: PathBuf }

pub fn paths() -> Paths {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| local.clone());
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| local.clone());
    let dir = local.join("Programs").join(APP_NAME);
    Paths {
        exe: dir.join(EXE_NAME),
        start: appdata.join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{}.lnk", APP_NAME)),
        desktop: home.join("Desktop").join(format!("{}.lnk", APP_NAME)),
        dir,
    }
}

fn ps_escape(s: &str) -> String { s.replace('\'', "''") }

fn run_hidden(program: &str, args: &[String]) -> std::io::Result<std::process::ExitStatus> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.status()
}

fn shortcut(link: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = link.parent() { let _ = std::fs::create_dir_all(parent); }
    let script = format!(
        "$ws=New-Object -ComObject WScript.Shell;$sc=$ws.CreateShortcut('{}');$sc.TargetPath='{}';$sc.WorkingDirectory='{}';$sc.IconLocation='{},0';$sc.Description='{}';$sc.Save()",
        ps_escape(&link.to_string_lossy()), ps_escape(&target.to_string_lossy()),
        ps_escape(&target.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()),
        ps_escape(&target.to_string_lossy()), APP_NAME);
    let st = run_hidden("powershell.exe", &["-NoProfile".into(), "-ExecutionPolicy".into(),
        "Bypass".into(), "-Command".into(), script]).map_err(|e| e.to_string())?;
    if st.success() { Ok(()) } else { Err(format!("failed to create shortcut {}", link.display())) }
}

fn reg(args: &[&str]) -> Result<(), String> {
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let st = run_hidden("reg.exe", &argv).map_err(|e| e.to_string())?;
    if st.success() { Ok(()) } else { Err(format!("registry failed: {}", args.join(" "))) }
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        reg(&["add", RUN_KEY, "/v", "AetherTransfer", "/t", "REG_SZ", "/d",
              &format!("\"{}\" --autostart", exe.display()), "/f"])
    } else {
        // Hapus; tidak ada pun dianggap berhasil.
        let _ = reg(&["delete", RUN_KEY, "/v", "AetherTransfer", "/f"]);
        Ok(())
    }
}

/// Aturan firewall masuk untuk port server. Butuh admin: minta
/// elevasi lewat PowerShell RunAs (jendela UAC muncul sekali).
pub fn add_firewall_rule(port: u16) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let inner = format!(
        "netsh advfirewall firewall delete rule name='Aether Transfer' | Out-Null; netsh advfirewall firewall add rule name='Aether Transfer' dir=in action=allow protocol=TCP localport={} program='{}' profile=private",
        port, ps_escape(&exe.to_string_lossy()));
    let script = format!("Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-Command','{}'",
        ps_escape(&inner));
    let st = run_hidden("powershell.exe", &["-NoProfile".into(), "-ExecutionPolicy".into(),
        "Bypass".into(), "-Command".into(), script]).map_err(|e| e.to_string())?;
    if st.success() { Ok(()) } else { Err("elevation request was cancelled".into()) }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FirewallStatus {
    Allowed(String), // profiles, e.g. "Private, Public"
    NotAllowed,
    Unknown,
}

impl FirewallStatus {
    pub fn label(&self) -> String {
        match self {
            FirewallStatus::Allowed(p) if p.is_empty() => "Allowed".into(),
            FirewallStatus::Allowed(p) => format!("Allowed ({})", p),
            FirewallStatus::NotAllowed => "Not allowed".into(),
            FirewallStatus::Unknown => "Unknown".into(),
        }
    }
}

/// Parse lines "Name|Enabled|Direction|Action|Profile|Protocol|LocalPort|Program"
/// from the Windows Firewall query. Allowed only for a real enabled
/// inbound allow rule covering TCP `port` (or any port) for this
/// program or any program (an existing rule is program-any).
pub fn parse_firewall_output(text: &str, port: u16) -> FirewallStatus {
    let mut saw_rule = false;
    let mut profiles: Vec<String> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.trim().split('|').collect();
        if f.len() < 7 { continue; }
        saw_rule = true;
        let enabled = f[1].eq_ignore_ascii_case("True") || f[1] == "1";
        let inbound = f[2].eq_ignore_ascii_case("Inbound") || f[2] == "1";
        let allow = f[3].eq_ignore_ascii_case("Allow") || f[3] == "2";
        let proto_tcp = f[5].eq_ignore_ascii_case("TCP") || f[5] == "6"
            || f[5].eq_ignore_ascii_case("Any");
        let port_ok = f[6].eq_ignore_ascii_case("Any")
            || f[6].split(',').any(|p| p.trim() == port.to_string());
        let prog = f.get(7).copied().unwrap_or("Any");
        let prog_ok = prog.eq_ignore_ascii_case("Any") || prog.is_empty()
            || prog.to_lowercase().contains("aether-transfer");
        if enabled && inbound && allow && proto_tcp && port_ok && prog_ok {
            for prof in f[4].split(',') {
                let prof = prof.trim();
                // Profile bitmask fallback: 1=Domain 2=Private 4=Public
                let names: Vec<&str> = match prof {
                    "1" => vec!["Domain"], "2" => vec!["Private"],
                    "4" => vec!["Public"], "3" => vec!["Domain", "Private"],
                    "5" => vec!["Domain", "Public"], "6" => vec!["Private", "Public"],
                    "7" => vec!["Domain", "Private", "Public"],
                    "Any" => vec!["All profiles"],
                    other => vec![other],
                };
                for n in names {
                    if !n.is_empty() && !profiles.iter().any(|x| x == n) {
                        profiles.push(n.to_string());
                    }
                }
            }
        }
    }
    if !profiles.is_empty() {
        FirewallStatus::Allowed(profiles.join(", "))
    } else if saw_rule || text.contains("AETHER_FW_OK") {
        FirewallStatus::NotAllowed
    } else {
        FirewallStatus::Unknown
    }
}

/// Read the real Windows Firewall status for this app / TCP port.
/// Honest Unknown when the query cannot run or returns nothing.
pub fn firewall_status(port: u16) -> FirewallStatus {
    #[cfg(windows)]
    {
        let script = format!("try {{ Write-Output 'AETHER_FW_OK'; foreach ($r in Get-NetFirewallRule -ErrorAction Stop) {{ $pf = $r | Get-NetFirewallPortFilter; if ($r.DisplayName -eq 'Aether Transfer' -or $pf.LocalPort -eq '{}') {{ $af = $r | Get-NetFirewallApplicationFilter; \"$($r.DisplayName)|$($r.Enabled)|$($r.Direction)|$($r.Action)|$($r.Profile)|$($pf.Protocol)|$($pf.LocalPort)|$($af.Program)\" }} }} }} catch {{ Write-Output 'AETHER_FW_ERR' }}", port);
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]);
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
        match cmd.output() {
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout);
                if text.contains("AETHER_FW_ERR") { return FirewallStatus::Unknown; }
                return parse_firewall_output(&text, port);
            }
            Err(_) => return FirewallStatus::Unknown,
        }
    }
    #[cfg(not(windows))]
    { let _ = port; FirewallStatus::Unknown }
}

#[cfg(test)]
mod fw_tests {
    use super::*;
    #[test]
    fn firewall_parse_asus_rule() {
        // Existing rule example: Aether Transfer, TCP 80, Private+Public, program any
        let out = "AETHER_FW_OK\nAether Transfer|True|Inbound|Allow|Private, Public|TCP|80|Any\n";
        assert_eq!(parse_firewall_output(out, 80),
            FirewallStatus::Allowed("Private, Public".into()));
        assert_eq!(parse_firewall_output(out, 8765), FirewallStatus::NotAllowed);
    }
    #[test]
    fn firewall_parse_states() {
        assert_eq!(parse_firewall_output("AETHER_FW_OK\n", 80), FirewallStatus::NotAllowed);
        assert_eq!(parse_firewall_output("", 80), FirewallStatus::Unknown);
        let disabled = "AETHER_FW_OK\nAether Transfer|False|Inbound|Allow|Private|TCP|80|Any\n";
        assert_eq!(parse_firewall_output(disabled, 80), FirewallStatus::NotAllowed);
        let prog = "AETHER_FW_OK\nAether Transfer|True|Inbound|Allow|Private|TCP|8765|C:\\Apps\\aether-transfer.exe\n";
        assert_eq!(parse_firewall_output(prog, 8765), FirewallStatus::Allowed("Private".into()));
    }
}

fn install(desktop: bool) -> Result<Paths, String> {
    let p = paths();
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&p.dir).map_err(|e| e.to_string())?;
    let same = current.canonicalize().ok().zip(p.exe.canonicalize().ok())
        .map(|(a, b)| a == b).unwrap_or(false);
    if !same { std::fs::copy(&current, &p.exe).map_err(|e| e.to_string())?; }
    if !p.exe.exists() { return Err("installed executable not found".into()); }
    shortcut(&p.start, &p.exe)?;
    if desktop { shortcut(&p.desktop, &p.exe)?; }
    let size_kb = std::fs::metadata(&p.exe).map(|m| m.len() / 1024).unwrap_or(0).to_string();
    let exe = p.exe.to_string_lossy().into_owned();
    for (name, kind, data) in [
        ("DisplayName", "REG_SZ", APP_NAME.to_string()),
        ("DisplayVersion", "REG_SZ", env!("CARGO_PKG_VERSION").to_string()),
        ("Publisher", "REG_SZ", "leunami-onyx".to_string()),
        ("InstallLocation", "REG_SZ", p.dir.to_string_lossy().into_owned()),
        ("DisplayIcon", "REG_SZ", format!("{},0", exe)),
        ("UninstallString", "REG_SZ", format!("\"{}\" --uninstall", exe)),
        ("QuietUninstallString", "REG_SZ", format!("\"{}\" --uninstall --yes", exe)),
        ("NoModify", "REG_DWORD", "1".to_string()),
        ("NoRepair", "REG_DWORD", "1".to_string()),
        ("EstimatedSize", "REG_DWORD", size_kb),
    ] {
        reg(&["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", &data, "/f"])?;
    }
    Ok(p)
}

fn uninstall() -> Result<(), String> {
    let p = paths();
    let _ = std::fs::remove_file(&p.start);
    let _ = std::fs::remove_file(&p.desktop);
    let _ = set_autostart(false);
    let _ = reg(&["delete", UNINSTALL_KEY, "/f"]);
    let mut cmd = std::process::Command::new("cmd.exe");
    cmd.args(["/c", &format!("timeout /t 2 /nobreak >nul & rmdir /s /q \"{}\"", p.dir.display())]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn message_box(text: &str, caption: &str, flags: u32) -> i32 {
    #[link(name = "user32")]
    extern "system" { fn MessageBoxW(h: isize, t: *const u16, c: *const u16, f: u32) -> i32; }
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe { MessageBoxW(0, wide(text).as_ptr(), wide(caption).as_ptr(), flags) }
}
#[cfg(not(windows))]
fn message_box(_t: &str, _c: &str, _f: u32) -> i32 { 6 }

const MB_YESNOCANCEL: u32 = 0x3;
const MB_YESNO: u32 = 0x4;
const MB_ICONQUESTION: u32 = 0x20;
const MB_ICONINFORMATION: u32 = 0x40;
const MB_ICONERROR: u32 = 0x10;
const IDYES: i32 = 6;
const IDNO: i32 = 7;

/// Some(kode) = mode installer jalan, GUI tidak dibuka.
pub fn handle_args() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe_name = std::env::current_exe().ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--uninstall") {
        if !has("--yes") {
            let jawab = message_box(&format!("Uninstall {}? Installed files and shortcuts will be removed. Settings and shared files are not touched.", APP_NAME),
                APP_NAME, MB_YESNO | MB_ICONQUESTION);
            if jawab != IDYES { return Some(0); }
        }
        return Some(match uninstall() {
            Ok(()) => { if !has("--yes") { message_box("Aether Transfer has been uninstalled.", APP_NAME, MB_ICONINFORMATION); } 0 }
            Err(e) => { message_box(&format!("Uninstall failed: {}", e), APP_NAME, MB_ICONERROR); 1 }
        });
    }
    if has("--install") || exe_name.contains("setup") {
        let mut desktop = !has("--no-desktop-shortcut");
        if !has("--install") && !has("--yes") {
            let jawab = message_box(&format!("Install {} {} for this user (no admin required)?\n\nYes: install with a Desktop shortcut.\nNo: install without a Desktop shortcut.\nCancel: abort.",
                APP_NAME, env!("CARGO_PKG_VERSION")), &format!("{} Setup", APP_NAME),
                MB_YESNOCANCEL | MB_ICONQUESTION);
            if jawab != IDYES && jawab != IDNO { return Some(0); }
            desktop = jawab == IDYES;
        }
        return Some(match install(desktop) {
            Ok(p) => {
                if !has("--yes") {
                    message_box(&format!("{} installed in:\n{}\n\nOpen it from the Start Menu or Desktop, choose Home Mode or Public Mode, start the server, then open the address from the other device.",
                        APP_NAME, p.dir.display()), APP_NAME, MB_ICONINFORMATION);
                }
                0
            }
            Err(e) => { message_box(&format!("Install failed: {}", e), APP_NAME, MB_ICONERROR); 1 }
        });
    }
    None
}
