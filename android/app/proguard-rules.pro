# Health Connect records are read reflectively by the client in places; keep them whole.
-keep class androidx.health.connect.client.** { *; }
-dontwarn org.json.**

# the page calls these by name
-keepclassmembers class zenko.phone.Bridge { @android.webkit.JavascriptInterface <methods>; }
