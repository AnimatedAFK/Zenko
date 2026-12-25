# Zenko phone

The Zenko Shrine website as an Android app: `website/` is packed into the APK and shown in a WebView
(`ui/MainActivity.kt`), so whatever the website has is here, with the same look. `Bridge.kt` is `window.ZenkoApp`, the
phone's own part: reminders that ring with the app closed, the bedside clock and screen saver, Health Connect, the
code scanner and Ask Zenko. The page's side of it is `website/js/phone.js`.

- `core/`: plain Kotlin, tested anywhere (`./gradlew :core:test`): the sealed message format shared with
  `RUST_REWRITE/crates/zenko-desktop/src/phone.rs` (a test vector is checked on both sides), the plan, the
  reminder times and the small answers.
- `app/`: the Android app. Needs the Android SDK; CI builds it (`.github/workflows/android.yml`).

Sync: the laptop and phone share a private ntfy.sh topic pair and an AES-256-GCM key, both inside the pairing
QR code the laptop shows (type `pair phone` in Zenko's chat). Nothing readable goes through ntfy. The page keeps the shared copy
(`website/js/relay.js` with `phonesync.rs` on the laptop); this app's own worker only fetches the plan for the alarms.
ntfy.sh allows 250 messages a day per network, so nothing may poll by sending.

Releasing: raise `version` and `code` in `version.properties`, add notes to `CHANGES.md`, build, sign the APK with the
permanent key (never in this repo) and commit it as `website/app/Zenko.apk` with the same numbers in
`website/app/version.json`. The website serves it, the app offers it as an update, and CI attaches that same file to
the `phone-v*` pre-release. CI's own APK has a throwaway key and is only a check that everything builds.
