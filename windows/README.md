<p align="center"><img src="assets/logo.png" alt="Aether Transfer logo" width="128" height="128"></p>

# Aether Transfer 0.2.2

A self-built LAN file server with no pro features, no account, and
no external service. One Windows PC serves folders on your network;
any other device opens them in a browser after entering a PIN.
Wired Ethernet on the server side is fastest, but Wi-Fi works too.

## Getting started

1. On the server PC, run `aether-transfer-0.2.2-setup.exe` and install
   (per-user, no admin required). Open Aether Transfer.
2. A mode picker appears first: **Home Mode** or **Public Mode**.
   Your last mode is marked and remembered. Auto-start at sign-in
   skips the picker and starts the last mode directly, so an
   unattended server keeps working.
3. Home Mode: add the photo/video folders to share (more than one
   is fine, a whole drive is fine). Press **Start Server**. The app
   shows the network address (wired first), for example
   `http://192.168.1.10`, plus the 6-digit PIN. On port 80 no
   port needs to be typed in the browser. The status
   panel shows mode, server state, address, PIN, and the real
   Windows Firewall status (Allowed with profiles, Not allowed,
   or Unknown, read from the actual firewall rule). The Allow
   button appears only when the rule is missing.
4. On the other device, open the address in a browser (installing this app
   there is optional) and enter the PIN.
5. View photos, play video with streaming and seeking, download a
   single file, a multi-selection, or a whole folder as ZIP.
   Search, sort by name/newest/oldest/largest/type, list and grid
   views are included.
6. Web navigation lives in a fixed top dock that stays on
   screen while the file list scrolls under it: Back/Forward/Up/Home, quick buttons per shared
   drive, clickable breadcrumbs, pinned favorite folders, and in
   list view the column header (select-all, Name, Size, Modified)
   as the dock's bottom row, aligned with the table columns
   (stored only in the browser). Shortcuts:
   Alt+Left back, Alt+Right forward, Alt+Up up, / search,
   Ctrl+A select all, Esc close preview / clear selection.
7. Multi-select in list and grid: checkboxes, Ctrl+click,
   Shift+click range, Ctrl+A or Select all, Esc to clear.
   Download selected saves a mixed file+folder selection as one
   ZIP without duplicates.
8. H.265/HEVC video: the server sends the correct MIME type
   (MP4/MOV with an hvc1 codec hint when detected, MKV as
   x-matroska) and Range streaming. The browser tries native
   playback; H.265 decoding depends on Brave and the Windows
   codecs on the client device. If it cannot play, the page says so and
   offers Download. No transcoding on the server, no bundled codec.
   Browsers often reject the MKV container even with H.265 inside.
9. HEIC/HEIF photos display as photos: grid thumbnails and click
   previews are decoded on the server through Windows Imaging Component
   (using the installed Windows HEIF/HEVC extensions), scaled,
   EXIF orientation applied, and sent to the browser as JPEG,
   preview up to 2048x2048, lazy-loaded, 16 MB memory cache.
   Windows shell thumbnails are the fallback. At most 2 extractions
   run at once through a queue; click previews go first. Download
   and ZIP always deliver the original HEIC/HEIF bytes, unchanged.
   If every path fails, an honest HEIC placeholder with a Download
   button appears, and the failure stage + HRESULT are logged to
   `%APPDATA%\AetherTransfer\aether-transfer.log` (no file names,
   PIN, or content).
10. Video covers in grid and preview come from Windows shell
    thumbnails on the server (embedded cover or first frame),
    lazy-loaded, small in-memory cache, no FFmpeg. If Windows
    cannot make a cover, a clean video placeholder appears.
11. The web UI and desktop app share the web-profile identity:
    cosmic black, orange/blue accents, mono uppercase labels,
    pixel orbit/planet motif, dark panels, uniform components,
    clear empty/error/selection states. No heavy internet fonts
    or animation; prefers-reduced-motion is respected. Sort and
    list/grid choices are remembered by the browser.
12. Large folders (hundreds of items) render 100 at a time with
    Load more / automatic scrolling and a showing X of Y status.
    Grid thumbnails for regular photos, HEIC, and video covers
    are small server-made images, loaded only near the screen,
    at most 6 at once in the browser and 2 extractions on the
    server; multi-MB originals are never pulled just for the
    grid. HTTP keep-alive reuses connections. Fast navigation
    cancels the previous folder request; Loading always resolves
    or shows an error with Try again. Multi-selection survives
    across rendered pages; Select all selects everything in the
    folder/search, including items not shown yet. Folders use a
    clean SVG folder icon, never a text badge and never a cover
    request, to stay light. List view shows small 56x40
    thumbnails/covers for photo (including HEIC) and video files
    through the same lazy queue/cache as grid, in fixed boxes so
    rows never shift.
13. **Public Mode** is for shared networks (coffee shop Wi-Fi /
    MikroTik) to transfer files with a friend: only one dedicated
    public folder is shared (default
    `Documents\Aether Transfer Public`, selectable, never a drive
    root, home drives D:/E: are not included), read-only is
    forced (upload off), a fresh random PIN is created on every
    public start and never saved, the server stops itself after
    15/30/60 minutes (folder and timer choices are saved, the
    countdown is shown in the app), sessions are dropped on stop
    or mode switch, and login is rate-limited: 5 incorrect PINs
    in a row from one address lock further attempts for
    30 seconds, doubling up to 5 minutes. The app menu is grouped
    as status, folder, server, access address, then client access.

## Security and honest limits

- The installer is not signed with a paid code-signing certificate, so
  Windows SmartScreen may warn on first run. Only download it from the
  official Releases page.

- Home Mode is for your home LAN only. Public Mode is for a shared
  LAN such as a coffee shop. Neither uses the internet or any
  third-party service. On a public network the connection is plain
  HTTP, not HTTPS: the PIN and files could in theory be
  intercepted, so do not share sensitive files. MikroTik/hotspot
  client isolation may block peers from opening the address; that
  is the network's rule.
- A 6-digit PIN is required for all file access.
- Read-only by default. Upload from client devices only when
  checked in Home Mode; forced off in Public Mode. There is no
  delete feature.
- Paths outside the shared folders are rejected, including `..`
  and symlinks that escape the folder.
- Large files are streamed, never loaded into RAM. Video supports
  HTTP Range seeking. Folder ZIP uses the store method (no
  compression) for speed; photos and video are already compressed.
- Speed is limited by your network and disks, not the app. Wired 1 Gbps Ethernet on the server side is fastest.
- Optional auto-start at Windows sign-in (server starts, app
  window opens, last mode, picker skipped).
- Do not port-forward this port to the internet.

## Uninstall

Settings > Apps > Aether Transfer > Uninstall. Settings in
`%APPDATA%\AetherTransfer` and shared files are not touched.

Conceived, designed, and directed by Imanuel. Developed with AI assistance, tested on real hardware.

- Quick drive buttons show free space per drive. The app is
  about 3 MB with small settings in %APPDATA% and no file copies.
