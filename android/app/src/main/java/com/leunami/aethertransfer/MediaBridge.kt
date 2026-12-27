package com.leunami.aethertransfer

import android.content.ContentUris
import android.content.Context
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.util.Size
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream

data class Album(val id: String, val name: String, val count: Int)

/** MediaStore gallery bridge: one explicitly chosen album only.
 *  Items are photos/videos; originals stream untouched. Upload is
 *  never offered for gallery sources. */
class MediaBridge(private val context: Context,
                  private val bucketId: String,
                  val albumName: String) {

    companion object {
        fun albums(context: Context): List<Album> {
            val uri = MediaStore.Files.getContentUri("external")
            val cols = arrayOf(
                MediaStore.Files.FileColumns.BUCKET_ID,
                MediaStore.Files.FileColumns.BUCKET_DISPLAY_NAME)
            val sel = "${MediaStore.Files.FileColumns.MEDIA_TYPE} IN (?,?)"
            val args = arrayOf(
                MediaStore.Files.FileColumns.MEDIA_TYPE_IMAGE.toString(),
                MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO.toString())
            val map = LinkedHashMap<String, Album>()
            try {
                context.contentResolver.query(uri, cols, sel, args, null)?.use { c ->
                    while (c.moveToNext()) {
                        val id = c.getString(0) ?: continue
                        val name = c.getString(1) ?: "Album"
                        val prev = map[id]
                        map[id] = Album(id, name, (prev?.count ?: 0) + 1)
                    }
                }
            } catch (_: Exception) { }
            return map.values.sortedByDescending { it.count }
        }
    }

    private data class Item(val id: Long, val name: String, val size: Long,
        val mtime: Long, val mime: String, val isVideo: Boolean) {
        val rel get() = "${id}_$name"
        val uri: Uri get() = ContentUris.withAppendedId(
            if (isVideo) MediaStore.Video.Media.EXTERNAL_CONTENT_URI
            else MediaStore.Images.Media.EXTERNAL_CONTENT_URI, id)
    }

    private fun items(): List<Item> {
        val uri = MediaStore.Files.getContentUri("external")
        val cols = arrayOf(
            MediaStore.Files.FileColumns._ID,
            MediaStore.Files.FileColumns.DISPLAY_NAME,
            MediaStore.Files.FileColumns.SIZE,
            MediaStore.Files.FileColumns.DATE_MODIFIED,
            MediaStore.Files.FileColumns.MIME_TYPE,
            MediaStore.Files.FileColumns.MEDIA_TYPE)
        val sel = "${MediaStore.Files.FileColumns.BUCKET_ID}=? AND " +
            "${MediaStore.Files.FileColumns.MEDIA_TYPE} IN (?,?)"
        val args = arrayOf(bucketId,
            MediaStore.Files.FileColumns.MEDIA_TYPE_IMAGE.toString(),
            MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO.toString())
        val out = ArrayList<Item>()
        try {
            context.contentResolver.query(uri, cols, sel, args,
                "${MediaStore.Files.FileColumns.DATE_MODIFIED} DESC")?.use { c ->
                while (c.moveToNext()) {
                    out.add(Item(
                        c.getLong(0), c.getString(1) ?: "media",
                        if (c.isNull(2)) 0 else c.getLong(2),
                        if (c.isNull(3)) 0 else c.getLong(3),
                        c.getString(4) ?: "",
                        c.getInt(5) == MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO))
                }
            }
        } catch (_: Exception) { }
        return out
    }

    private fun find(rel: String): Item? {
        val id = rel.substringBefore('_').toLongOrNull() ?: return null
        return items().firstOrNull { it.id == id }
    }

    private fun esc(s: String): String {
        val b = StringBuilder()
        for (ch in s) when (ch) {
            '"' -> b.append("\\\""); '\\' -> b.append("\\\\")
            '\n' -> b.append("\\n"); '\r' -> b.append("\\r"); '\t' -> b.append("\\t")
            else -> if (ch.code < 0x20) b.append(String.format("\\u%04x", ch.code)) else b.append(ch)
        }
        return b.toString()
    }

    private fun entryJson(it: Item): String {
        val ext = it.name.substringAfterLast('.', "").lowercase()
        return "{\"name\":\"${esc(it.name)}\",\"path\":\"${esc(it.rel)}\",\"dir\":false," +
            "\"size\":${it.size},\"mtime\":${it.mtime},\"ext\":\"${esc(ext)}\"}"
    }

    fun listRawJson(rel: String): String {
        if (rel.isNotEmpty()) return ""
        return "{\"items\":[${items().joinToString(",") { entryJson(it) }}]}"
    }

    fun allJson(@Suppress("UNUSED_PARAMETER") unused: String): String = listRawJson("")

    fun statJson(rel: String): String {
        if (rel.isEmpty()) {
            return "{\"name\":\"${esc(albumName)}\",\"path\":\"\",\"dir\":true,\"size\":0,\"mtime\":0,\"ext\":\"\"}"
        }
        val it = find(rel) ?: return ""
        return entryJson(it)
    }

    fun recursiveJson(rel: String): String {
        val list = if (rel.isEmpty()) items() else listOfNotNull(find(rel))
        return "[${list.joinToString(",") {
            "{\"path\":\"${esc(it.rel)}\",\"name\":\"${esc(it.name)}\",\"size\":${it.size},\"mtime\":${it.mtime}}"
        }}]"
    }

    fun openRead(rel: String): InputStream? {
        val it = find(rel) ?: return null
        return try { context.contentResolver.openInputStream(it.uri) } catch (_: Exception) { null }
    }

    /** Gallery move: MediaStore delete/trash needs owner consent on
     *  Android 11+, so items are queued for the in-app consent flow
     *  instead of being deleted silently. Returns false so the web
     *  queue reports the file as kept until consent is given. */
    fun deleteSource(rel: String): Boolean {
        val item = find(rel) ?: return false
        PendingGalleryDelete.add(item.uri)
        return false
    }

    fun createUpload(@Suppress("UNUSED_PARAMETER") dir: String,
                     @Suppress("UNUSED_PARAMETER") name: String): Array<Any>? = null

    fun poster(rel: String, preview: Boolean): ByteArray? {
        val it = find(rel) ?: return null
        val ext = it.name.substringAfterLast('.', "").lowercase()
        if (preview && ext !in setOf("heic", "heif")) return null
        val maxDim = if (preview) 1600 else 512
        val bmp: Bitmap = try {
            if (Build.VERSION.SDK_INT >= 29) {
                context.contentResolver.loadThumbnail(it.uri, Size(maxDim, maxDim), null)
            } else if (it.isVideo) {
                val r = MediaMetadataRetriever()
                r.setDataSource(context, it.uri)
                val f = r.getFrameAtTime(1_000_000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                    ?: r.frameAtTime
                r.release(); f ?: return null
            } else {
                @Suppress("DEPRECATION")
                MediaStore.Images.Thumbnails.getThumbnail(context.contentResolver, it.id,
                    MediaStore.Images.Thumbnails.MINI_KIND, null) ?: return null
            }
        } catch (_: Exception) { return null }
        val out = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.JPEG, 82, out)
        bmp.recycle()
        return out.toByteArray()
    }
}
