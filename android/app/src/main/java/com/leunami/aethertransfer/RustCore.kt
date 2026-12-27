package com.leunami.aethertransfer

object RustCore {
    init { System.loadLibrary("aether_transfer") }
    external fun nativeVersion(): String
    external fun nativeStart(bridge: Any, bindAddr: String, port: Int, pin: String,
        rootName: String, publicMode: Boolean, upload: Boolean, deadlineMs: Long,
        moveMode: Boolean): Boolean
    external fun nativeStop()
    external fun nativeRunning(): Boolean
}
