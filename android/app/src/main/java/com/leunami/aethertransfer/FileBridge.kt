package com.leunami.aethertransfer

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream

/** SAF document-tree access for the Rust server. Every relative path is
 *  resolved segment by segment inside the granted tree; ".." never
 *  reaches here (Rust rejects it) and unknown segments resolve to null. */
class FileBridge(private val context: Context, private val treeUri: Uri) {
    private val rootDocId: String = DocumentsContract.getTreeDocumentId(treeUri)

    private fun docUri(docId: String): Uri =
        DocumentsContract.buildDocumentUriUsingTree(treeUri, docId)

    private data class Child(val docId: String, val name: String, val mime: String,
        val size: Long, val mtime: Long) {
        val isDir get() = mime == DocumentsContract.Document.MIME_TYPE_DIR
    }

    private fun children(parentDocId: String): List<Child> {
        val uri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId)
        val cols = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED)
        val out = ArrayList<Child>()
        try {
            context.contentResolver.query(uri, cols, null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    out.add(Child(
                        c.getString(0) ?: continue,
                        c.getString(1) ?: "",
                        c.getString(2) ?: "",
                        if (c.isNull(3)) 0 else c.getLong(3),
                        if (c.isNull(4)) 0 else c.getLong(4)))
                }
            }
        } catch (_: Exception) { }
        return out
    }

    private fun resolve(rel: String): Child? {
        if (rel.isEmpty()) {
            return Child(rootDocId, rootName(), DocumentsContract.Document.MIME_TYPE_DIR, 0, 0)
        }
        var cur = rootDocId
        var found: Child? = null
        for (seg in rel.split('/')) {
            if (seg.isEmpty() || seg == "." || seg == "..") return null
            found = children(cur).firstOrNull { it.name == seg } ?: return null
            cur = found.docId
        }
        return found
    }

    fun rootName(): String {
        val cols = arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
        try {
            context.contentResolver.query(docUri(rootDocId), cols, null, null, null)?.use { c ->
                if (c.moveToFirst()) return c.getString(0) ?: "Shared folder"
            }
        } catch (_: Exception) { }
        return "Shared folder"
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

    private fun entryJson(child: Child, rel: String): String {
        val ext = child.name.substringAfterLast('.', "").lowercase()
        return "{\"name\":\"${esc(child.name)}\",\"path\":\"${esc(rel)}\",\"dir\":${child.isDir}," +
            "\"size\":${if (child.isDir) 0 else child.size},\"mtime\":${child.mtime / 1000}," +
            "\"ext\":\"${esc(ext)}\"}"
    }

    fun listRawJson(rel: String): String {
        val dir = resolve(rel) ?: return ""
        if (!dir.isDir) return ""
        val items = children(dir.docId).map { ch ->
            entryJson(ch, if (rel.isEmpty()) ch.name else "$rel/${ch.name}")
        }
        return "{\"items\":[${items.joinToString(",")}]}"
    }

    fun statJson(rel: String): String {
        val ch = resolve(rel) ?: return ""
        return entryJson(ch, rel)
    }

    /** Raw recursive enumeration only; matching/filtering is Rust. */
    fun allJson(@Suppress("UNUSED_PARAMETER") unused: String): String {
        val out = ArrayList<String>()
        val queue = ArrayDeque<Pair<String, String>>() // docId, rel
        queue.add(rootDocId to "")
        var depth = 0
        while (queue.isNotEmpty() && out.size < 20000 && depth < 4000) {
            val (docId, rel) = queue.removeFirst(); depth++
            for (ch in children(docId)) {
                val childRel = if (rel.isEmpty()) ch.name else "$rel/${ch.name}"
                out.add(entryJson(ch, childRel))
                if (ch.isDir && childRel.count { it == '/' } < 12) queue.add(ch.docId to childRel)
                if (out.size >= 20000) break
            }
        }
        return "{\"items\":[${out.joinToString(",")}]}"
    }

    fun recursiveJson(rel: String): String {
        val start = resolve(rel) ?: return ""
        val out = ArrayList<String>()
        fun walk(docId: String, prefix: String, depth: Int) {
            if (depth > 16 || out.size > 5000) return
            for (ch in children(docId)) {
                val childRel = if (prefix.isEmpty()) ch.name else "$prefix/${ch.name}"
                if (ch.isDir) walk(ch.docId, childRel, depth + 1)
                else {
                    val display = if (rel.isEmpty()) childRel
                        else childRel.removePrefix("$rel/").let {
                            val base = rel.substringAfterLast('/')
                            if (it == childRel) "$base/${ch.name}" else "$base/$it"
                        }
                    out.add("{\"path\":\"${esc(childRel)}\",\"name\":\"${esc(display)}\"," +
                        "\"size\":${ch.size},\"mtime\":${ch.mtime / 1000}}")
                }
                if (out.size > 5000) return
            }
        }
        if (start.isDir) walk(start.docId, rel, 0)
        else out.add("{\"path\":\"${esc(rel)}\",\"name\":\"${esc(start.name)}\"," +
            "\"size\":${start.size},\"mtime\":${start.mtime / 1000}}")
        return "[${out.joinToString(",")}]"
    }

    fun openRead(rel: String): InputStream? {
        val ch = resolve(rel) ?: return null
        if (ch.isDir) return null
        return try {
            val pfd: ParcelFileDescriptor =
                context.contentResolver.openFileDescriptor(docUri(ch.docId), "r") ?: return null
            ParcelFileDescriptor.AutoCloseInputStream(pfd)
        } catch (_: Exception) { null }
    }

    /** Move: delete only inside the granted SAF tree. */
    fun deleteSource(rel: String): Boolean {
        val ch = resolve(rel) ?: return false
        if (ch.isDir || rel.isEmpty()) return false
        return try {
            DocumentsContract.deleteDocument(context.contentResolver, docUri(ch.docId))
        } catch (_: Exception) { false }
    }

    fun createUpload(dirRel: String, name: String): Array<Any>? {
        val dir = resolve(dirRel) ?: return null
        if (!dir.isDir) return null
        val safe = name.replace(Regex("[/\\\\]"), "_").ifEmpty { "upload" }
        val existing = children(dir.docId).map { it.name }.toSet()
        var candidate = safe
        var i = 1
        while (candidate in existing) {
            val base = safe.substringBeforeLast('.', safe)
            val ext = safe.substringAfterLast('.', "")
            candidate = if (ext.isEmpty() || ext == safe) "$safe ($i)" else "$base ($i).$ext"
            i++
        }
        return try {
            val mime = mimeOf(candidate)
            val uri = DocumentsContract.createDocument(
                context.contentResolver, docUri(dir.docId), mime, candidate) ?: return null
            val out: OutputStream = context.contentResolver.openOutputStream(uri, "w") ?: return null
            arrayOf(candidate, out)
        } catch (_: Exception) { null }
    }

    private fun mimeOf(name: String): String = when (name.substringAfterLast('.', "").lowercase()) {
        "jpg", "jpeg" -> "image/jpeg"; "png" -> "image/png"; "gif" -> "image/gif"
        "webp" -> "image/webp"; "heic" -> "image/heic"; "heif" -> "image/heif"
        "mp4", "m4v" -> "video/mp4"; "mov" -> "video/quicktime"; "mkv" -> "video/x-matroska"
        "mp3" -> "audio/mpeg"; "pdf" -> "application/pdf"; "txt" -> "text/plain"
        "zip" -> "application/zip"; else -> "application/octet-stream"
    }

    fun poster(rel: String, preview: Boolean): ByteArray? {
        val ch = resolve(rel) ?: return null
        if (ch.isDir) return null
        val ext = ch.name.substringAfterLast('.', "").lowercase()
        val isVideo = ext in setOf("mp4", "m4v", "mov", "mkv", "webm", "avi", "3gp")
        val isImage = ext in setOf("jpg", "jpeg", "png", "gif", "webp", "bmp", "avif", "heic", "heif")
        if (!isVideo && !isImage) return null
        if (preview && ext !in setOf("heic", "heif")) return null
        val maxDim = if (preview) 1600 else 512
        val bmp: Bitmap = try {
            if (isVideo) {
                val r = MediaMetadataRetriever()
                r.setDataSource(context, docUri(ch.docId))
                val frame = r.getFrameAtTime(1_000_000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                    ?: r.frameAtTime
                r.release()
                frame ?: return null
            } else {
                decodeSampled(ch, maxDim) ?: return null
            }
        } catch (_: Exception) { return null }
        val scaled = scaleDown(bmp, maxDim)
        val out = ByteArrayOutputStream()
        scaled.compress(Bitmap.CompressFormat.JPEG, 82, out)
        if (scaled !== bmp) scaled.recycle()
        bmp.recycle()
        return out.toByteArray()
    }

    private fun decodeSampled(ch: Child, maxDim: Int): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        openReadByDoc(ch)?.use { BitmapFactory.decodeStream(it, null, bounds) }
        if (bounds.outWidth <= 0) {
            // Platform cannot decode (for example HEIC on old Android): honest fallback.
            return openReadByDoc(ch)?.use { BitmapFactory.decodeStream(it) }
        }
        var sample = 1
        while (bounds.outWidth / (sample * 2) >= maxDim || bounds.outHeight / (sample * 2) >= maxDim) sample *= 2
        val opts = BitmapFactory.Options().apply { inSampleSize = sample }
        var bmp = openReadByDoc(ch)?.use { BitmapFactory.decodeStream(it, null, opts) } ?: return null
        // EXIF orientation for JPEG/HEIC where the platform exposes it.
        try {
            openReadByDoc(ch)?.use { stream ->
                val exif = ExifInterface(stream)
                val o = exif.getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
                val degrees = when (o) {
                    ExifInterface.ORIENTATION_ROTATE_90 -> 90f
                    ExifInterface.ORIENTATION_ROTATE_180 -> 180f
                    ExifInterface.ORIENTATION_ROTATE_270 -> 270f
                    else -> 0f
                }
                if (degrees != 0f) {
                    val m = Matrix().apply { postRotate(degrees) }
                    val rotated = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true)
                    if (rotated !== bmp) { bmp.recycle(); bmp = rotated }
                }
            }
        } catch (_: Exception) { }
        return bmp
    }

    private fun openReadByDoc(ch: Child): InputStream? = try {
        val pfd = context.contentResolver.openFileDescriptor(docUri(ch.docId), "r") ?: return null
        ParcelFileDescriptor.AutoCloseInputStream(pfd)
    } catch (_: Exception) { null }

    private fun scaleDown(bmp: Bitmap, maxDim: Int): Bitmap {
        val longest = maxOf(bmp.width, bmp.height)
        if (longest <= maxDim) return bmp
        val ratio = maxDim.toFloat() / longest
        return Bitmap.createScaledBitmap(bmp,
            (bmp.width * ratio).toInt().coerceAtLeast(1),
            (bmp.height * ratio).toInt().coerceAtLeast(1), true)
    }
}
