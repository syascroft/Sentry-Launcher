# Sentry Launcher 0.2.2

Launcher komunitas untuk Windows x64 yang dibuat dengan Rust dan Tauri. Buat instance Minecraft Java terpisah, pilih versi dan loader, kelola mod serta modpack dari Modrinth, atau buka Minecraft for Windows yang sudah terpasang.

**Status login langsung** — Versi ini memerlukan Client ID Sentry yang disetujui untuk akses layanan Minecraft Java. Pendaftaran dan persetujuan masih tertunda. Login akun asli dan peluncuran Java dari Sentry belum terverifikasi.

## Cara cepat bermain di Windows

Klik **Mainkan** di tab Java lalu buka **Minecraft Launcher**. Jika muncul **Pasang Minecraft Launcher**, klik **Unduh dari Minecraft.net**, jalankan pemasang Windows, lalu klik **Periksa dan buka** di Sentry. Masuk ke akun Microsoft dan pilih **Play** di launcher resmi. Sentry mengingat pilihan klien setelah terdeteksi.

Minecraft Launcher memakai profil dan modnya sendiri. Saat memilih instance koleksi Sentry, tombol **Atur login langsung Sentry** membuka pengaturan akses Java yang dijelaskan di bawah.

Sentry adalah launcher komunitas pengguna Windows x64. Rust mengelola unduhan, autentikasi, berkas, dan peluncuran. Tauri menampilkan antarmuka HTML, CSS, dan JavaScript memakai Microsoft Edge WebView2. Paket tidak menyertakan Minecraft, Java, akun, atau klien pihak ketiga.

## Memulai

1. Buka **Sentry Launcher.exe** di Windows 10 atau 11 x64. Jika WebView2 belum tersedia, pasang [WebView2 Runtime dari Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/).
2. Klik **Buat instance** untuk memilih nama, mod loader, versi game, versi loader, dan sampul. Tiga profil awal juga bisa langsung dipilih. Game belum diunduh ketika profil dibuat.
3. Untuk menggunakan profil resmi, pilih **Minecraft Launcher**. Untuk menjalankan instance Java di Sentry, ikuti bagian konfigurasi aplikasi di bawah.
4. Sediakan koneksi internet dan ruang untuk runtime Java, pustaka, serta aset game. Tersedianya versi dalam daftar tidak menjamin semua kombinasi game dan loader dapat dijalankan.
5. Untuk **Bedrock Edition**, pasang Minecraft for Windows dan masuk dengan akun yang memiliki akses. Pilih Bedrock Edition lalu Mainkan. Sentry memanggil protokol Windows `minecraft://`. Pembaruan, skin, add-on dan Marketplace dikelola oleh Bedrock.

Prism bersifat opsional. Jika dipilih secara terpisah, Prism menjalankan instance yang sama menggunakan `-d` dan `-l` serta folder akun tersendiri. Jika ada masalah dengan akun atau direktori aktif, tutup Prism sebelum membukanya lagi dari Sentry. Sentry tidak membaca akun Prism. Minecraft Launcher, Lunar Client, Feather lama, dan Dawn membuka program eksternal dengan profil serta mod masing-masing. Tombol folder memungkinkan pemilihan EXE bila lokasi instalasi tidak terdeteksi. Gunakan hanya program resmi.

## Login dan skin Java

**Status build.** Client ID aplikasi Sentry belum disertakan. ID ini merupakan identitas aplikasi publik yang harus didaftarkan oleh pengelola Sentry. Memasang launcher atau Minecraft tidak menghasilkan ID tersebut. Tanpa ID dan izin Xbox serta Minecraft yang sesuai, login penuh belum tersedia. Jangan menggunakan ID aplikasi lain.

### Konfigurasi satu kali oleh pengelola Sentry

1. Buka [Microsoft Entra](https://entra.microsoft.com/) dan ikuti [panduan registrasi aplikasi](https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app). Daftarkan Sentry dengan dukungan akun Microsoft pribadi. Pendaftaran memerlukan akses ke penyewa Entra yang mengizinkan pembuatan aplikasi.
2. Di Authentication tambahkan platform aplikasi desktop dan seluler dengan redirect URI `http://localhost`. Sentry membuka browser sistem dengan PKCE S256 dan menunggu jawaban pada port lokal acak. Aktifkan public client flows jika ingin memakai kode perangkat. Sentry hanya meminta lingkup `XboxLive.signin`. Lihat [alur kode otorisasi](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow) dan [kode perangkat](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code).
3. Pastikan aplikasi berizin memakai Xbox dan ajukan [akses API layanan Minecraft Java](https://help.minecraft.net/hc/en-us/articles/16254801392141). Persetujuan ditentukan pihak Microsoft dan Mojang. Pendaftaran Entra saja belum menjamin akses game.
4. Gunakan Application (client) ID berupa UUID publik. Masukkan di dialog login atau Pengaturan. Pengelola juga dapat mengisi variabel lingkungan `SENTRY_CLIENT_ID` saat menjalankan atau membangun EXE. Jangan memasukkan kata sandi, token, atau rahasia klien.

### Masuk dan menjalankan game

Tekan **Lanjutkan ke Microsoft**, pilih akun pribadi di halaman Microsoft, lalu kembali ke Sentry. Bila pengalihan browser tidak tersedia, pilih **Gunakan kode perangkat** dan buka halaman Microsoft dari Sentry. Jangan bagikan kode. Sentry memverifikasi Xbox, XSTS, akses layanan Minecraft dan profil Java. Menutup dialog membatalkan login. Sesi hanya disimpan di memori sampai kedaluwarsa, keluar, atau aplikasi ditutup.

Jika login dimulai melalui **Mainkan**, Sentry meneruskan peluncuran instance yang dipilih setelah verifikasi. Sentry memeriksa apakah proses Java keluar dalam delapan detik pertama. Proses yang tetap berjalan belum menjamin menu utama berhasil dimuat. Periksa log instance bila game macet.

Pilih **Skin**, unggah PNG 64 × 64 atau 64 × 32 hingga 1 MB, pilih Classic atau Slim, periksa pratinjau depan, lalu terapkan. PNG lama dan tekstur transparan dapat menghasilkan tampilan berbeda di game. Tanpa login langsung, gunakan [pengelolaan skin resmi](https://www.minecraft.net/msaprofile/mygames/editskin). Sesi di browser tidak dipindahkan ke Sentry.

## Memasang konten

Pilih **Jelajahi**, kategori, dan instance tujuan. Hasil Modrinth difilter menurut versi game dan, untuk mod, menurut loader. Pilih Pasang dan tinjau nama serta tujuan. Jangan menjalankan mod yang tidak dipercaya. Pemeriksaan SHA-512 hanya memeriksa kesesuaian berkas dengan metadata.

- Mod dan dependensi wajib Modrinth masuk ke `mods`. Sentry mengutamakan rilis stabil. Periksa versi duplikat atau konflik sebelum bermain, terutama saat mengubah modpack.
- Paket `.mrpack` memakai versi game dan loader dari indeksnya. Sentry menyiapkan instance terpisah, berkas klien wajib, overrides, dan client-overrides. Unduhan di luar CDN Modrinth, berkas opsional, berkas khusus server dan format CurseForge tidak didukung. Batas per unduhan 512 MiB, total berkas indeks 6 GiB, maksimal 2.500 berkas wajib.
- Resource pack dan tekstur Java masuk ke `resourcepacks`. Aktifkan melalui menu Resource Packs di game. Tekstur adalah pencarian khusus dalam katalog resource pack.
- Shader masuk ke `shaderpacks`. Sediakan pemuat shader yang cocok seperti Iris. Tidak semua shader cocok dengan Distant Horizons.
- Tutup game sebelum mengubah berkas. Klik **⋯** pada kartu untuk menonaktifkan atau mengaktifkan berkas dan membuka foldernya. Mengeluarkan profil dari koleksi mempertahankan berkas dan dunia. Cadangkan dunia sebelum mengganti mod atau melakukan pembaruan.

## Jarak pandang

Klik **⋯ → Edit → Performa dan jarak render**. Mulai dari sekitar 8–12 chunk penuh dan RAM 4 GB bila memadai. Pertimbangkan Sodium yang sesuai versi dan loader untuk mengoptimalkan rendering.

Centang **Distant Horizons** untuk detail jarak jauh hingga 100 chunk pada Fabric, Forge, atau NeoForge yang kompatibel. Mod akan diunduh saat peluncuran jika belum tersedia. Pengaturan jarak ditulis ke `config/DistantHorizons.toml`. Cek kembali di menu mod karena format konfigurasi dapat berubah antarversi. LOD menyederhanakan geometri di kejauhan dan memerlukan data wilayah. Waktu pembuatan LOD, RAM, GPU, shader dan server memengaruhi hasil. Nilai 100 tidak berlaku sebagai jarak render penuh Vanilla atau Bedrock. FPS belum diukur.

## Data lokal

Folder dapat dibuka dari Pengaturan. Root default di `%LOCALAPPDATA%\id.rimba.launcher\Rimba`. Pustaka dan runtime bersama Sentry ada di `java`. Setiap folder permainan ada di `prism\instances\<id>\.minecraft`. Preferensi, daftar profil, dan riwayat memakai penyimpanan lokal WebView2. Jangan menghapus data aplikasi saat memindahkan EXE tanpa membuat cadangan folder data dan profil WebView2. Periksa `logs\latest.log` di folder instance bila game tertutup setelah Java dimulai.

## Membangun dari sumber

Gunakan Rust stable MSVC x64, Microsoft C++ Build Tools, Windows SDK, dan WebView2. Jalankan di folder yang berisi Cargo.toml.

```powershell
cargo test --locked --release
cargo build --locked --release
```

EXE ada di `target\release\sentry-launcher.exe`. Aset UI tertanam di EXE. Untuk build yang sudah mendapat persetujuan API, variabel lingkungan `SENTRY_CLIENT_ID` dapat diisi dengan UUID publik sebelum kompilasi. Tidak perlu memasukkan rahasia klien.

Uji jaringan opsional dijalankan dengan `cargo test --release --locked -- --include-ignored --nocapture`. Tes menghubungi layanan metadata dan memasang berkas contoh ke folder sementara tanpa menjalankan mod. Untuk tes antarmuka, sediakan Node.js, paket Playwright dan Edge, lalu jalankan `node tests/ui.cjs`. Untuk simulasi perpindahan layar sesudah login, jalankan `node tests/account-ui.cjs`. Simulasi tidak memanggil Microsoft atau meluncurkan Minecraft. Buka EXE untuk menggunakan fungsi desktop.

## Komponen dan atribusi

Kode sumber asli Sentry Launcher tersedia dengan [lisensi MIT](LICENSE). Komponen pihak ketiga mengikuti lisensi masing-masing. Lihat [daftar atribusi](THIRD-PARTY.txt) untuk rinciannya.

Menggunakan [Tauri](https://v2.tauri.app/), [Lyceris](https://crates.io/crates/lyceris), [API Modrinth](https://docs.modrinth.com/api/operations/searchprojects/), ikon [Lucide](https://lucide.dev/) dan Instrument Sans. Lisensi ikon dan font tersedia di `ui/assets/LUCIDE.txt` dan `ui/assets/OFL.txt`. Ilustrasi latar dibuat khusus untuk Sentry. Sentry tidak berafiliasi dengan Mojang, Microsoft, Modrinth, Prism, atau pengembang klien lain.
