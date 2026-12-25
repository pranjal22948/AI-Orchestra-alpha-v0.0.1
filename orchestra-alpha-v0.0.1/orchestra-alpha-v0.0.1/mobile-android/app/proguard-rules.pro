# Keep Kotlin reflection / Compose metadata safe under R8 shrinking
-keepattributes *Annotation*
-dontwarn kotlin.jvm.functions.**
