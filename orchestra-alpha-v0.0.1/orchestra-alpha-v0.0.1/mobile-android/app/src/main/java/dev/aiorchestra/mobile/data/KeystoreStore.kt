package dev.aiorchestra.mobile.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

data class ChatEntry(
    val id: String,
    val role: String,
    val content: String,
    val backend: String = "",
    val verification: String = "",
    val tokensUsed: Long = 0,
    val durationMs: Long = 0
)

/**
 * Android Keystore (AES-256-GCM) protected pairing token storage + local offline history.
 * Raw Bearer tokens are NEVER written to SharedPreferences in plaintext.
 */
class KeystoreStore(context: Context) {
    private val prefs = context.getSharedPreferences("orchestra_mobile_store", Context.MODE_PRIVATE)
    private val keyAlias = "orchestra_pairing_aes_key"

    private fun getOrCreateKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val existing = ks.getKey(keyAlias, null) as? SecretKey
        if (existing != null) return existing
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(
            keyAlias,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        gen.init(spec)
        return gen.generateKey()
    }

    fun savePairingToken(token: String) {
        if (token.isBlank()) {
            prefs.edit().remove("tok_ct").remove("tok_iv").apply()
            return
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val ct = cipher.doFinal(token.trim().toByteArray(Charsets.UTF_8))
        prefs.edit()
            .putString("tok_ct", Base64.encodeToString(ct, Base64.NO_WRAP))
            .putString("tok_iv", Base64.encodeToString(cipher.iv, Base64.NO_WRAP))
            .apply()
    }

    fun loadPairingToken(): String {
        val ctB64 = prefs.getString("tok_ct", null) ?: return ""
        val ivB64 = prefs.getString("tok_iv", null) ?: return ""
        return try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            val iv = Base64.decode(ivB64, Base64.NO_WRAP)
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(128, iv))
            String(cipher.doFinal(Base64.decode(ctB64, Base64.NO_WRAP)), Charsets.UTF_8)
        } catch (_: Exception) {
            ""
        }
    }

    /** SEC-03: Hardware-backed AndroidKeyStore AES-256-GCM storage for wireless mesh credentials. */
    fun saveEncryptedMeshTrust(json: String) {
        if (json.isBlank()) {
            prefs.edit().remove("mesh_trust_ct").remove("mesh_trust_iv").apply()
            return
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val ct = cipher.doFinal(json.toByteArray(Charsets.UTF_8))
        prefs.edit()
            .putString("mesh_trust_ct", Base64.encodeToString(ct, Base64.NO_WRAP))
            .putString("mesh_trust_iv", Base64.encodeToString(cipher.iv, Base64.NO_WRAP))
            .apply()
    }

    fun loadEncryptedMeshTrust(): String {
        val ctB64 = prefs.getString("mesh_trust_ct", null) ?: return ""
        val ivB64 = prefs.getString("mesh_trust_iv", null) ?: return ""
        return try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            val iv = Base64.decode(ivB64, Base64.NO_WRAP)
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(128, iv))
            String(cipher.doFinal(Base64.decode(ctB64, Base64.NO_WRAP)), Charsets.UTF_8)
        } catch (_: Exception) {
            ""
        }
    }

    fun saveDynamicColor(enabled: Boolean) {
        prefs.edit().putBoolean("dynamic_color", enabled).apply()
    }

    fun loadDynamicColor(): Boolean = prefs.getBoolean("dynamic_color", true)

    fun saveDarkMode(dark: Boolean) {
        prefs.edit().putBoolean("dark_mode", dark).apply()
    }

    fun loadDarkMode(): Boolean = prefs.getBoolean("dark_mode", true)

    fun saveMessages(messages: List<ChatEntry>) {
        val arr = JSONArray()
        for (m in messages.takeLast(60)) {
            arr.put(
                JSONObject()
                    .put("id", m.id)
                    .put("role", m.role)
                    .put("content", m.content)
                    .put("backend", m.backend)
                    .put("verification", m.verification)
                    .put("tokensUsed", m.tokensUsed)
                    .put("durationMs", m.durationMs)
            )
        }
        prefs.edit().putString("offline_messages", arr.toString()).apply()
    }

    fun loadMessages(): List<ChatEntry> {
        val raw = prefs.getString("offline_messages", null) ?: return emptyList()
        return try {
            val arr = JSONArray(raw)
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                ChatEntry(
                    id = o.optString("id"),
                    role = o.optString("role"),
                    content = o.optString("content"),
                    backend = o.optString("backend"),
                    verification = o.optString("verification"),
                    tokensUsed = o.optLong("tokensUsed"),
                    durationMs = o.optLong("durationMs")
                )
            }
        } catch (_: Exception) {
            emptyList()
        }
    }

    fun clearHistory() {
        prefs.edit().remove("offline_messages").apply()
    }

    fun saveNanoConfig(cfg: NanoLabConfig) {
        prefs.edit()
            .putString("nano_profile", cfg.profile)
            .putInt("nano_threads", cfg.cpuThreads)
            .putInt("nano_gpu_layers", cfg.gpuLayers)
            .putInt("nano_ctx", cfg.contextLength)
            .putInt("nano_batt_floor", cfg.batteryFloorPct)
            .putBoolean("nano_thermal", cfg.thermalAutoThrottle)
            .putBoolean("nano_gpu", cfg.gpuEnabled)
            .putBoolean("nano_gemini", cfg.geminiNanoEnabled)
            .apply()
    }

    fun loadNanoConfig(): NanoLabConfig = NanoLabConfig(
        profile = prefs.getString("nano_profile", "Automatic") ?: "Automatic",
        cpuThreads = prefs.getInt("nano_threads", 4).coerceIn(1, 8),
        gpuLayers = prefs.getInt("nano_gpu_layers", 0).coerceIn(0, 28),
        contextLength = prefs.getInt("nano_ctx", 2048),
        batteryFloorPct = prefs.getInt("nano_batt_floor", 20),
        thermalAutoThrottle = prefs.getBoolean("nano_thermal", true),
        gpuEnabled = prefs.getBoolean("nano_gpu", true),
        geminiNanoEnabled = prefs.getBoolean("nano_gemini", true)
    )

    fun saveJarvisSettings(s: JarvisSettings) {
        prefs.edit()
            .putString("jarvis_name", s.assistantName.take(32))
            .putString("jarvis_preset", s.preset.name)
            .putString("jarvis_custom", s.customDirective.take(240))
            .putString("jarvis_privacy", s.privacyMode.name)
            .putString("jarvis_lang", s.speechLanguageTag)
            .putFloat("jarvis_rate", s.speechRate)
            .putFloat("jarvis_pitch", s.speechPitch)
            .putBoolean("jarvis_autospeak", s.autoSpeakReplies)
            .putBoolean("jarvis_reduced_motion", s.reducedMotion)
            .apply()
    }

    fun loadJarvisSettings(): JarvisSettings {
        val preset = runCatching {
            PersonalityPreset.valueOf(prefs.getString("jarvis_preset", PersonalityPreset.COMPOSED.name)!!)
        }.getOrDefault(PersonalityPreset.COMPOSED)
        val privacy = runCatching {
            OperatingPrivacyMode.valueOf(prefs.getString("jarvis_privacy", OperatingPrivacyMode.PHONE_FIRST.name)!!)
        }.getOrDefault(OperatingPrivacyMode.PHONE_FIRST)
        return JarvisSettings(
            assistantName = prefs.getString("jarvis_name", "Orchestra") ?: "Orchestra",
            preset = preset,
            customDirective = prefs.getString("jarvis_custom", "") ?: "",
            privacyMode = privacy,
            speechLanguageTag = prefs.getString("jarvis_lang", "en-US") ?: "en-US",
            speechRate = prefs.getFloat("jarvis_rate", 1.0f),
            speechPitch = prefs.getFloat("jarvis_pitch", 0.96f),
            autoSpeakReplies = prefs.getBoolean("jarvis_autospeak", false),
            reducedMotion = prefs.getBoolean("jarvis_reduced_motion", false)
        )
    }
}
