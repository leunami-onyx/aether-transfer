fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let versi = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.3".into());
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("CompanyName", "Imanuel");
        res.set("ProductName", "Aether Transfer");
        res.set("FileDescription", "Aether Transfer: LAN file server by Imanuel");
        res.set("Comments", "Conceived, designed, and directed by Imanuel. Developed with AI assistance, tested on real hardware.");
        res.set("LegalCopyright", "\u{00a9} 2026 Imanuel");
        res.set("OriginalFilename", "aether-transfer.exe");
        res.set("InternalName", "aether-transfer");
        res.set("FileVersion", &versi);
        res.set("ProductVersion", &versi);
        let mut p = versi.split('.').map(|s| s.parse::<u64>().unwrap_or(0));
        let numerik = (p.next().unwrap_or(0) << 48) | (p.next().unwrap_or(0) << 32) | (p.next().unwrap_or(0) << 16);
        res.set_version_info(winresource::VersionInfo::FILEVERSION, numerik);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, numerik);
        res.set_manifest(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
</assembly>"#);
        if let Err(e) = res.compile() { println!("cargo:warning=resource gagal: {}", e); }
    }
}
