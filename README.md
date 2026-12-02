# neyhra chat — aplikasi Android (APK)

Aplikasi Android native (Rust + Slint, bukan WebView) yang terhubung ke **server Node.js neyhra-chat yang sudah jalan di VPS**
(`https://neyhraplayground.my.id`). Server lama TIDAK diganti dan TIDAK diubah sama sekali — APK memakai endpoint yang sudah ada:

| Fitur di APK | Endpoint server Node |
|---|---|
| Login / daftar | `POST /api/auth/login`, `POST /api/auth/register` |
| Daftar karakter + avatar | `GET /api/chars` |
| Chat AI 1-lawan-1 (+ EXP hubungan) | `POST /api/chat` |
| Chat Global | `POST /api/gc/history`, `/api/gc/send` |

Akun, karakter, dan data web = sama dengan APK (login akun yang sama).

Alamat server dikunci di `apk/src/lib.rs` (`SERVER_URL`). Ganti di situ kalau domain berubah.

## Build APK (tanpa Android Studio) — GitHub Actions

1. Push folder ini ke repo GitHub (private boleh).
2. Tab **Actions** → workflow `build-apk` (atau *Run workflow*).
3. Setelah ±10-15 menit, unduh **neyhra-chat.apk** dari *Artifacts*, install di HP (izinkan "sumber tidak dikenal").

Build manual: lihat `.github/workflows/apk.yml` (Rust, JDK 17, Android SDK+NDK, `cargo apk2 build --release --target aarch64-linux-android --lib`).
