# Aether Transfer for Android (Experimental)

![Aether Transfer logo](app/src/main/res/drawable-nodpi/logo.png)

Turn this phone into a local file server. The other device only needs
a browser. Companion to Aether Transfer for Windows.

Conceived, designed, and directed by Imanuel. Developed with AI
assistance, Windows tested on real hardware; this Android build is experimental and not yet proven across devices and ROMs.

## How it works

The bottom dock has two menus: **Transfer** (the server flow) and
**About** (version, credit, engine and honest limits).

1. Pick **Home Mode** or **Public Mode**.
2. Connection: **Phone hotspot** (recommended) creates a local-only
   hotspot with a generated SSID/password and no internet sharing.
   The other device joins it, then opens the address shown in the app.
   Fallback: **Wi-Fi LAN** when both devices are already on the same
   Wi-Fi. Aether Transfer never serves over mobile data; the server
   binds only to the hotspot/Wi-Fi address and stops if Wi-Fi is lost.
3. Source: one **folder** you choose, or one **gallery album**
   (Camera, Screenshots, Downloads, ...). Public Mode shares only the
   one folder/album you explicitly pick, read-only, with a fresh PIN
   and an auto-stop timer.
4. Enter the PIN in the browser. Browse list/grid, search, sort,
   preview photos/videos, select many files (Shift for ranges,
   selection survives pagination) and download originals **one by
   one** in a queue with progress, pause and cancel. ZIP is only for
   folder download.
5. **Copy** keeps originals. **Move** removes each file from this
   phone only after the recipient browser confirms that file's
   download finished; failed or cancelled files stay. Gallery items
   additionally need your delete consent in the app. Public Mode Move
   is off unless you explicitly enable it.

Android cannot use port 80 without root, so the address includes
`:8765`, for example `http://192.168.43.1:8765`.

## Notes

- HTTP, not HTTPS. Do not share sensitive files on networks you do
  not trust. PIN attempts are rate-limited.
- Server core (HTTP, PIN auth, listing sort, search filter, ZIP,
  Range streaming, upload parsing, rate limit, Move acknowledgement)
  is native Rust via JNI. Kotlin handles UI, folder/gallery access,
  hotspot, foreground service and thumbnails. About shows
  `rustCore=true`.
- HEIC preview depends on the phone's platform decoder; when it
  cannot decode, preview is unavailable but the original downloads
  unchanged.
- No account, no Pro features, no root required. Android 8.0+,
  arm64.
