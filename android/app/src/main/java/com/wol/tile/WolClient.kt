package com.wol.tile

import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

object WolClient {
    private const val TIMEOUT_MS = 5000

    fun wake(endpointUrl: String, target: String): Result<Unit> = runCatching {
        val base = endpointUrl.trim().trimEnd('/')
        require(base.startsWith("http://") || base.startsWith("https://")) {
            "URL must start with http:// or https://"
        }

        val challengeBody = postJson("$base/challenge", "{}")
        val challenge = JSONObject(challengeBody).getString("challenge")

        val signature = KeyManager.signBase64("$challenge:$target".toByteArray(Charsets.UTF_8))
        val wakePayload = JSONObject().apply {
            put("target", target)
            put("challenge", challenge)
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
