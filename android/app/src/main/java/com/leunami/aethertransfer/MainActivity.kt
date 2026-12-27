package com.leunami.aethertransfer

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import kotlin.random.Random

private val Ink = Color(0xFF0E0E0D)
private val Paper = Color(0xFFF2F0EA)
private val Muted = Color(0xFF9A978E)
private val Line = Color(0xFF2A2A27)
private val Accent = Color(0xFFFF3B12)
private val Blue = Color(0xFF4D7CFE)
private val Panel = Color(0xFF171714)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { App() }
    }
}

private class Prefs(context: Context) {
    private val p = context.getSharedPreferences("aether_transfer", Context.MODE_PRIVATE)
    var homeTree: String?
        get() = p.getString("home_tree", null)
        set(v) { p.edit().putString("home_tree", v).apply() }
    var publicTree: String?
        get() = p.getString("public_tree", null)
        set(v) { p.edit().putString("public_tree", v).apply() }
    var homePin: String
        get() = p.getString("home_pin", null) ?: randomPin().also { homePin = it }
        set(v) { p.edit().putString("home_pin", v).apply() }
    var upload: Boolean
        get() = p.getBoolean("upload", false)
        set(v) { p.edit().putBoolean("upload", v).apply() }
    var minutes: Int
        get() = p.getInt("minutes", 30)
        set(v) { p.edit().putInt("minutes", v).apply() }
    var useHotspot: Boolean
        get() = p.getBoolean("use_hotspot", true)
        set(v) { p.edit().putBoolean("use_hotspot", v).apply() }
    var gallerySource: Boolean
        get() = p.getBoolean("gallery_source", false)
        set(v) { p.edit().putBoolean("gallery_source", v).apply() }
    var homeAlbum: String?
        get() = p.getString("home_album", null)
        set(v) { p.edit().putString("home_album", v).apply() }
    var publicAlbum: String?
        get() = p.getString("public_album", null)
        set(v) { p.edit().putString("public_album", v).apply() }
}

private fun randomPin(): String = Random.nextInt(0, 1_000_000).toString().padStart(6, '0')

@Composable
private fun App() {
    val context = LocalContext.current
    val prefs = remember { Prefs(context) }
    var publicMode by remember { mutableStateOf(false) }
    var showAbout by remember { mutableStateOf(false) }
    BackHandler(enabled = showAbout) { showAbout = false }
    var homeTree by remember { mutableStateOf(prefs.homeTree) }
    var publicTree by remember { mutableStateOf(prefs.publicTree) }
    var homePin by remember { mutableStateOf(prefs.homePin) }
    var upload by remember { mutableStateOf(prefs.upload) }
    var minutes by remember { mutableStateOf(prefs.minutes) }
    var useHotspot by remember { mutableStateOf(prefs.useHotspot) }
    var pendingStart by remember { mutableStateOf(false) }
    var gallerySource by remember { mutableStateOf(prefs.gallerySource) }
    var moveMode by remember { mutableStateOf(false) }
    var publicMove by remember { mutableStateOf(false) }
    var albums by remember { mutableStateOf<List<Album>>(emptyList()) }
    var homeAlbum by remember { mutableStateOf(prefs.homeAlbum) }
    var publicAlbum by remember { mutableStateOf(prefs.publicAlbum) }
    fun refreshAlbums() { albums = MediaBridge.albums(context) }
    val mediaPermLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()) { refreshAlbums() }

    fun persistTree(uri: Uri) {
        try {
            context.contentResolver.takePersistableUriPermission(uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        } catch (_: Exception) {
            try {
                context.contentResolver.takePersistableUriPermission(uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION)
            } catch (_: Exception) { }
        }
    }
    val homePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) { persistTree(uri); homeTree = uri.toString(); prefs.homeTree = homeTree }
    }
    val publicPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) { persistTree(uri); publicTree = uri.toString(); prefs.publicTree = publicTree }
    }

    fun doStart() {
        val pin = if (publicMode) randomPin() else homePin
        if (gallerySource) {
            val raw = if (publicMode) publicAlbum else homeAlbum
            val album = raw?.split("|", limit = 2)?.let {
                if (it.size == 2) Album(it[0], it[1], 0) else null }
            if (album == null) {
                ServerState.message = if (publicMode)
                    "Choose one gallery album first. The whole gallery is never shared by default."
                else "Choose a gallery album first."
                return
            }
            TransferService.start(context, null, publicMode, false, pin, minutes, useHotspot, album,
                move = if (publicMode) publicMove else moveMode)
            return
        }
        val tree = (if (publicMode) publicTree else homeTree)?.let { Uri.parse(it) }
        if (tree == null) {
            ServerState.message = if (publicMode)
                "Choose one public folder first. Whole storage is never shared."
            else "Choose a shared folder first."
            return
        }
        TransferService.start(context, tree, publicMode, upload, pin, minutes, useHotspot,
            move = if (publicMode) publicMove else moveMode)
    }

    val permLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()) { _ ->
        if (pendingStart) { pendingStart = false; doStart() }
    }
    fun startWithPermissions() {
        val needed = ArrayList<String>()
        if (Build.VERSION.SDK_INT >= 33) {
            if (ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) needed.add(Manifest.permission.POST_NOTIFICATIONS)
            if (useHotspot && ContextCompat.checkSelfPermission(context,
                    Manifest.permission.NEARBY_WIFI_DEVICES) != PackageManager.PERMISSION_GRANTED)
                needed.add(Manifest.permission.NEARBY_WIFI_DEVICES)
        }
        if (useHotspot && Build.VERSION.SDK_INT < 33 &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_FINE_LOCATION)
            != PackageManager.PERMISSION_GRANTED) needed.add(Manifest.permission.ACCESS_FINE_LOCATION)
        if (needed.isEmpty()) doStart()
        else { pendingStart = true; permLauncher.launch(needed.toTypedArray()) }
    }

    MaterialTheme(colorScheme = darkColorScheme(
        background = Ink, surface = Panel, primary = Accent, onBackground = Paper,
        onSurface = Paper, secondary = Blue)) {
        Column(Modifier.fillMaxSize().background(Ink)
            .windowInsetsPadding(WindowInsets.statusBars)) {
        if (showAbout) {
            AboutScreen(Modifier.weight(1f))
        } else {
        Column(Modifier.weight(1f)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Image(painterResource(R.drawable.logo), contentDescription = "Aether Transfer logo",
                    modifier = Modifier.size(44.dp))
                Spacer(Modifier.width(12.dp))
                Column {
                    Text("AETHER TRANSFER", fontSize = 20.sp, maxLines = 1, fontWeight = FontWeight.Bold,
                        color = Paper, fontFamily = FontFamily.Monospace)
                    Text("ANDROID SERVER · HOME / PUBLIC", fontSize = 10.sp, maxLines = 1,
                        color = Muted, fontFamily = FontFamily.Monospace)
                }
            }
            Spacer(Modifier.height(18.dp))
            Text("Which network are you on?", fontSize = 23.sp, lineHeight = 27.sp, fontWeight = FontWeight.Bold, color = Paper)
            Text("This phone serves the folder. The other device only needs a browser.",
                color = Muted, fontSize = 13.sp, lineHeight = 18.sp)
            Spacer(Modifier.height(14.dp))

            Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                ModeCard(Modifier.weight(1f), "HOME MODE", Accent, !publicMode,
                    "Your own network.\n• Your folder\n• Fixed PIN\n• Upload optional") {
                    if (!ServerState.running) publicMode = false
                }
                ModeCard(Modifier.weight(1f), "PUBLIC MODE", Blue, publicMode,
                    "Shared Wi-Fi.\n• One folder only\n• Read-only\n• Fresh PIN + timer") {
                    if (!ServerState.running) publicMode = true
                }
            }
            Spacer(Modifier.height(16.dp))

            PanelCard("01 · CONNECTION") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(if (useHotspot) "Phone hotspot (recommended)" else "Wi-Fi LAN",
                            color = Paper, fontWeight = FontWeight.Bold)
                        Text(if (useHotspot)
                            "This phone creates a local-only hotspot with no internet sharing. " +
                            "The other device joins it, then opens the address. No collisions, never mobile data."
                        else
                            "Both devices must already be on the same Wi-Fi. " +
                            "Aether Transfer never serves over mobile data.",
                            color = Muted, fontSize = 13.sp)
                    }
                    Switch(checked = useHotspot, enabled = !ServerState.running, colors = switchColors(),
                        onCheckedChange = { useHotspot = it; prefs.useHotspot = it })
                }
                Text(if (useHotspot) "HOTSPOT" else "WI-FI LAN", color = if (useHotspot) Accent else Blue,
                    fontFamily = FontFamily.Monospace, fontSize = 11.sp)
            }
            Spacer(Modifier.height(12.dp))

            PanelCard("02 · SOURCE") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(shape = RectangleShape, colors = chipColors(), selected = !gallerySource, enabled = !ServerState.running,
                        onClick = { gallerySource = false; prefs.gallerySource = false },
                        label = { Text("FOLDER", fontFamily = FontFamily.Monospace) })
                    FilterChip(shape = RectangleShape, colors = chipColors(), selected = gallerySource, enabled = !ServerState.running,
                        onClick = {
                            gallerySource = true; prefs.gallerySource = true
                            val perms = if (Build.VERSION.SDK_INT >= 33)
                                arrayOf(Manifest.permission.READ_MEDIA_IMAGES,
                                    Manifest.permission.READ_MEDIA_VIDEO)
                            else arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
                            if (perms.any { ContextCompat.checkSelfPermission(context, it) !=
                                    PackageManager.PERMISSION_GRANTED })
                                mediaPermLauncher.launch(perms)
                            else refreshAlbums()
                        },
                        label = { Text("GALLERY", fontFamily = FontFamily.Monospace) })
                }
                Spacer(Modifier.height(10.dp))
                if (!gallerySource) {
                    val tree = if (publicMode) publicTree else homeTree
                    Text(tree?.let { Uri.parse(it).lastPathSegment ?: it } ?: "No folder chosen",
                        color = Paper, fontSize = 14.sp)
                    Spacer(Modifier.height(10.dp))
                    Button(shape = RectangleShape, onClick = {
                        if (publicMode) publicPicker.launch(null) else homePicker.launch(null)
                    }, enabled = !ServerState.running,
                        colors = ButtonDefaults.buttonColors(containerColor = if (publicMode) Blue else Accent)) {
                        Text(if (publicMode) "CHOOSE PUBLIC FOLDER" else "CHOOSE FOLDER",
                            fontFamily = FontFamily.Monospace)
                    }
                } else {
                    val chosen = if (publicMode) publicAlbum else homeAlbum
                    Text(chosen?.substringAfter("|")?.let { "Album: $it" }
                        ?: "No album chosen. Only the album you pick is shared.",
                        color = Paper, fontSize = 14.sp)
                    Spacer(Modifier.height(8.dp))
                    if (albums.isEmpty()) {
                        OutlinedButton(shape = RectangleShape, onClick = { refreshAlbums() }) { Text("LOAD ALBUMS") }
                        Text("Camera, Screenshots, Downloads and other albums appear here " +
                            "after media permission is allowed.",
                            color = Muted, fontSize = 13.sp)
                    }
                    albums.take(30).forEach { album ->
                        val key = "${album.id}|${album.name}"
                        Row(Modifier.fillMaxWidth().clickable(enabled = !ServerState.running) {
                            if (publicMode) { publicAlbum = key; prefs.publicAlbum = key }
                            else { homeAlbum = key; prefs.homeAlbum = key }
                        }.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                            RadioButton(selected = chosen == key, onClick = null)
                            Column(Modifier.weight(1f)) {
                                Text(album.name, color = Paper, fontWeight = FontWeight.Bold)
                                Text("${album.count} photos / videos", color = Muted, fontSize = 12.sp)
                            }
                        }
                    }
                    Text("Gallery is read-only. Originals download unchanged; " +
                        "select many in the web grid and they download one by one.",
                        color = Muted, fontSize = 12.sp)
                }
            }
            Spacer(Modifier.height(12.dp))

            PanelCard("03 · ACCESS") {
                if (publicMode) {
                    Text("A fresh random PIN is generated every time Public Mode starts.",
                        color = Muted, fontSize = 13.sp)
                    Spacer(Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(15, 30, 60).forEach { m ->
                            FilterChip(shape = RectangleShape, colors = chipColors(), selected = minutes == m, enabled = !ServerState.running,
                                onClick = { minutes = m; prefs.minutes = m },
                                label = { Text("$m MIN", fontFamily = FontFamily.Monospace) })
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    Text("Warning: HTTP is not HTTPS. Do not share sensitive files. " +
                        "The server stops itself when the timer ends.",
                        color = Accent, fontSize = 13.sp)
                } else {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("PIN", color = Muted, fontFamily = FontFamily.Monospace, fontSize = 11.sp)
                            Text(homePin, color = Paper, fontSize = 30.sp,
                                fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
                        }
                        OutlinedButton(shape = RectangleShape, onClick = {
                            homePin = randomPin(); prefs.homePin = homePin
                        }, enabled = !ServerState.running) { Text("NEW PIN") }
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("Allow upload", color = Paper, fontWeight = FontWeight.Bold)
                            Text("Off by default (read-only).", color = Muted, fontSize = 13.sp)
                        }
                        Switch(checked = upload, enabled = !ServerState.running, colors = switchColors(),
                            onCheckedChange = { upload = it; prefs.upload = it })
                    }
                }
                Text("Android cannot use port 80 without root, so the address includes :8765.",
                    color = Muted, fontSize = 12.sp)
            }
            Spacer(Modifier.height(12.dp))
            PanelCard("04 · COPY OR MOVE") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(shape = RectangleShape, colors = chipColors(), selected = !(if (publicMode) publicMove else moveMode),
                        enabled = !ServerState.running,
                        onClick = { if (publicMode) publicMove = false else moveMode = false },
                        label = { Text("COPY", fontFamily = FontFamily.Monospace) })
                    FilterChip(shape = RectangleShape, colors = chipColors(), selected = if (publicMode) publicMove else moveMode,
                        enabled = !ServerState.running,
                        onClick = { if (publicMode) publicMove = true else moveMode = true },
                        label = { Text("MOVE", fontFamily = FontFamily.Monospace) })
                }
                Spacer(Modifier.height(8.dp))
                Text(if (if (publicMode) publicMove else moveMode)
                    "MOVE: each file is removed from this phone only after the other " +
                    "device confirms its download finished. Failed or cancelled files stay. " +
                    "Gallery items need your delete consent here in the app."
                else "COPY: originals stay on this phone. Nothing is deleted.",
                    color = if (if (publicMode) publicMove else moveMode) Accent else Muted,
                    fontSize = 13.sp)
                if (publicMode) Text(
                    "Public Mode is read-only by default. Move stays off unless you " +
                    "explicitly enable it above.", color = Muted, fontSize = 12.sp)
                if (PendingGalleryDelete.uris.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    Text("${PendingGalleryDelete.uris.size} gallery item(s) transferred and " +
                        "waiting for your delete consent.", color = Accent, fontSize = 13.sp)
                    val trashLauncher = rememberLauncherForActivityResult(
                        ActivityResultContracts.StartIntentSenderForResult()) {
                        PendingGalleryDelete.clear()
                    }
                    Button(shape = RectangleShape, onClick = {
                        if (Build.VERSION.SDK_INT >= 30) {
                            val pi = android.provider.MediaStore.createTrashRequest(
                                context.contentResolver, PendingGalleryDelete.uris, true)
                            trashLauncher.launch(androidx.activity.result.IntentSenderRequest
                                .Builder(pi.intentSender).build())
                        } else PendingGalleryDelete.clear()
                    }) { Text("REVIEW DELETE CONSENT") }
                }
            }
            Spacer(Modifier.height(16.dp))

            if (ServerState.running || ServerState.starting) {
                PanelCard("STATUS · ${if (ServerState.running) "RUNNING" else "STARTING"}") {
                    if (ServerState.ssid.isNotEmpty()) {
                        Stat("HOTSPOT SSID", ServerState.ssid)
                        Stat("HOTSPOT PASSWORD", ServerState.hotspotPassword)
                    }
                    if (ServerState.address.isNotEmpty()) Stat("ADDRESS", ServerState.address)
                    Stat("PIN", ServerState.pin)
                    Stat("MODE", (if (ServerState.publicMode) "PUBLIC" else "HOME") +
                        " · " + if (ServerState.netMode == NetMode.HOTSPOT) "HOTSPOT" else "WI-FI LAN")
                    if (ServerState.deadlineMs > 0) {
                        val left = ((ServerState.deadlineMs - System.currentTimeMillis()) / 60000)
                            .coerceAtLeast(0)
                        Stat("AUTO-STOP IN", "~$left min")
                    }
                }
                Spacer(Modifier.height(12.dp))
                Button(shape = RectangleShape, onClick = { TransferService.stop(context) },
                    modifier = Modifier.fillMaxWidth().height(54.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = Accent)) {
                    Text("STOP SERVER", fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
                }
            } else {
                Button(shape = RectangleShape, onClick = { startWithPermissions() },
                    modifier = Modifier.fillMaxWidth().height(54.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (publicMode) Blue else Accent)) {
                    Text(if (useHotspot) "START HOTSPOT SERVER" else "START WI-FI SERVER",
                        fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
                }
            }
            if (ServerState.message.isNotEmpty()) {
                Spacer(Modifier.height(12.dp))
                Text(ServerState.message, color = Muted, fontSize = 14.sp)
            }
            Spacer(Modifier.height(24.dp))
        }
        }
        BottomDock(showAbout = showAbout, onSelect = { showAbout = it })
        }
    }
}

@Composable
private fun BottomDock(showAbout: Boolean, onSelect: (Boolean) -> Unit) {
    Column(Modifier.fillMaxWidth().background(Panel)
        .windowInsetsPadding(WindowInsets.navigationBars)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(Line))
        Row(Modifier.fillMaxWidth().height(60.dp)) {
            DockItem(Modifier.weight(1f), "TRANSFER", false, !showAbout) { onSelect(false) }
            Box(Modifier.width(1.dp).fillMaxHeight().background(Line))
            DockItem(Modifier.weight(1f), "ABOUT", true, showAbout) { onSelect(true) }
        }
    }
}

@Composable
private fun DockItem(modifier: Modifier, label: String, about: Boolean,
                     selected: Boolean, onClick: () -> Unit) {
    Column(modifier.fillMaxHeight()
        .background(if (selected) Color(0xFF1F1F1B) else Panel)
        .clickable { onClick() },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center) {
        Box(Modifier.width(28.dp).height(3.dp)
            .background(if (selected) Accent else Color.Transparent))
        Spacer(Modifier.height(5.dp))
        PixelDockIcon(about = about, selected = selected)
        Text(label, color = if (selected) Paper else Muted, fontSize = 11.sp,
            fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, maxLines = 1)
    }
}

@Composable
private fun PixelDockIcon(about: Boolean, selected: Boolean) {
    val main = if (selected) Paper else Muted
    Canvas(Modifier.size(20.dp)) {
        val u = size.width / 8f
        fun px(x: Int, y: Int, c: Color) =
            drawRect(c, Offset(x * u, y * u), Size(u, u))
        if (about) {
            px(3, 0, if (selected) Accent else Muted); px(4, 0, if (selected) Accent else Muted)
            for (y in 2..6) { px(3, y, main); px(4, y, main) }
            px(2, 6, main); px(5, 6, main)
        } else {
            // two pixel arrows: orange right, blue left
            val right = if (selected) Accent else Muted
            val left = if (selected) Blue else Muted
            for (x in 0..5) { px(x, 1, right); px(x, 2, right) }
            px(6, 0, right); px(6, 1, right); px(6, 2, right); px(6, 3, right); px(7, 1, right); px(7, 2, right)
            for (x in 2..7) { px(x, 5, left); px(x, 6, left) }
            px(1, 4, left); px(1, 5, left); px(1, 6, left); px(1, 7, left); px(0, 5, left); px(0, 6, left)
        }
    }
}

@Composable
private fun AboutScreen(modifier: Modifier = Modifier) {
    val rustInfo = remember {
        try { "rustCore=true · ${RustCore.nativeVersion()}" }
        catch (t: Throwable) { "rustCore=false · ${t.message}" }
    }
    Column(modifier.fillMaxWidth()
        .verticalScroll(rememberScrollState())
        .padding(horizontal = 16.dp, vertical = 14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Image(painterResource(R.drawable.logo), contentDescription = "Aether Transfer logo",
                modifier = Modifier.size(44.dp))
            Spacer(Modifier.width(12.dp))
            Column {
                Text("ABOUT", fontSize = 20.sp, maxLines = 1, fontWeight = FontWeight.Bold,
                    color = Paper, fontFamily = FontFamily.Monospace)
                Text("AETHER TRANSFER · ANDROID", fontSize = 10.sp, maxLines = 1,
                    color = Muted, fontFamily = FontFamily.Monospace)
            }
        }
        Spacer(Modifier.height(20.dp))
        Column(Modifier.fillMaxWidth().background(Panel).border(1.dp, Line)
            .padding(18.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Image(painterResource(R.drawable.logo), contentDescription = "Aether Transfer logo",
                modifier = Modifier.size(96.dp))
            Spacer(Modifier.height(12.dp))
            Text("AETHER TRANSFER", color = Paper, fontSize = 19.sp, maxLines = 1,
                fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(6.dp))
            Text("VERSION 0.1.2 · ANDROID SERVER", color = Accent, fontSize = 11.sp,
                fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(12.dp))
            Text("This phone serves one folder or gallery album you choose. " +
                "The other device only needs a browser. No account, no Pro features, " +
                "no root required.",
                color = Muted, fontSize = 13.sp, lineHeight = 19.sp)
        }
        Spacer(Modifier.height(12.dp))
        PanelCard("CREDIT") {
            Text("Conceived, designed, and directed by Imanuel. " +
                "Developed with AI assistance, tested on real hardware.",
                color = Paper, fontSize = 13.sp, lineHeight = 19.sp)
        }
        Spacer(Modifier.height(12.dp))
        PanelCard("ENGINE") {
            Text(rustInfo, color = Paper, fontSize = 13.sp,
                fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(8.dp))
            Text("Server core in native Rust: HTTP, PIN auth, sessions, login " +
                "rate-limit, listing sort, search, Range streaming, ZIP, upload " +
                "parsing, Public Mode timer and Move acknowledgement. Kotlin only " +
                "handles the interface, folder and gallery access, hotspot, " +
                "foreground service and thumbnails.",
                color = Muted, fontSize = 13.sp, lineHeight = 19.sp)
        }
        Spacer(Modifier.height(12.dp))
        PanelCard("HONEST LIMITS") {
            Text("• HTTP, not HTTPS. Do not share sensitive files on networks " +
                "you do not trust.\n" +
                "• Never serves over mobile data. Hotspot or Wi-Fi only; if " +
                "Wi-Fi is lost the server stops.\n" +
                "• Some ROMs block the local-only hotspot; Wi-Fi LAN is the " +
                "labelled fallback.\n" +
                "• Android cannot use port 80 without root, so the address " +
                "includes :8765.\n" +
                "• HEIC preview depends on this phone's decoder; originals " +
                "always download unchanged.\n" +
                "• Move deletes a file only after the other device confirms " +
                "its full size arrived. Very large files can be heavy in the " +
                "receiving browser's memory.",
                color = Muted, fontSize = 13.sp, lineHeight = 20.sp)
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun ModeCard(modifier: Modifier, title: String, color: Color, selected: Boolean,
                     body: String, onClick: () -> Unit) {
    Column(modifier.fillMaxHeight().background(Panel).border(1.dp, if (selected) color else Line)
        .clickable { onClick() }.padding(14.dp)) {
        Text(title, color = Paper, fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.Bold, fontSize = 15.sp, maxLines = 1)
        Text(if (selected) "SELECTED" else " ", color = color, fontFamily = FontFamily.Monospace, fontSize = 10.sp)
        Spacer(Modifier.height(8.dp))
        Text(body, color = Muted, fontSize = 13.sp, lineHeight = 19.sp)
    }
}

@Composable
private fun PanelCard(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().background(Panel).border(1.dp, Line).padding(14.dp)) {
        Text(title, color = Accent, fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.Bold, fontSize = 12.sp)
        Spacer(Modifier.height(10.dp))
        content()
    }
}

@Composable
private fun Stat(label: String, value: String) {
    Text(label, color = Muted, fontFamily = FontFamily.Monospace, fontSize = 11.sp)
    Text(value, color = Paper, fontSize = 20.sp, fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Bold)
    Spacer(Modifier.height(8.dp))
}

@Composable
private fun switchColors() = SwitchDefaults.colors(
    checkedThumbColor = Paper, checkedTrackColor = Accent, checkedBorderColor = Accent,
    uncheckedThumbColor = Muted, uncheckedTrackColor = Panel, uncheckedBorderColor = Line)

@Composable
private fun chipColors() = FilterChipDefaults.filterChipColors(
    selectedContainerColor = Paper, selectedLabelColor = Ink,
    containerColor = Panel, labelColor = Muted)
