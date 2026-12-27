use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

fn http(port: u16, req: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    // Helper membaca sampai EOF: minta server menutup koneksi.
    // Keep-alive diuji terpisah dengan dua request satu koneksi.
    let req = req.replace("\r\n\r\n", "\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let code: u16 = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (code, head, raw[split + 4..].to_vec())
}

struct Kill(Child);
impl Drop for Kill { fn drop(&mut self) { let _ = self.0.kill(); } }

#[test]
fn server_end_to_end() {
    let base = std::env::temp_dir().join(format!("at-it-{}", std::process::id()));
    let root = base.join("media");
    std::fs::create_dir_all(root.join("foto")).unwrap();
    std::fs::write(root.join("foto/a.jpg"), vec![7u8; 5000]).unwrap();
    std::fs::write(root.join("video.mp4"), (0u8..=255).cycle().take(100_000).collect::<Vec<_>>()).unwrap();
    let mut hevc = b"....ftypmp42....hvc1".to_vec(); hevc.extend(vec![0u8; 2000]);
    std::fs::write(root.join("hevc.mp4"), &hevc).unwrap();
    std::fs::write(root.join("foto/b.jpg"), vec![9u8; 3000]).unwrap();
    let heic_bytes: Vec<u8> = b"....ftypheic....mif1heic".iter().cloned()
        .chain((0u8..=255).cycle().take(4000)).collect();
    std::fs::write(root.join("foto/IMG_0975.HEIC"), &heic_bytes).unwrap();
    std::fs::write(base.join("rahasia.txt"), b"jangan bocor").unwrap();
    // folder besar sintetis sekelas CAMERA asli (582 item)
    std::fs::create_dir_all(root.join("besar")).unwrap();
    for i in 0..582 {
        std::fs::write(root.join(format!("besar/IMG_{:04}.jpg", i)), vec![3u8; 2000]).unwrap();
    }
    // config temp lewat HOME
    std::fs::create_dir_all(base.join("home/.aether-transfer")).unwrap();
    std::fs::write(base.join("home/.aether-transfer/config.txt"),
        format!("folder={}\nport=18765\npin=123456\nupload=1\nautostart=0\n", root.display())).unwrap();

    let child = Command::new(env!("CARGO_BIN_EXE_aether-transfer"))
        .args(["--serve", "18765"])
        .env("HOME", base.join("home"))
        .env_remove("APPDATA").env_remove("USERPROFILE")
        .stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().unwrap();
    let _kill = Kill(child);
    for _ in 0..50 {
        if TcpStream::connect(("127.0.0.1", 18765)).is_ok() { break; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    // halaman web membawa shortcut navigasi + HEIC + sort Terlama 0.1.3
    let (code, _, body) = http(18765, "GET / HTTP/1.1\r\nHost: x\r\n\r\n", b"");
    assert_eq!(code, 200);
    let html = String::from_utf8_lossy(&body);
    for needle in ["backBtn", "fwdBtn", "upBtn", "homeBtn", "driveBtns", "pinBtn",
                   "at_favs", "ArrowLeft", "ArrowRight", "ArrowUp",
                   "Grid view", "selectAllVisible", "clearSelection",
                   "zip-selected", "hvc1", "selBar", "/poster", "data-poster",
                   "isHeif", "previewUrl", "/preview", "Oldest", "at_sort", "badge",
                   "PAGE=100", "loadMore", "Load", "folderPh", "folderSvg",
                   "posterQueue", "posterActive=0", "queuePoster", "nearViewport",
                   "retried", "retry=1", "navAbort", "listThumb", "nameCell",
                   "listPh", "id=\"dock\"", "position:sticky", "id=\"crumbs\"", "thead th{background:#171714}", "id=\"colHead\"", "selAllBox", "table-layout:fixed", "brandMark", "/favicon.ico", "/logo.png", "directed by Imanuel"] {
        assert!(html.contains(needle), "hilang: {}", needle);
    }
    // Folder tidak boleh tampil sebagai badge teks DIR di daftar
    // maupun grid; hanya ikon folder SVG.
    for banned in [">DIR<", "\"DIR\"", "bDir", "folderMark", "Recent:", "jumpRecent", "rememberRecent", "syncDockH", "--dock-h"] {
        assert!(!html.contains(banned), "badge DIR masih ada: {}", banned);
    }

    // favicon + logo publik tanpa login, byte ICO/PNG asli
    let (code, head, body) = http(18765, "GET /favicon.ico HTTP/1.1\r\nHost: x\r\n\r\n", b"");
    assert_eq!(code, 200);
    assert!(head.to_lowercase().contains("image/x-icon"));
    assert_eq!(&body[..4], &[0, 0, 1, 0]);
    let (code, head, body) = http(18765, "GET /logo.png HTTP/1.1\r\nHost: x\r\n\r\n", b"");
    assert_eq!(code, 200);
    assert!(head.to_lowercase().contains("image/png"));
    assert_eq!(&body[..8], b"\x89PNG\r\n\x1a\n");

    // tanpa login ditolak
    let (code, _, _) = http(18765, "GET /api/list?root=0&path= HTTP/1.1\r\nHost: x\r\n\r\n", b"");
    assert_eq!(code, 401);
    // PIN salah
    let (code, _, _) = http(18765, "POST /login HTTP/1.1\r\nHost: x\r\nContent-Length: 10\r\n\r\n", b"pin=000000");
    assert_eq!(code, 401);
    // PIN benar -> cookie
    let (code, head, _) = http(18765, "POST /login HTTP/1.1\r\nHost: x\r\nContent-Length: 10\r\n\r\n", b"pin=123456");
    assert_eq!(code, 200);
    let cookie = head.lines().find(|l| l.to_lowercase().starts_with("set-cookie"))
        .unwrap().split(';').next().unwrap().split_once(':').unwrap().1.trim().to_string();
    let auth = format!("Cookie: {}\r\n", cookie);

    // list
    let (code, _, body) = http(18765, &format!("GET /api/list?root=0&path=foto HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 200);
    assert!(String::from_utf8_lossy(&body).contains("a.jpg"));

    // traversal ditolak / tidak bocor
    let (code, _, body) = http(18765, &format!("GET /file?root=0&path=..%2Frahasia.txt HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_ne!(code, 200);
    assert!(!String::from_utf8_lossy(&body).contains("jangan bocor"));

    // range streaming video
    let (code, head, body) = http(18765, &format!("GET /file?root=0&path=video.mp4 HTTP/1.1\r\nHost: x\r\n{}Range: bytes=1000-1999\r\n\r\n", auth), b"");
    assert_eq!(code, 206);
    assert!(head.contains("Content-Range: bytes 1000-1999/100000"));
    assert_eq!(body.len(), 1000);
    assert_eq!(body[0], (1000 % 256) as u8);

    // zip folder
    let (code, _, body) = http(18765, &format!("GET /zip?root=0&path=foto HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 200);
    assert_eq!(&body[0..4], b"PK\x03\x04");
    std::fs::write(base.join("out.zip"), &body).unwrap();

    // upload multipart
    let boundary = "----atboundary";
    let mut payload = Vec::new();
    payload.extend_from_slice(format!("--{}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"baru.txt\"\r\nContent-Type: text/plain\r\n\r\n", boundary).as_bytes());
    payload.extend_from_slice(b"isi upload");
    payload.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());
    let req = format!("POST /upload?root=0&path=foto HTTP/1.1\r\nHost: x\r\n{}Content-Type: multipart/form-data; boundary={}\r\nContent-Length: {}\r\n\r\n",
        auth, boundary, payload.len());
    let (code, _, _) = http(18765, &req, &payload);
    assert_eq!(code, 200);
    assert_eq!(std::fs::read(root.join("foto/baru.txt")).unwrap(), b"isi upload");

    // search
    let (code, _, body) = http(18765, &format!("GET /api/search?root=0&q=video HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 200);
    assert!(String::from_utf8_lossy(&body).contains("video.mp4"));

    // MIME H.265 terdeteksi dari isi MP4, Range tetap jalan
    let (code, head, _) = http(18765, &format!("GET /file?root=0&path=hevc.mp4 HTTP/1.1\r\nHost: x\r\n{}Range: bytes=0-99\r\n\r\n", auth), b"");
    assert_eq!(code, 206);
    assert!(head.contains("video/mp4; codecs=\"hvc1\""), "head: {}", head);

    // ZIP pilihan campuran file+folder, duplikat & anak folder tidak dobel
    let form = "root=0&paths=%5B%22foto%22%2C%22foto%2Fa.jpg%22%2C%22video.mp4%22%2C%22video.mp4%22%5D";
    let req = format!("POST /zip-selected HTTP/1.1\r\nHost: x\r\n{}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n", auth, form.len());
    let (code, _, body) = http(18765, &req, form.as_bytes());
    assert_eq!(code, 200);
    assert_eq!(&body[0..4], b"PK\x03\x04");
    let ztext = String::from_utf8_lossy(&body);
    assert_eq!(ztext.matches("foto/a.jpg").count(), 2, "local+central saja"); // 1 entri = 2 penyebutan
    assert_eq!(ztext.matches("video.mp4").count(), 2);
    std::fs::write(base.join("pilihan.zip"), &body).unwrap();

    // traversal di pilihan ditolak
    let form = "root=0&paths=%5B%22..%2Frahasia.txt%22%5D";
    let req = format!("POST /zip-selected HTTP/1.1\r\nHost: x\r\n{}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n", auth, form.len());
    let (code, _, body) = http(18765, &req, form.as_bytes());
    assert_ne!(code, 200);
    assert!(!String::from_utf8_lossy(&body).contains("jangan bocor"));

    // poster: wajib login, hanya video, traversal ditolak.
    // Di non-Windows ekstraksi shell tidak ada -> 404 bersih;
    // di Windows endpoint ini mengembalikan BMP cover.
    let (code, _, _) = http(18765, "GET /poster?root=0&path=hevc.mp4 HTTP/1.1\r\nHost: x\r\n\r\n", b"");
    assert_eq!(code, 401);
    // thumbnail foto biasa kini dilayani /poster (JPEG kecil di
    // Windows, 404 bersih di non-Windows), bukan file asli multi-MB
    let (code, head, body) = http(18765, &format!("GET /poster?root=0&path=foto/a.jpg HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert!(code == 404 || (code == 200 && head.contains("image/jpeg")
        && &body[0..2] == [0xFF, 0xD8]), "poster jpg -> {}", code);
    let (code, _, _) = http(18765, &format!("GET /poster?root=0&path=..%2Frahasia.txt HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 403);
    let (code, head, body) = http(18765, &format!("GET /poster?root=0&path=hevc.mp4 HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert!(code == 404 || (code == 200 && head.contains("image/bmp") && &body[0..2] == b"BM"));

    // HEIC: terdaftar sebagai foto, download = byte asli persis,
    // MIME image/heic. Preview/thumbnail wajib login, hanya HEIF,
    // traversal ditolak; non-Windows -> 404 bersih, Windows -> JPEG.
    let (code, _, body) = http(18765, &format!("GET /api/list?root=0&path=foto HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 200);
    assert!(String::from_utf8_lossy(&body).contains("IMG_0975.HEIC"));
    let (code, head, body) = http(18765, &format!("GET /file?root=0&path=foto/IMG_0975.HEIC&download=1 HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 200);
    assert!(head.contains("image/heic"), "head: {}", head);
    assert!(head.contains("attachment"));
    assert_eq!(body, heic_bytes, "download HEIC harus byte asli");
    let (code, _, _) = http(18765, "GET /preview?root=0&path=foto/IMG_0975.HEIC HTTP/1.1\r\nHost: x\r\n\r\n", b"");
    assert_eq!(code, 401);
    let (code, _, _) = http(18765, "GET /poster?root=0&path=foto/IMG_0975.HEIC HTTP/1.1\r\nHost: x\r\n\r\n", b"");
    assert_eq!(code, 401);
    let (code, _, _) = http(18765, &format!("GET /preview?root=0&path=foto/a.jpg HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 415);
    let (code, _, body) = http(18765, &format!("GET /preview?root=0&path=..%2Frahasia.txt HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 403);
    assert!(!String::from_utf8_lossy(&body).contains("jangan bocor"));
    for ep in ["/preview", "/poster"] {
        let (code, head, body) = http(18765, &format!("GET {}?root=0&path=foto/IMG_0975.HEIC HTTP/1.1\r\nHost: x\r\n{}\r\n", ep, auth), b"");
        assert!(code == 404 || (code == 200 && head.contains("image/jpeg")
            && &body[0..2] == [0xFF, 0xD8]), "{} -> {}", ep, code);
    }
    // HEIC ikut ZIP pilihan tanpa diubah
    let form = "root=0&paths=%5B%22foto%2FIMG_0975.HEIC%22%5D";
    let req = format!("POST /zip-selected HTTP/1.1\r\nHost: x\r\n{}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n", auth, form.len());
    let (code, _, body) = http(18765, &req, form.as_bytes());
    assert_eq!(code, 200);
    assert!(body.windows(heic_bytes.len()).any(|w| w == heic_bytes.as_slice()));

    // folder besar: list API mengembalikan semua 582 item cepat,
    // pagination render ada di web (PAGE=100 di atas)
    let (code, _, body) = http(18765, &format!("GET /api/list?root=0&path=besar HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 200);
    assert_eq!(String::from_utf8_lossy(&body).matches("\"name\":\"IMG_").count(), 582);

    // keep-alive: dua GET dalam satu koneksi, respons pertama
    // berheader Connection: keep-alive dan request kedua dijawab
    {
        let mut s = TcpStream::connect(("127.0.0.1", 18765)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let read_resp = |s: &mut TcpStream| -> (u16, String) {
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let head_end;
            loop {
                let n = s.read(&mut chunk).unwrap();
                assert!(n > 0, "koneksi ditutup sebelum header lengkap");
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    head_end = pos + 4;
                    break;
                }
            }
            let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
            let len: usize = head.lines()
                .find(|l| l.to_lowercase().starts_with("content-length"))
                .unwrap().split(':').nth(1).unwrap().trim().parse().unwrap();
            let mut got = buf.len() - head_end;
            while got < len {
                let n = s.read(&mut chunk).unwrap();
                assert!(n > 0, "koneksi ditutup sebelum body lengkap");
                got += n;
            }
            (head.split_whitespace().nth(1).unwrap().parse().unwrap(), head)
        };
        s.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let (code, head) = read_resp(&mut s);
        assert_eq!(code, 200);
        assert!(head.to_lowercase().contains("connection: keep-alive"), "head: {}", head);
        s.write_all(format!("GET /api/info HTTP/1.1\r\nHost: x\r\n{}Connection: close\r\n\r\n", auth).as_bytes()).unwrap();
        let (code, _) = read_resp(&mut s);
        assert_eq!(code, 200);
    }

    // info mode rumah: bukan publik, tanpa tenggat
    let (code, _, body) = http(18765, &format!("GET /api/info HTTP/1.1\r\nHost: x\r\n{}\r\n", auth), b"");
    assert_eq!(code, 200);
    let info = String::from_utf8_lossy(&body);
    assert!(info.contains("\"public\":false"), "info: {}", info);
    assert!(info.contains("\"expires_in\":null"), "info: {}", info);

    // rate-limit login: 5 PIN salah beruntun mengunci IP ini,
    // PIN benar pun ditolak 429 selama masa kunci
    for _ in 0..5 {
        let (code, _, _) = http(18765, "POST /login HTTP/1.1\r\nHost: x\r\nContent-Length: 10\r\n\r\n", b"pin=000000");
        assert_eq!(code, 401);
    }
    let (code, head, body) = http(18765, "POST /login HTTP/1.1\r\nHost: x\r\nContent-Length: 10\r\n\r\n", b"pin=123456");
    assert_eq!(code, 429, "PIN benar saat terkunci harus 429");
    assert!(head.to_lowercase().contains("retry-after"), "head: {}", head);
    assert!(String::from_utf8_lossy(&body).contains("Too many incorrect PIN attempts"));

    let _ = std::fs::remove_dir_all(&base);
}
