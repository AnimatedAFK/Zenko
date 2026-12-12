# Zenko phone

A slim second screen and remote for ZenkoRust on the laptop, not a second Zenko: the Now tab starts, pauses,
finishes and stops focus sessions, breaks and lock-in on the laptop (core/Remote.kt; laptop side in phone.rs
`phone_command`), plus a bedside clock while charging, today's emas, blocks and deadlines with reminders, the
Fitbit's data from Health Connect, and small questions.
It follows the zenkoshrine website's look (seal, wordmark, fonts, colours).

- `core/`: plain Kotlin, tested anywhere (`./gradlew :core:test`): the sealed message format shared with
  `RUST_REWRITE/crates/zenko-desktop/src/phone.rs` (a test vector is checked on both sides), the plan, the
  reminder times and the small answers.
- `app/`: the Android app (Compose). Needs the Android SDK; CI builds it (`.github/workflows/android.yml`).

Sync: the laptop and phone share a private ntfy.sh topic pair and an AES-256-GCM key, both inside the pairing
QR code the laptop shows (type `pair phone` in Zenko's chat). Nothing readable goes through ntfy.

Signing: CI signs with the repository secrets `ZENKO_KEYSTORE_B64` + `ZENKO_KEYSTORE_PASSWORD` when they exist.
Without them each build has its own throwaway key, so a newer APK may need the old one uninstalled first.
