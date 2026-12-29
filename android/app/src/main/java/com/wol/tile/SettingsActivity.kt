package com.wol.tile

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import androidx.preference.Preference
import androidx.preference.PreferenceFragmentCompat

class SettingsActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) {
            supportFragmentManager
                .beginTransaction()
                .replace(android.R.id.content, SettingsFragment())
                .commit()
        }
    }
}

class SettingsFragment : PreferenceFragmentCompat() {
    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        setPreferencesFromResource(R.xml.preferences, rootKey)

        val copyPref = findPreference<Preference>("copy_public_key")
        val sharePref = findPreference<Preference>("share_public_key")
        val regenPref = findPreference<Preference>("regenerate_key")

        fun refreshKeyPreview() {
            val key = KeyManager.getPublicKeyBase64()
            val preview = if (key.length > 24) "${key.take(16)}...${key.takeLast(8)}" else key
            copyPref?.summary = preview
        }

        refreshKeyPreview()

        copyPref?.setOnPreferenceClickListener {
            val key = KeyManager.getPublicKeyBase64()
            val cm = requireContext().getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            cm.setPrimaryClip(ClipData.newPlainText("WoL Public Key", key))
            Toast.makeText(requireContext(), "Public key copied", Toast.LENGTH_SHORT).show()
            true
        }

        sharePref?.setOnPreferenceClickListener {
            val key = KeyManager.getPublicKeyBase64()
            val intent = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_TEXT, key)
            }
            startActivity(Intent.createChooser(intent, "Share public key"))
            true
        }

        regenPref?.setOnPreferenceClickListener {
            AlertDialog.Builder(requireContext())
                .setTitle("Regenerate key?")
                .setMessage("The old key will stop working until you update config.toml with the new public key.")
                .setPositiveButton("Regenerate") { _, _ ->
                    KeyManager.regenerateKeyPair()
                    refreshKeyPreview()
                    Toast.makeText(requireContext(), "New key generated", Toast.LENGTH_SHORT).show()
                }
                .setNegativeButton("Cancel", null)
                .show()
            true
        }
    }
}
