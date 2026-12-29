package com.wol.tile

import android.util.Base64
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.SecureRandom

object WolClient {
    private const val TIMEOUT_MS = 5000
    private val rng = SecureRandom()

    fun wake(endpointUrl: String, target: String): Result<Unit> = runCatching {
        val base = endpointUrl.trim().trimEnd('/')
        require(base.startsWith("http://") || base.startsWith("https://")) {
            "URL must start with http:// or https://"
        }

        val timestamp = System.currentTimeMillis() / 1000L
        val nonceBytes = ByteArray(16).also { rng.nextBytes(it) }
        val nonce = Base64.encodeToString(nonceBytes, Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING)

        val signature = KeyManager.signBase64("$timestamp:$nonce:$target".toByteArray(Charsets.UTF_8))
        val wakePayload = JSONObject().apply {
            put("target", target)
            put("timestamp", timestamp)
            put("nonce", nonce)
            put("signature", signature)
        }.toString()

        postJson("$base/wake", wakePayload)
    }

    private fun postJson(urlStr: String, body: String): String {
        val conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            connectTimeout = TIMEOUT_MS
            readTimeout = TIMEOUT_MS
            doOutput = true
            setRequestProperty("Content-Type", "application/json")
        }
        try {
            conn.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader()?.use { it.readText() }.orEmpty()
            if (code !in 200..299) {
                val errMsg = runCatching { JSONObject(text).optString("error") }
                    .getOrNull()
                    ?.takeIf { it.isNotBlank() }
                    ?: "HTTP $code"
                throw IOException(errMsg)
            }
            return text
        } finally {
            conn.disconnect()
        }
    }
}
