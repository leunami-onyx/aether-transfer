<p align="center"><img src="docs/logo.png" alt="Aether Transfer logo" width="160"></p>

# Aether Transfer

A self-built local file server with no Pro features, no account, and no
external service. One device serves the folders or gallery album you choose;
the other device only needs a browser and the PIN shown in the app.

Conceived, designed, and directed by Imanuel. Developed with AI assistance,
tested on real hardware.

![Aether Transfer for Windows mode picker](docs/screenshot-windows-picker.png)

## Downloads

- **Windows 0.2.2** — `aether-transfer-0.2.2-setup.exe`, a per-user installer
  (no admin required).
- **Android 0.1.2 — EXPERIMENTAL** — `aether-transfer-android-0.1.2-release.apk`.
  The Android build is new and not yet proven across devices and ROMs. Test
  Copy before Move, and try Move with a disposable file first.

## Windows

Home Mode shares the folders or drives you choose on your own network, on
port 80, so the browser address needs no port suffix. Public Mode shares one
dedicated folder only, read-only, with a fresh random PIN every start and an
auto-stop timer. The web UI has a fixed dock, list/grid views, search, sort,
multi-selection, photo and video preview (including HEIC through Windows
Imaging Component), Range streaming, and folder ZIP download.

The installer is not signed with a paid code-signing certificate, so Windows
SmartScreen may warn on first run. That is expected for this release; only
download it from this repository's Releases page.

## Android (Experimental)

The phone creates a local-only hotspot with a generated SSID and password
(no internet sharing, your normal hotspot settings are untouched), or serves
over your existing Wi-Fi LAN. It never serves over mobile data: the server
binds only to the hotspot/Wi-Fi address and stops if Wi-Fi is lost. Share one
folder or one gallery album; Public Mode is read-only with a fresh PIN and
auto-stop timer. Multi-selected originals download one by one in a queue, not
as ZIP. Copy keeps originals. Move removes each file from the phone only
after the recipient browser confirms that file finished downloading; failed
or cancelled files stay, and gallery items need your delete consent in the
app. Android uses port 8765, shown in the full address.

## Security and honest limits

- Plain HTTP, not HTTPS. Use Home Mode on your own network; in Public Mode do
  not share sensitive files, because traffic on a shared network could in
  theory be intercepted. Never port-forward Aether Transfer to the internet.
- A PIN is required for all file access, and PIN attempts are rate-limited.
- Read-only by default. Upload exists only as an explicit Home Mode option on
  Windows; Public Mode forces it off.
- Paths outside the shared folder/album are rejected.
- MikroTik/hotspot client isolation may block devices from reaching each
  other; that is the network's rule.
- Android hotspot creation can be blocked by some ROMs; the Wi-Fi LAN
  fallback is offered with the reason shown. HEIC preview on Android depends
  on the phone's decoder; originals always download unchanged.

## Source

- `windows/` — Rust native Windows app, server, installer and web UI.
- `android/` — Kotlin/Compose UI with a native Rust server core via JNI
  (HTTP, PIN auth, listing, search, ZIP, Range, rate limit, Move
  acknowledgement). A prebuilt arm64 `libaether_transfer.so` is included;
  rebuilding it needs the Rust `aarch64-linux-android` target and Android
  linker stubs or an NDK (see `android/rust/build-android.sh`). Release
  signing uses a private keystore that is not in this repository; without it
  you can still build and sign with your own key.

## License

MIT, see [LICENSE](LICENSE).
