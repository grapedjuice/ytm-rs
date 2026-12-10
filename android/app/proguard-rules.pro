-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod

# UniFFI + JNA native FFI bridge (must preserve class/field names & Structure layouts)
-keep class com.sun.jna.** { *; }
-keep class * extends com.sun.jna.Structure { *; }
-keep class * implements com.sun.jna.Library { *; }
-keep class * implements com.sun.jna.Callback { *; }
-keep class uniffi.** { *; }
-dontwarn com.sun.jna.**
-dontwarn java.awt.**
-dontwarn org.slf4j.**

# WebView JavaScript interfaces
-keepclassmembers class com.ytmrs.android.auth.WebViewLoginActivity** {
    @android.webkit.JavascriptInterface <methods>;
}
