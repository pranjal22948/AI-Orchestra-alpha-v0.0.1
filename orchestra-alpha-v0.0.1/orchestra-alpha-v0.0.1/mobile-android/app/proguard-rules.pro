# Keep Kotlin reflection / Compose metadata safe under R8 shrinking
-keepattributes *Annotation*
-dontwarn kotlin.jvm.functions.**
-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.** { *; }
-dontwarn com.google.android.apps.aicore.**
-dontwarn com.google.mlkit.**

# Keep JNI entry points and callback signatures for in-process llama.cpp + Vulkan
-keep class dev.aiorchestra.mobile.data.LlamaNativeEngine { *; }
-keep interface dev.aiorchestra.mobile.data.LlamaTokenCallback { *; }
-keep class * implements dev.aiorchestra.mobile.data.LlamaTokenCallback { *; }
