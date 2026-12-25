# Keep Kotlin reflection / Compose metadata safe under R8 shrinking
-keepattributes *Annotation*
-dontwarn kotlin.jvm.functions.**
-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.** { *; }
-dontwarn com.google.android.apps.aicore.**
-dontwarn com.google.mlkit.**
