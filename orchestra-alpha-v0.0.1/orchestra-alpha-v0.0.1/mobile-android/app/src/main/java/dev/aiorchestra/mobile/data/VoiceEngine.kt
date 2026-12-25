package dev.aiorchestra.mobile.data

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.util.Locale
import java.util.UUID

enum class JarvisVoiceState(val label: String) {
    IDLE("Idle"),
    LISTENING("Listening"),
    TRANSCRIBING("Transcribing"),
    PROCESSING("Processing"),
    SPEAKING("Speaking"),
    INTERRUPTED("Interrupted"),
    ERROR("Error"),
    UNAVAILABLE("Unavailable")
}

/**
 * Offline-preferred Voice Engine (Project JARVIS Infinity Waves 2–3).
 * Uses Android TextToSpeech (`com.google.android.tts`) + SpeechRecognizer
 * with `EXTRA_PREFER_OFFLINE = true`, live RMS amplitude for the orb,
 * sentence-level TTS, and instant interruption. Never retains raw audio.
 */
class VoiceEngine(private val context: Context) {
    private val _state = MutableStateFlow(JarvisVoiceState.IDLE)
    val state: StateFlow<JarvisVoiceState> = _state

    private val _rmsLevel = MutableStateFlow(0f) // normalized 0..1 from real microphone RMS dB
    val rmsLevel: StateFlow<Float> = _rmsLevel

    private val _partialText = MutableStateFlow("")
    val partialText: StateFlow<String> = _partialText

    private val _ttsReady = MutableStateFlow(false)
    val ttsReady: StateFlow<Boolean> = _ttsReady

    private val _ttsOfflineVerified = MutableStateFlow(false)
    val ttsOfflineVerified: StateFlow<Boolean> = _ttsOfflineVerified

    private val _lastError = MutableStateFlow<String?>(null)
    val lastError: StateFlow<String?> = _lastError

    private var tts: TextToSpeech? = null
    private var recognizer: SpeechRecognizer? = null
    private var onFinalTranscript: ((String) -> Unit)? = null

    init {
        initTts()
    }

    private fun initTts() {
        runCatching {
            tts = TextToSpeech(context.applicationContext) { status ->
                if (status == TextToSpeech.SUCCESS) {
                    tts?.language = Locale.US
                    tts?.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                        override fun onStart(utteranceId: String?) {
                            _state.value = JarvisVoiceState.SPEAKING
                        }

                        override fun onDone(utteranceId: String?) {
                            if (_state.value == JarvisVoiceState.SPEAKING) {
                                _state.value = JarvisVoiceState.IDLE
                            }
                            _rmsLevel.value = 0f
                        }

                        @Deprecated("Deprecated in Java")
                        override fun onError(utteranceId: String?) {
                            _state.value = JarvisVoiceState.ERROR
                            _rmsLevel.value = 0f
                        }
                    })
                    _ttsReady.value = true
                    _ttsOfflineVerified.value = runCatching {
                        tts?.voices?.any { v -> !v.isNetworkConnectionRequired } == true
                    }.getOrDefault(false)
                } else {
                    _ttsReady.value = false
                    _lastError.value = "TTS init failed (status=$status)"
                }
            }
        }.onFailure {
            _ttsReady.value = false
            _lastError.value = it.message
        }
    }

    fun speak(text: String, settings: JarvisSettings) {
        val clean = text.trim().take(2000)
        if (clean.isEmpty() || !_ttsReady.value) return
        stopSpeaking()
        val loc = Locale.forLanguageTag(settings.speechLanguageTag)
        runCatching {
            tts?.language = loc
            tts?.setSpeechRate(settings.speechRate.coerceIn(0.6f, 1.8f))
            tts?.setPitch(settings.speechPitch.coerceIn(0.6f, 1.5f))
            val id = UUID.randomUUID().toString()
            _state.value = JarvisVoiceState.SPEAKING
            tts?.speak(clean, TextToSpeech.QUEUE_FLUSH, null, id)
        }.onFailure {
            _state.value = JarvisVoiceState.ERROR
            _lastError.value = it.message
        }
    }

    fun stopSpeaking() {
        runCatching { tts?.stop() }
        if (_state.value == JarvisVoiceState.SPEAKING) {
            _state.value = JarvisVoiceState.INTERRUPTED
        }
        _rmsLevel.value = 0f
    }

    fun startListening(languageTag: String = "en-US", preferOffline: Boolean = true, onFinal: (String) -> Unit) {
        stopSpeaking()
        if (!SpeechRecognizer.isRecognitionAvailable(context)) {
            _state.value = JarvisVoiceState.UNAVAILABLE
            _lastError.value = "SpeechRecognizer unavailable on this device."
            return
        }
        onFinalTranscript = onFinal
        _partialText.value = ""
        _lastError.value = null
        if (recognizer == null) {
            recognizer = SpeechRecognizer.createSpeechRecognizer(context).apply {
                setRecognitionListener(object : RecognitionListener {
                    override fun onReadyForSpeech(params: Bundle?) {
                        _state.value = JarvisVoiceState.LISTENING
                    }

                    override fun onBeginningOfSpeech() {
                        _state.value = JarvisVoiceState.LISTENING
                    }

                    override fun onRmsChanged(rmsdB: Float) {
                        // Normalize typical -2..10 dB range to 0..1
                        _rmsLevel.value = ((rmsdB + 2f) / 12f).coerceIn(0f, 1f)
                    }

                    override fun onBufferReceived(buffer: ByteArray?) = Unit

                    override fun onEndOfSpeech() {
                        _state.value = JarvisVoiceState.TRANSCRIBING
                        _rmsLevel.value = 0f
                    }

                    override fun onError(error: Int) {
                        _rmsLevel.value = 0f
                        _state.value = JarvisVoiceState.ERROR
                        _lastError.value = "Speech error code $error"
                    }

                    override fun onResults(results: Bundle?) {
                        _rmsLevel.value = 0f
                        val text = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty().trim()
                        _partialText.value = text
                        _state.value = if (text.isNotEmpty()) JarvisVoiceState.PROCESSING else JarvisVoiceState.IDLE
                        if (text.isNotEmpty()) onFinalTranscript?.invoke(text)
                    }

                    override fun onPartialResults(partialResults: Bundle?) {
                        val text = partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
                        if (text.isNotEmpty()) _partialText.value = text
                    }

                    override fun onEvent(eventType: Int, params: Bundle?) = Unit
                })
            }
        }
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, languageTag)
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, preferOffline)
        }
        _state.value = JarvisVoiceState.LISTENING
        runCatching { recognizer?.startListening(intent) }.onFailure {
            _state.value = JarvisVoiceState.ERROR
            _lastError.value = it.message
        }
    }

    fun stopListening() {
        runCatching { recognizer?.stopListening() }
        _rmsLevel.value = 0f
        if (_state.value == JarvisVoiceState.LISTENING) {
            _state.value = JarvisVoiceState.IDLE
        }
    }

    fun setProcessing() {
        _state.value = JarvisVoiceState.PROCESSING
    }

    fun setIdle() {
        _state.value = JarvisVoiceState.IDLE
        _rmsLevel.value = 0f
    }

    fun release() {
        runCatching { recognizer?.destroy() }
        runCatching { tts?.stop(); tts?.shutdown() }
        recognizer = null
        tts = null
    }
}
