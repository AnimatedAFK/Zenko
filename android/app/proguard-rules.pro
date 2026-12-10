# Health Connect records are read reflectively by the client in places; keep them whole.
-keep class androidx.health.connect.client.** { *; }
-dontwarn org.json.**
