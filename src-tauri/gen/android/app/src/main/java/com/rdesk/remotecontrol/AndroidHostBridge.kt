package com.rdesk.remotecontrol

import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.annotation.RequiresApi
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream

object AndroidHostBridge {
    private const val TAG = "AndroidHostBridge"
    private const val SUBFOLDER = "RemoteControl"

    @JvmStatic
    fun saveToPublicDownloads(
        context: Context,
        tempFilePath: String,
        fileName: String,
        mimeType: String?
    ): Boolean {
        val appContext = context.applicationContext ?: context
        val sourceFile = File(tempFilePath)
        if (!sourceFile.isFile) {
            Log.w(TAG, "Source temp file does not exist: $tempFilePath")
            return false
        }

        val resolvedMime = resolveMimeType(fileName, mimeType)

        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            saveViaMediaStore(appContext, sourceFile, fileName, resolvedMime)
        } else {
            saveViaLegacyDownloads(appContext, sourceFile, fileName, resolvedMime)
        }
    }

    private fun resolveMimeType(fileName: String, rawMime: String?): String {
        if (!rawMime.isNullOrBlank()) {
            return rawMime
        }
        val ext = fileName.substringAfterLast('.', "").lowercase()
        if (ext.isNotEmpty()) {
            MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)?.let { return it }
        }
        return "application/octet-stream"
    }

    @RequiresApi(Build.VERSION_CODES.Q)
    private fun saveViaMediaStore(
        context: Context,
        sourceFile: File,
        fileName: String,
        mimeType: String
    ): Boolean {
        val resolver = context.contentResolver
        val values = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, fileName)
            put(MediaStore.Downloads.MIME_TYPE, mimeType)
            put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/$SUBFOLDER")
            put(MediaStore.Downloads.IS_PENDING, 1)
        }

        var itemUri: Uri? = null
        return try {
            itemUri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                ?: return false

            resolver.openOutputStream(itemUri)?.use { out ->
                FileInputStream(sourceFile).use { input ->
                    input.copyTo(out, bufferSize = 64 * 1024)
                }
            } ?: throw IllegalStateException("Failed to open MediaStore output stream")

            val publishValues = ContentValues().apply {
                put(MediaStore.Downloads.IS_PENDING, 0)
            }
            resolver.update(itemUri, publishValues, null, null)
            true
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to save '$fileName' via MediaStore", e)
            itemUri?.let { uri ->
                try {
                    resolver.delete(uri, null, null)
                } catch (_: Throwable) {
                }
            }
            false
        }
    }

    @Suppress("DEPRECATION")
    private fun saveViaLegacyDownloads(
        context: Context,
        sourceFile: File,
        fileName: String,
        mimeType: String
    ): Boolean {
        return try {
            val publicDownloads = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
            val targetDir = File(publicDownloads, SUBFOLDER)
            if (!targetDir.exists() && !targetDir.mkdirs()) {
                Log.w(TAG, "Failed to create legacy Downloads directory: ${targetDir.absolutePath}")
                return false
            }

            val destFile = uniqueLegacyFile(targetDir, fileName)
            FileInputStream(sourceFile).use { input ->
                FileOutputStream(destFile).use { out ->
                    input.copyTo(out, bufferSize = 64 * 1024)
                }
            }

            MediaScannerConnection.scanFile(
                context,
                arrayOf(destFile.absolutePath),
                arrayOf(mimeType),
                null
            )
            true
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to save '$fileName' via legacy Downloads", e)
            false
        }
    }

    private fun uniqueLegacyFile(dir: File, fileName: String): File {
        val candidate = File(dir, fileName)
        if (!candidate.exists()) {
            return candidate
        }

        val dotIndex = fileName.lastIndexOf('.')
        val (stem, ext) = if (dotIndex > 0) {
            fileName.substring(0, dotIndex) to fileName.substring(dotIndex)
        } else {
            fileName to ""
        }

        var counter = 1
        while (true) {
            val next = File(dir, "$stem ($counter)$ext")
            if (!next.exists()) {
                return next
            }
            counter++
        }
    }
}
