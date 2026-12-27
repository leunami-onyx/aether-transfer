package com.leunami.aethertransfer

import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** Gallery items whose transfer was confirmed, awaiting the owner's
 *  MediaStore trash/delete consent in the app. */
object PendingGalleryDelete {
    var uris by mutableStateOf<List<Uri>>(emptyList())
        private set
    fun add(uri: Uri) { if (uri !in uris) uris = uris + uri }
    fun clear() { uris = emptyList() }
}
