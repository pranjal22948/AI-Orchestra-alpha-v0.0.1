package dev.aiorchestra.mobile.data

enum class OperatingPrivacyMode(val label: String, val allowLaptop: Boolean, val allowCloud: Boolean) {
    STRICT_OFFLINE("Strict Offline", false, false),
    PHONE_ONLY("Phone Only", false, false),
    PHONE_FIRST("Phone First", true, false),
    AUTOMATIC("Automatic", true, false),
    LAPTOP_ASSISTED("Laptop Assisted", true, false),
    CLOUD_ASSISTED("Cloud Assisted", true, true)
}

enum class PersonalityPreset(val label: String, val systemDirective: String) {
    PROFESSIONAL("Professional", "Respond clearly, accurately, and professionally."),
    COMPOSED("Composed", "Respond calmly, concisely, and thoughtfully, inspired by a refined personal assistant."),
    FRIENDLY("Friendly", "Respond warmly, helpfully, and conversationally."),
    TECHNICAL("Technical", "Respond with precise technical detail and verified metrics."),
    CONCISE("Concise", "Keep answers extremely brief — ideally one sentence."),
    WITTY("Witty", "Respond accurately with subtle, tasteful wit."),
    CUSTOM("Custom", "")
}

data class JarvisSettings(
    val assistantName: String = "Orchestra",
    val preset: PersonalityPreset = PersonalityPreset.COMPOSED,
    val customDirective: String = "",
    val privacyMode: OperatingPrivacyMode = OperatingPrivacyMode.PHONE_FIRST,
    val speechLanguageTag: String = "en-US",
    val speechRate: Float = 1.0f,
    val speechPitch: Float = 0.96f,
    val autoSpeakReplies: Boolean = false,
    val reducedMotion: Boolean = false
) {
    /**
     * System prompt for local LLMs. Personality is kept strictly separate from
     * security/authorization policy — it can never bypass permissions or offline rules.
     */
    fun buildSystemPrompt(): String {
        val style = if (preset == PersonalityPreset.CUSTOM && customDirective.isNotBlank()) {
            customDirective.trim().take(240)
        } else {
            preset.systemDirective
        }
        return "You are $assistantName, a private on-device assistant running on Pixel 10 Tensor G5. $style"
    }
}
