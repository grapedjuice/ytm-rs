package com.ytmrs.android.media

import android.net.Uri
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import androidx.media3.datasource.TransferListener
import java.io.IOException
import java.net.URI

private const val FIRST_CHUNK_BYTES = 512L * 1024L
private const val CHUNK_BYTES = 2L * 1024L * 1024L

internal fun shouldChunkGoogleVideo(url: String): Boolean {
    val parsed = runCatching { URI(url) }.getOrNull() ?: return false
    val scheme = parsed.scheme?.lowercase() ?: return false
    if (scheme != "http" && scheme != "https") return false
    val host = parsed.host?.lowercase() ?: return false
    if (!host.endsWith(".googlevideo.com")) return false

    val path = parsed.rawPath.orEmpty()
    if (!path.contains("/videoplayback") || path.contains("/playlist/")) return false
    if (path.endsWith(".m3u8", ignoreCase = true) ||
        path.endsWith(".ts", ignoreCase = true) ||
        path.endsWith(".m4s", ignoreCase = true)
    ) {
        return false
    }
    if (path.contains("/range/")) return false
    val query = parsed.rawQuery.orEmpty()
    if (query.split('&').any { it.startsWith("range=", ignoreCase = true) }) return false
    return true
}

internal fun parseContentLengthParam(url: String): Long? {
    val query = url.substringAfter('?', "")
    if (query.isEmpty()) return null
    val raw = query.split('&')
        .firstOrNull { it.startsWith("clen=", ignoreCase = true) }
        ?.substringAfter('=')
        ?.takeIf { it.isNotEmpty() }
        ?: return null
    return raw.toLongOrNull()?.takeIf { it > 0L }
}

internal fun appendRangeParam(url: String, start: Long, endInclusive: Long): String {
    val (base, fragment) = when (val hash = url.indexOf('#')) {
        -1 -> url to ""
        else -> url.substring(0, hash) to url.substring(hash)
    }
    val sep = if ('?' in base) {
        if (base.endsWith('?') || base.endsWith('&')) "" else "&"
    } else {
        "?"
    }
    return "${base}${sep}range=${start}-${endInclusive}${fragment}"
}

/**
 * Port of `src/stream.rs`'s `second_host`: rewrites a `googlevideo.com` URL to the secondary
 * cluster server named in `mn` + `fvip`, or returns `null` if unavailable or already on it.
 */
internal fun secondGoogleVideoHost(url: String): String? {
    val schemeSplit = url.indexOf("://")
    if (schemeSplit < 0) return null
    val afterScheme = url.substring(schemeSplit + 3)
    val hostEnd = afterScheme.indexOfAny(charArrayOf('/', ':', '?')).let { if (it < 0) afterScheme.length else it }
    val host = afterScheme.substring(0, hostEnd)
    if (!host.endsWith(".googlevideo.com", ignoreCase = true)) return null

    val qIdx = url.indexOf('?')
    val path = if (qIdx >= 0) url.substring(0, qIdx) else url
    val query = if (qIdx >= 0) url.substring(qIdx + 1) else ""

    fun param(name: String): String? {
        val fromQuery = query.split('&')
            .firstOrNull { it.startsWith("$name=") }
            ?.substringAfter('=')
        if (fromQuery != null) return fromQuery
        val parts = path.split('/')
        val idx = parts.indexOf(name)
        return if (idx >= 0 && idx + 1 < parts.size) parts[idx + 1] else null
    }

    val mn = param("mn")
        ?.replace("%2C", ",")
        ?.replace("%2c", ",")
        ?: return null
    val cluster = mn.split(',').getOrNull(1) ?: return null
    val server = param("fvip") ?: return null
    if (!cluster.startsWith("sn-") || !cluster.all { it.isLetterOrDigit() || it == '-' }) return null
    if (server.isEmpty() || !server.all { it.isDigit() }) return null

    val nextHost = "rr${server}---${cluster}.googlevideo.com"
    if (nextHost.equals(host, ignoreCase = true)) return null
    return url.replaceFirst("//$host", "//$nextHost")
}

private fun isUnresponsiveHttpFailure(e: IOException): Boolean =
    e is HttpDataSource.HttpDataSourceException && e !is HttpDataSource.InvalidResponseCodeException

/**
 * Splits progressive `googlevideo.com/videoplayback` requests into bounded `&range=start-end`
 * chunks (512 KiB first, then 2 MiB) so YouTube does not throttle open-ended GETs, and fails
 * over once to the secondary cluster host in `mn`/`fvip` if a cache node stalls or refuses.
 */
@OptIn(UnstableApi::class)
class GooglevideoRangeDataSource(
    private val upstream: HttpDataSource,
) : DataSource {

    class Factory(
        private val upstreamFactory: HttpDataSource.Factory,
    ) : DataSource.Factory {
        override fun createDataSource(): DataSource =
            GooglevideoRangeDataSource(upstreamFactory.createDataSource())
    }

    private var opened = false
    private var passthrough = false
    private var upstreamOpened = false

    private var activeUrl: String = ""
    private var requestHeaders: Map<String, String> = emptyMap()
    private var requestFlags: Int = 0
    private var switchedHost = false

    private var logicalPosition = 0L
    private var logicalEndExclusive: Long? = null
    private var currentChunkBytesRead = 0L
    private var currentChunkExpectedBytes = 0L

    override fun addTransferListener(transferListener: TransferListener) {
        upstream.addTransferListener(transferListener)
    }

    override fun open(dataSpec: DataSpec): Long {
        val url = dataSpec.uri.toString()
        if (dataSpec.httpMethod != DataSpec.HTTP_METHOD_GET || !shouldChunkGoogleVideo(url)) {
            passthrough = true
            switchedHost = false
            return openPassthrough(dataSpec)
        }

        passthrough = false
        switchedHost = false
        activeUrl = url
        requestHeaders = dataSpec.httpRequestHeaders
        requestFlags = dataSpec.flags
        logicalPosition = dataSpec.position.coerceAtLeast(0L)

        val clen = parseContentLengthParam(url)
        logicalEndExclusive = when {
            dataSpec.length != C.LENGTH_UNSET.toLong() -> {
                val requestedEnd = logicalPosition + dataSpec.length
                if (clen != null) minOf(requestedEnd, clen) else requestedEnd
            }
            else -> clen
        }

        val end = logicalEndExclusive
        if (end != null && logicalPosition >= end) {
            opened = true
            upstreamOpened = false
            return 0L
        }

        openNextChunk()
        opened = true
        return if (end != null) end - logicalPosition else C.LENGTH_UNSET.toLong()
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (passthrough) {
            return upstream.read(buffer, offset, length)
        }
        val end = logicalEndExclusive
        if (end != null && logicalPosition >= end) {
            return C.RESULT_END_OF_INPUT
        }

        while (true) {
            if (!upstreamOpened) {
                if (end != null && logicalPosition >= end) {
                    return C.RESULT_END_OF_INPUT
                }
                openNextChunk()
            }

            val read = try {
                upstream.read(buffer, offset, length)
            } catch (e: IOException) {
                if (isUnresponsiveHttpFailure(e) && trySwitchHost()) {
                    closeUpstreamQuietly()
                    openNextChunk()
                    continue
                }
                throw e
            }

            if (read != C.RESULT_END_OF_INPUT) {
                logicalPosition += read.toLong()
                currentChunkBytesRead += read.toLong()
                return read
            }

            closeUpstreamQuietly()
            if (end != null && logicalPosition >= end) {
                return C.RESULT_END_OF_INPUT
            }
            if (currentChunkBytesRead == 0L || (end == null && currentChunkBytesRead < currentChunkExpectedBytes)) {
                return C.RESULT_END_OF_INPUT
            }
            openNextChunk()
        }
    }

    override fun getUri(): Uri? =
        upstream.uri ?: activeUrl.takeIf { it.isNotEmpty() }?.let(Uri::parse)

    override fun getResponseHeaders(): Map<String, List<String>> =
        upstream.responseHeaders

    override fun close() {
        opened = false
        passthrough = false
        activeUrl = ""
        closeUpstreamQuietly()
    }

    private fun openPassthrough(dataSpec: DataSpec): Long {
        return try {
            val len = upstream.open(dataSpec)
            opened = true
            upstreamOpened = true
            len
        } catch (e: IOException) {
            if (isUnresponsiveHttpFailure(e)) {
                val fallback = secondGoogleVideoHost(dataSpec.uri.toString())
                if (fallback != null) {
                    closeUpstreamQuietly()
                    switchedHost = true
                    val retrySpec = dataSpec.buildUpon().setUri(Uri.parse(fallback)).build()
                    val len = upstream.open(retrySpec)
                    opened = true
                    upstreamOpened = true
                    return len
                }
            }
            throw e
        }
    }

    private fun openNextChunk() {
        val chunkSize = if (logicalPosition == 0L) FIRST_CHUNK_BYTES else CHUNK_BYTES
        val end = logicalEndExclusive
        val chunkEndExclusive = if (end != null) minOf(logicalPosition + chunkSize, end) else logicalPosition + chunkSize
        val chunkEndInclusive = (chunkEndExclusive - 1L).coerceAtLeast(logicalPosition)
        currentChunkExpectedBytes = (chunkEndInclusive - logicalPosition) + 1L
        currentChunkBytesRead = 0L

        while (true) {
            val chunkUrl = appendRangeParam(activeUrl, logicalPosition, chunkEndInclusive)
            // Keep position=0 and length=LENGTH_UNSET so DefaultHttpDataSource does NOT send an
            // HTTP Range header alongside googlevideo's `&range=` query parameter.
            val chunkSpec = DataSpec.Builder()
                .setUri(Uri.parse(chunkUrl))
                .setPosition(0L)
                .setLength(C.LENGTH_UNSET.toLong())
                .setHttpRequestHeaders(requestHeaders)
                .setFlags(requestFlags)
                .build()
            try {
                upstream.open(chunkSpec)
                upstreamOpened = true
                return
            } catch (e: IOException) {
                closeUpstreamQuietly()
                if (isUnresponsiveHttpFailure(e) && trySwitchHost()) {
                    continue
                }
                throw e
            }
        }
    }

    private fun trySwitchHost(): Boolean {
        if (switchedHost) return false
        val next = secondGoogleVideoHost(activeUrl) ?: return false
        switchedHost = true
        activeUrl = next
        return true
    }

    private fun closeUpstreamQuietly() {
        if (upstreamOpened) {
            upstreamOpened = false
            runCatching { upstream.close() }
        }
    }
}
