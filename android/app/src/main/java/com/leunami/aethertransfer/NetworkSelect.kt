package com.leunami.aethertransfer

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import java.net.Inet4Address
import java.net.NetworkInterface

/** Wi-Fi only addressing. Cellular interfaces are never candidates:
 *  only a Wi-Fi transport network (client) or the local-only hotspot
 *  interface may be bound, and only with a private IPv4 address. */
object NetworkSelect {
    const val WIFI_REQUIRED_MESSAGE =
        "Connect to Wi-Fi first. Aether Transfer never serves over mobile data."

    fun isPrivateIpv4(ip: String): Boolean {
        val parts = ip.split('.')
        if (parts.size != 4) return false
        val n = parts.map { it.toIntOrNull() ?: return false }
        if (n.any { it !in 0..255 }) return false
        return n[0] == 10 ||
            (n[0] == 172 && n[1] in 16..31) ||
            (n[0] == 192 && n[1] == 168)
    }

    /** Pure selection used by unit tests: given interface name -> IPv4s
     *  and the Wi-Fi interface name, pick a private Wi-Fi address. */
    fun pickWifiAddress(interfaces: Map<String, List<String>>, wifiIface: String?): String? {
        if (wifiIface == null) return null
        return interfaces[wifiIface]?.firstOrNull { isPrivateIpv4(it) }
    }

    /** Pure hotspot selection: AP-style interface names only. */
    fun pickHotspotAddress(interfaces: Map<String, List<String>>): String? {
        val apNames = interfaces.keys.filter { name ->
            val n = name.lowercase()
            n.startsWith("ap") || n.startsWith("swlan") || n.contains("softap") ||
                n == "wlan1" || n == "wlan2"
        }
        for (name in apNames) {
            interfaces[name]?.firstOrNull { isPrivateIpv4(it) }?.let { return it }
        }
        return null
    }

    private fun interfaceMap(): Map<String, List<String>> {
        val out = HashMap<String, List<String>>()
        try {
            val ifaces = NetworkInterface.getNetworkInterfaces() ?: return out
            for (iface in ifaces) {
                if (!iface.isUp || iface.isLoopback) continue
                val addrs = iface.inetAddresses.toList()
                    .filterIsInstance<Inet4Address>()
                    .mapNotNull { it.hostAddress }
                if (addrs.isNotEmpty()) out[iface.name] = addrs
            }
        } catch (_: Exception) { }
        return out
    }

    /** Current Wi-Fi client IPv4, or null when not on Wi-Fi.
     *  A cellular-only connection returns null by construction. */
    fun wifiAddress(context: Context): String? {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return null
        for (network in cm.allNetworks) {
            val caps = cm.getNetworkCapabilities(network) ?: continue
            if (!caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) continue
            if (caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)) continue
            val lp = cm.getLinkProperties(network) ?: continue
            val iface = lp.interfaceName
            for (la in lp.linkAddresses) {
                val addr = la.address
                if (addr is Inet4Address) {
                    val ip = addr.hostAddress ?: continue
                    if (isPrivateIpv4(ip)) {
                        // Cross-check the address really sits on that interface.
                        val map = interfaceMap()
                        if (iface == null || pickWifiAddress(map, iface) == ip) return ip
                    }
                }
            }
        }
        return null
    }

    fun hotspotAddress(): String? = pickHotspotAddress(interfaceMap())
}
