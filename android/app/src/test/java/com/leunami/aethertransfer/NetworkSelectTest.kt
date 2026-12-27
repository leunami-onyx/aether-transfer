package com.leunami.aethertransfer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class NetworkSelectTest {
    @Test fun wifiOnlyPrivate() {
        val ifaces = mapOf(
            "wlan0" to listOf("192.168.1.10"),
            "rmnet0" to listOf("100.64.1.2"),
            "ccmni0" to listOf("10.20.30.40"))
        assertEquals("192.168.1.10", NetworkSelect.pickWifiAddress(ifaces, "wlan0"))
        // Cellular interface is never selected as Wi-Fi.
        assertNull(NetworkSelect.pickWifiAddress(ifaces, null))
        assertNull(NetworkSelect.pickWifiAddress(mapOf("wlan0" to listOf("8.8.8.8")), "wlan0"))
        assertNull(NetworkSelect.pickWifiAddress(mapOf("wlan0" to listOf("100.64.1.2")), "wlan0"))
    }
    @Test fun hotspotInterfacesOnly() {
        assertEquals("192.168.43.1", NetworkSelect.pickHotspotAddress(
            mapOf("ap0" to listOf("192.168.43.1"), "rmnet0" to listOf("100.64.1.2"))))
        assertEquals("192.168.49.1", NetworkSelect.pickHotspotAddress(
            mapOf("swlan0" to listOf("192.168.49.1"))))
        // No AP interface: cellular alone never qualifies.
        assertNull(NetworkSelect.pickHotspotAddress(mapOf("rmnet0" to listOf("10.0.0.2"))))
        assertNull(NetworkSelect.pickHotspotAddress(mapOf("wlan0" to listOf("192.168.1.10"))))
    }
    @Test fun privateRanges() {
        assertEquals(true, NetworkSelect.isPrivateIpv4("172.16.0.9"))
        assertEquals(false, NetworkSelect.isPrivateIpv4("172.32.0.9"))
        assertEquals(false, NetworkSelect.isPrivateIpv4("0.0.0.0"))
        assertEquals(false, NetworkSelect.isPrivateIpv4("999.1.1.1"))
    }
}
