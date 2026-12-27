package com.leunami.aethertransfer

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper

/** LocalOnlyHotspot: a local Wi-Fi network with no internet sharing.
 *  The other device joins it and opens the server address. Nothing is
 *  exposed over cellular data. */
class Hotspot(private val context: Context) {
    data class Info(val ssid: String, val password: String)

    private var reservation: WifiManager.LocalOnlyHotspotReservation? = null
    var onStopped: (() -> Unit)? = null

    val active: Boolean get() = reservation != null

    fun start(onReady: (Info) -> Unit, onFailed: (String) -> Unit) {
        val wm = context.applicationContext.getSystemService(WifiManager::class.java)
        if (wm == null) { onFailed("Wi-Fi is not available on this device."); return }
        try {
            wm.startLocalOnlyHotspot(object : WifiManager.LocalOnlyHotspotCallback() {
                override fun onStarted(res: WifiManager.LocalOnlyHotspotReservation) {
                    reservation = res
                    val info = try {
                        if (Build.VERSION.SDK_INT >= 30) {
                            val cfg = res.softApConfiguration
                            Info(cfg.ssid ?: "Aether Transfer", cfg.passphrase ?: "")
                        } else {
                            @Suppress("DEPRECATION")
                            val cfg = res.wifiConfiguration
                            @Suppress("DEPRECATION")
                            Info(cfg?.SSID?.trim('"') ?: "Aether Transfer",
                                cfg?.preSharedKey?.trim('"') ?: "")
                        }
                    } catch (_: Exception) { Info("Aether Transfer", "") }
                    onReady(info)
                }
                override fun onStopped() {
                    reservation = null
                    onStopped?.invoke()
                }
                override fun onFailed(reason: Int) {
                    reservation = null
                    onFailed(when (reason) {
                        WifiManager.LocalOnlyHotspotCallback.ERROR_INCOMPATIBLE_MODE ->
                            "This phone cannot start a local hotspot right now (another hotspot or tethering may be active)."
                        WifiManager.LocalOnlyHotspotCallback.ERROR_TETHERING_DISALLOWED ->
                            "Local hotspot is blocked by this device or carrier policy."
                        WifiManager.LocalOnlyHotspotCallback.ERROR_NO_CHANNEL ->
                            "No Wi-Fi channel is available for a local hotspot."
                        else -> "Local hotspot could not start on this device."
                    })
                }
            }, Handler(Looper.getMainLooper()))
        } catch (e: SecurityException) {
            onFailed("Hotspot permission was denied. Allow nearby Wi-Fi / location permission, then try again.")
        } catch (e: Exception) {
            onFailed("Local hotspot could not start: ${e.message ?: "unknown error"}")
        }
    }

    fun stop() {
        try { reservation?.close() } catch (_: Exception) { }
        reservation = null
    }
}
