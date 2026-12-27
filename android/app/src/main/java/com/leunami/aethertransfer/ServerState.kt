package com.leunami.aethertransfer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

enum class NetMode { HOTSPOT, WIFI_LAN }

object ServerState {
    var running by mutableStateOf(false)
    var starting by mutableStateOf(false)
    var address by mutableStateOf("")
    var pin by mutableStateOf("")
    var ssid by mutableStateOf("")
    var hotspotPassword by mutableStateOf("")
    var netMode by mutableStateOf(NetMode.HOTSPOT)
    var publicMode by mutableStateOf(false)
    var message by mutableStateOf("")
    var deadlineMs by mutableStateOf(0L)

    fun reset(msg: String = "") {
        running = false; starting = false; address = ""; ssid = ""
        hotspotPassword = ""; deadlineMs = 0L; message = msg
    }
}
