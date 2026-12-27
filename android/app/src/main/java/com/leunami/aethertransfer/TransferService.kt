package com.leunami.aethertransfer

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper

/** Foreground service owning the Rust server. Primary flow is a
 *  local-only hotspot from this phone; fallback is the existing Wi-Fi
 *  LAN. The server binds only to that interface's private IPv4 and
 *  stops (invalidating sessions) if Wi-Fi/hotspot is lost or the
 *  address changes. It never serves over mobile data. */
class TransferService : Service() {
    private var hotspot: Hotspot? = null
    private var boundIp: String = ""
    private var netCallback: ConnectivityManager.NetworkCallback? = null
    private val handler = Handler(Looper.getMainLooper())
    private var deadlineRunnable: Runnable? = null
    private var watchdog: Runnable? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> { stopServer("Server stopped."); stopSelf(); return START_NOT_STICKY }
            ACTION_START -> startServer(intent)
        }
        return START_NOT_STICKY
    }

    private fun startServer(intent: Intent) {
        if (ServerState.running || ServerState.starting) return
        val treeUri = intent.getStringExtra(EXTRA_TREE)?.let { Uri.parse(it) }
        val albumId = intent.getStringExtra(EXTRA_ALBUM_ID)
        val albumName = intent.getStringExtra(EXTRA_ALBUM_NAME) ?: "Gallery"
        val publicMode = intent.getBooleanExtra(EXTRA_PUBLIC, false)
        val upload = intent.getBooleanExtra(EXTRA_UPLOAD, false) && !publicMode &&
            intent.getStringExtra(EXTRA_ALBUM_ID) == null
        val pin = intent.getStringExtra(EXTRA_PIN) ?: ""
        val minutes = intent.getIntExtra(EXTRA_MINUTES, 30)
        val useHotspot = intent.getBooleanExtra(EXTRA_HOTSPOT, true)
        if ((treeUri == null && albumId == null) || pin.length != 6) {
            ServerState.reset("Choose a shared folder or gallery album first."); stopSelf(); return
        }
        ServerState.starting = true
        ServerState.publicMode = publicMode
        ServerState.pin = pin
        ServerState.message = if (useHotspot) "Starting local hotspot..." else "Checking Wi-Fi..."
        startForegroundNotification("Starting Aether Transfer...")
        val bridge: Any
        val rootName: String
        if (albumId != null) {
            bridge = MediaBridge(applicationContext, albumId, albumName)
            rootName = albumName
        } else {
            val fb = FileBridge(applicationContext, treeUri!!)
            bridge = fb; rootName = fb.rootName()
        }
        val deadline = if (publicMode) System.currentTimeMillis() + minutes * 60_000L else 0L

        fun launch(ip: String, mode: NetMode) {
            boundIp = ip
            val ok = try {
                RustCore.nativeStart(bridge, ip, PORT, pin, rootName, publicMode, upload, deadline,
                    intent.getBooleanExtra(EXTRA_MOVE, false))
            } catch (_: Throwable) { false }
            if (!ok) {
                stopServer("Server could not start on $ip:$PORT. The port may be in use.")
                stopSelf(); return
            }
            ServerState.running = true
            ServerState.starting = false
            ServerState.netMode = mode
            ServerState.address = "http://$ip:$PORT"
            ServerState.deadlineMs = deadline
            ServerState.message = when (mode) {
                NetMode.HOTSPOT -> "Hotspot server running. Join the hotspot, then open the address."
                NetMode.WIFI_LAN -> "Wi-Fi LAN server running."
            }
            startForegroundNotification("Serving at ${ServerState.address}")
            watchNetwork(mode)
            if (deadline > 0) {
                deadlineRunnable = Runnable {
                    stopServer("Public Mode ended. Server stopped."); stopSelf()
                }
                handler.postDelayed(deadlineRunnable!!, (deadline - System.currentTimeMillis()).coerceAtLeast(0))
            }
        }

        if (useHotspot) {
            val hs = Hotspot(applicationContext)
            hotspot = hs
            hs.onStopped = {
                if (ServerState.running || ServerState.starting) {
                    stopServer("Hotspot stopped. Server stopped."); stopSelf()
                }
            }
            hs.start(onReady = { info ->
                ServerState.ssid = info.ssid
                ServerState.hotspotPassword = info.password
                // The AP interface address can take a moment to appear.
                var tries = 0
                fun poll() {
                    val ip = NetworkSelect.hotspotAddress()
                    when {
                        ip != null -> launch(ip, NetMode.HOTSPOT)
                        tries++ < 20 -> handler.postDelayed({ poll() }, 500)
                        else -> {
                            stopServer("Hotspot started but its local address was not found. " +
                                "Try Wi-Fi LAN mode instead.")
                            stopSelf()
                        }
                    }
                }
                poll()
            }, onFailed = { msg ->
                // Honest fallback: existing Wi-Fi LAN, clearly labeled.
                val ip = NetworkSelect.wifiAddress(applicationContext)
                if (ip != null) {
                    ServerState.message = "$msg Falling back to Wi-Fi LAN mode."
                    launch(ip, NetMode.WIFI_LAN)
                } else {
                    stopServer("$msg ${NetworkSelect.WIFI_REQUIRED_MESSAGE}")
                    stopSelf()
                }
            })
        } else {
            val ip = NetworkSelect.wifiAddress(applicationContext)
            if (ip == null) {
                stopServer(NetworkSelect.WIFI_REQUIRED_MESSAGE); stopSelf()
            } else launch(ip, NetMode.WIFI_LAN)
        }
    }

    private fun watchNetwork(mode: NetMode) {
        // Watchdog: bound address must stay present on its interface.
        watchdog = object : Runnable {
            override fun run() {
                if (!ServerState.running) return
                val current = when (mode) {
                    NetMode.HOTSPOT -> NetworkSelect.hotspotAddress()
                    NetMode.WIFI_LAN -> NetworkSelect.wifiAddress(applicationContext)
                }
                if (current != boundIp) {
                    stopServer("Wi-Fi changed or disconnected. Server stopped.")
                    stopSelf(); return
                }
                if (!RustCore.nativeRunning()) {
                    stopServer("Server stopped."); stopSelf(); return
                }
                handler.postDelayed(this, 3000)
            }
        }
        handler.postDelayed(watchdog!!, 3000)
        if (mode == NetMode.WIFI_LAN) {
            val cm = getSystemService(ConnectivityManager::class.java)
            val request = NetworkRequest.Builder()
                .addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build()
            val cb = object : ConnectivityManager.NetworkCallback() {
                override fun onLost(network: Network) {
                    handler.post {
                        if (ServerState.running &&
                            NetworkSelect.wifiAddress(applicationContext) != boundIp) {
                            stopServer("Wi-Fi disconnected. Server stopped."); stopSelf()
                        }
                    }
                }
            }
            netCallback = cb
            try { cm?.registerNetworkCallback(request, cb) } catch (_: Exception) { }
        }
    }

    private fun stopServer(msg: String) {
        deadlineRunnable?.let { handler.removeCallbacks(it) }
        watchdog?.let { handler.removeCallbacks(it) }
        netCallback?.let {
            try { getSystemService(ConnectivityManager::class.java)?.unregisterNetworkCallback(it) }
            catch (_: Exception) { }
        }
        netCallback = null
        try { RustCore.nativeStop() } catch (_: Throwable) { } // sessions invalidated in Rust
        hotspot?.stop(); hotspot = null
        boundIp = ""
        ServerState.reset(msg)
        stopForeground(STOP_FOREGROUND_REMOVE)
    }

    override fun onDestroy() {
        if (ServerState.running || ServerState.starting) stopServer("Server stopped.")
        super.onDestroy()
    }

    private fun startForegroundNotification(text: String) {
        val nm = getSystemService(NotificationManager::class.java)
        nm?.createNotificationChannel(NotificationChannel(
            CHANNEL, "Aether Transfer server", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 1,
            Intent(this, TransferService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val notif: Notification = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.logo)
            .setContentTitle("Aether Transfer")
            .setContentText(text)
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, "Stop", stop).build())
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else startForeground(NOTIF_ID, notif)
    }

    companion object {
        const val PORT = 8765
        private const val CHANNEL = "aether_transfer_server"
        private const val NOTIF_ID = 42
        const val ACTION_START = "com.leunami.aethertransfer.START"
        const val ACTION_STOP = "com.leunami.aethertransfer.STOP"
        const val EXTRA_TREE = "tree"
        const val EXTRA_PUBLIC = "public"
        const val EXTRA_UPLOAD = "upload"
        const val EXTRA_PIN = "pin"
        const val EXTRA_MINUTES = "minutes"
        const val EXTRA_HOTSPOT = "hotspot"
        const val EXTRA_ALBUM_ID = "album_id"
        const val EXTRA_ALBUM_NAME = "album_name"
        const val EXTRA_MOVE = "move"

        fun start(context: Context, tree: Uri?, publicMode: Boolean, upload: Boolean,
                  pin: String, minutes: Int, useHotspot: Boolean,
                  album: Album? = null, move: Boolean = false) {
            val intent = Intent(context, TransferService::class.java)
                .setAction(ACTION_START)
                .putExtra(EXTRA_TREE, tree?.toString())
                .putExtra(EXTRA_ALBUM_ID, album?.id)
                .putExtra(EXTRA_ALBUM_NAME, album?.name)
                .putExtra(EXTRA_PUBLIC, publicMode)
                .putExtra(EXTRA_UPLOAD, upload)
                .putExtra(EXTRA_PIN, pin)
                .putExtra(EXTRA_MINUTES, minutes)
                .putExtra(EXTRA_HOTSPOT, useHotspot)
                .putExtra(EXTRA_MOVE, move)
            context.startForegroundService(intent)
        }

        fun stop(context: Context) {
            context.startService(Intent(context, TransferService::class.java).setAction(ACTION_STOP))
        }
    }
}
