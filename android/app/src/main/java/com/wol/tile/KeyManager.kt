package com.wol.tile

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.Signature
import java.security.spec.ECGenParameterSpec

object KeyManager {
    private const val ANDROID_KEYSTORE = "AndroidKeyStore"
    private const val KEY_ALIAS = "wol_ec_p256"

    private fun keyStore(): KeyStore =
        KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }

    fun ensureKeyPair() {
        val ks = keyStore()
        if (!ks.containsAlias(KEY_ALIAS)) {
            generateKeyPair()
        }
    }

    fun regenerateKeyPair() {
        val ks = keyStore()
        if (ks.containsAlias(KEY_ALIAS)) {
            ks.deleteEntry(KEY_ALIAS)
        }
        generateKeyPair()
    }

    private fun generateKeyPair() {
        val spec = KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .build()
        val kpg = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, ANDROID_KEYSTORE)
        kpg.initialize(spec)
        kpg.generateKeyPair()
    }

    fun getPublicKeyBase64(): String {
        ensureKeyPair()
        val cert = keyStore().getCertificate(KEY_ALIAS)
            ?: error("Missing certificate for $KEY_ALIAS")
        return Base64.encodeToString(cert.publicKey.encoded, Base64.NO_WRAP)
    }

    fun signBase64(payload: ByteArray): String {
        ensureKeyPair()
        val entry = keyStore().getEntry(KEY_ALIAS, null) as? KeyStore.PrivateKeyEntry
            ?: error("Missing private key for $KEY_ALIAS")
        val sig = Signature.getInstance("SHA256withECDSA").apply {
            initSign(entry.privateKey)
            update(payload)
        }.sign()
        return Base64.encodeToString(sig, Base64.NO_WRAP)
    }
}
