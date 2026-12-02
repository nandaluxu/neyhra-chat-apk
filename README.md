# neyhra chat — aplikasi Android (Rust + Slint)

Klien Android native untuk server neyhra-chat (`https://neyhraplayground.my.id`).
Logika dan UI 100% Rust (Slint). Server TIDAK diubah.

## Struktur
- `src/`, `ui/app.slint` — aplikasi Rust (login, daftar karakter, chat AI, chat global).
- `android/` — pembungkus Gradle standar: `LauncherActivity` (cek library + tampilkan laporan crash
  di layar) → `MainActivity` (NativeActivity yang memuat `libneyhra.so`).
- `.github/workflows/apk.yaml` — build otomatis di GitHub Actions.

## Build
Push ke GitHub → tab **Actions** → `build-apk` → unduh artifact **neyhra-chat.apk**.

Penting: tanpa secret `KEYSTORE_B64`/`KEYSTORE_PASS`, tiap build memakai keystore baru, jadi
**hapus-instal versi lama dulu** sebelum memasang APK baru (kalau tidak, "aplikasi tidak terpasang").
Buat keystore tetap sekali saja:
`keytool -genkeypair -keystore neyhra.keystore -alias neyhra -keyalg RSA -keysize 2048 -validity 10000`
lalu simpan `base64 -w0 neyhra.keystore` ke secret `KEYSTORE_B64` dan password-nya ke `KEYSTORE_PASS`
(password store dan key harus sama).

## Kalau app berhenti tiba-tiba
Buka lagi aplikasinya: layar laporan akan muncul (penyebab crash Java/Rust/native + info HP).
Tekan **Salin laporan** dan kirim teksnya.

## Desktop (pengembangan)
`cargo run` (data di `./data-apk`).
