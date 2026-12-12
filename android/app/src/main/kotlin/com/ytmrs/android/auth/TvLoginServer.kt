package com.ytmrs.android.auth

import android.graphics.Bitmap
import android.graphics.Color
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.Inet4Address
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.URLDecoder
import java.nio.charset.StandardCharsets
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

/**
 * Lightweight LAN HTTP handoff server for Android TV sign-in.
 * Displays a QR code pointing to `http://<tv-ip>:<port>/` where a phone on the same Wi-Fi
 * can submit a YouTube Music `Cookie` header without typing passwords on a TV remote.
 */
class TvLoginServer(
    private val onCookieReceived: (String) -> Unit,
) {
    private val running = AtomicBoolean(false)
    private var serverSocket: ServerSocket? = null

    fun start(): String? {
        if (running.getAndSet(true)) return currentUrl()
        val ip = findLanIpv4() ?: run {
            running.set(false)
            return null
        }
        val socket = ServerSocket(0)
        serverSocket = socket
        val url = "http://$ip:${socket.localPort}/"

        thread(name = "ytm-tv-login", isDaemon = true) {
            while (running.get() && !socket.isClosed) {
                val client = runCatching { socket.accept() }.getOrNull() ?: break
                runCatching {
                    client.use { conn ->
                        val reader = BufferedReader(InputStreamReader(conn.getInputStream(), StandardCharsets.UTF_8))
                        val requestLine = reader.readLine().orEmpty()
                        var contentLength = 0
                        while (true) {
                            val header = reader.readLine() ?: break
                            if (header.isEmpty()) break
                            if (header.startsWith("Content-Length:", ignoreCase = true)) {
                                contentLength = header.substringAfter(':').trim().toIntOrNull() ?: 0
                            }
                        }

                        val out = OutputStreamWriter(conn.getOutputStream(), StandardCharsets.UTF_8)
                        if (requestLine.startsWith("POST ")) {
                            val buf = CharArray(contentLength.coerceIn(0, 65_536))
                            var read = 0
                            while (read < buf.size) {
                                val n = reader.read(buf, read, buf.size - read)
                                if (n <= 0) break
                                read += n
                            }
                            val body = String(buf, 0, read)
                            val cookie = parseFormCookie(body)
                            if (cookie.contains("SAPISID=")) {
                                writeHtml(out, "200 OK", SUCCESS_HTML)
                                onCookieReceived(cookie)
                            } else {
                                writeHtml(out, "400 Bad Request", ERROR_HTML)
                            }
                        } else {
                            writeHtml(out, "200 OK", FORM_HTML)
                        }
                        out.flush()
                    }
                }
            }
        }
        return url
    }

    private fun currentUrl(): String? {
        val port = serverSocket?.localPort ?: return null
        val ip = findLanIpv4() ?: return null
        return "http://$ip:$port/"
    }

    fun stop() {
        running.set(false)
        runCatching { serverSocket?.close() }
        serverSocket = null
    }

    private fun parseFormCookie(body: String): String {
        val raw = body.split('&')
            .firstOrNull { it.startsWith("cookie=") }
            ?.substringAfter("cookie=")
            .orEmpty()
        return URLDecoder.decode(raw, "UTF-8").trim()
    }

    private fun writeHtml(out: OutputStreamWriter, status: String, html: String) {
        val bytes = html.toByteArray(StandardCharsets.UTF_8)
        out.write("HTTP/1.1 $status\r\n")
        out.write("Content-Type: text/html; charset=utf-8\r\n")
        out.write("Content-Length: ${bytes.size}\r\n")
        out.write("Connection: close\r\n\r\n")
        out.write(html)
    }

    private fun findLanIpv4(): String? =
        runCatching {
            val ifaces = NetworkInterface.getNetworkInterfaces() ?: return null
            while (ifaces.hasMoreElements()) {
                val iface = ifaces.nextElement()
                if (!iface.isUp || iface.isLoopback) continue
                val addrs = iface.inetAddresses
                while (addrs.hasMoreElements()) {
                    val addr = addrs.nextElement()
                    if (addr is Inet4Address && !addr.isLoopbackAddress && addr.isSiteLocalAddress) {
                        return addr.hostAddress
                    }
                }
            }
            null
        }.getOrNull()

    companion object {
        fun generateQrBitmap(content: String, sizePx: Int = 360): Bitmap? =
            runCatching {
                val matrix = QRCodeWriter().encode(content, BarcodeFormat.QR_CODE, sizePx, sizePx)
                val bmp = Bitmap.createBitmap(sizePx, sizePx, Bitmap.Config.ARGB_8888)
                for (x in 0 until sizePx) {
                    for (y in 0 until sizePx) {
                        bmp.setPixel(x, y, if (matrix[x, y]) Color.BLACK else Color.WHITE)
                    }
                }
                bmp
            }.getOrNull()

        private val FORM_HTML = """
            <!doctype html>
            <html><head><meta name="viewport" content="width=device-width,initial-scale=1">
            <title>ytm-rs TV Sign-In</title>
            <style>
              body{background:#0c0a0e;color:#f2f0f5;font-family:sans-serif;padding:24px;max-width:520px;margin:auto}
              textarea{width:100%;height:140px;background:#18141e;color:#f2f0f5;border:1px solid #332d3d;border-radius:10px;padding:12px;box-sizing:border-box}
              button{margin-top:12px;background:#ff3048;color:#fff;border:none;padding:12px 20px;border-radius:10px;font-size:16px;font-weight:600;width:100%}
              p{color:#b2acba;font-size:14px;line-height:1.5}
            </style></head><body>
            <h2>ytm-rs Android TV Sign-In</h2>
            <p>Paste your <code>music.youtube.com</code> Cookie header (must include <code>SAPISID=...</code>) to link your account to this TV.</p>
            <form method="post"><textarea name="cookie" placeholder="SAPISID=...; ..."></textarea><button type="submit">Send Session to TV</button></form>
            </body></html>
        """.trimIndent()

        private val SUCCESS_HTML = """
            <!doctype html><html><body style="background:#0c0a0e;color:#f2f0f5;font-family:sans-serif;padding:32px;text-align:center">
            <h2>Connected!</h2><p>You can close this page and return to your TV.</p></body></html>
        """.trimIndent()

        private val ERROR_HTML = """
            <!doctype html><html><body style="background:#0c0a0e;color:#f2f0f5;font-family:sans-serif;padding:32px;text-align:center">
            <h2>Missing SAPISID cookie</h2><p>Go back and paste the full Cookie header from music.youtube.com.</p></body></html>
        """.trimIndent()
    }
}
