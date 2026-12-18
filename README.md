# Smart Attendance System

Sistem absensi otomatis berbasis pengenalan wajah (**Face Recognition + ESP32-CAM**) yang dibangun 100% menggunakan **Laravel for Rust (`laravel-rust v0.4`)**, **ONNX Runtime (`ort`)**, **PostgreSQL**, **Redis**, dan **Inertia v3 + React 19 + TypeScript + Tailwind CSS v4**.

## Arsitektur Utama

- **Backend**: Laravel Rust (`Tokio` + `Axum` + ORM `#[model]` + Typed Validation `Valid<T>` + Session Auth & RBAC Policies + Queue/Cache).
- **Face Recognition (In-Process Rust Module)**: `ort` (ONNX Runtime) pada `tokio::task::spawn_blocking` dengan bounded concurrency semaphore.
  - Default komersial aman: **OpenCV Zoo YuNet (MIT)** + **SFace (Apache-2.0)**.
  - Dukungan opsional: **InsightFace SCRFD + ArcFace** (`FACE_MODEL_BACKEND=scrfd_arcface`, perhatikan lisensi non-komersial bobot default InsightFace).
  - Pipeline: validasi magic bytes & dimensi → deteksi wajah + 5 landmark → passive quality/liveness check → Umeyama 5-point affine alignment (112×112) → ekstraksi embedding L2-normalized → cosine similarity dengan isolasi `model_version`.
- **Biometrik Privat**: Embedding disimpan terenkripsi (`Encrypted<Vec<f32>>`) di PostgreSQL; foto sampel & foto bukti absensi disimpan pada disk privat `local` (`storage/app/private/`) dan hanya dapat diakses melalui endpoint terautentikasi.
- **Perangkat IoT**: Firmware PlatformIO/Arduino untuk **AI-Thinker ESP32-CAM** (`firmware/esp32-cam/`) yang mengirim `multipart/form-data` ke `POST /api/v1/device/attendance` dengan `X-Device-Key`, `X-Idempotency-Key`, dan timestamp NTP untuk replay protection.

## Menjalankan Secara Lokal

### 1. Siapkan Database & Redis
Jalankan PostgreSQL 16 + Redis 7 via Docker Compose (atau arahkan `DATABASE_URL` di `.env` ke instance PostgreSQL lokal Anda):
```bash
docker compose up -d
```

### 2. Unduh Model ONNX (YuNet MIT + SFace Apache-2.0)
```powershell
.\scripts\download-models.ps1
```
Pastikan shared library ONNX Runtime (`onnxruntime.dll` di Windows atau `libonnxruntime.so` di Linux) tersedia pada `PATH` atau atur `ORT_DYLIB_PATH` di `.env`.

### 3. Migrasi, Seeding & Build Frontend
```bash
cargo run -- migrate
cargo run -- db:seed
npm install
npm run build
```
Akun administrator bawaan hasil seeding:
- Email: `admin@smartattendance.local`
- Password: `password`

### 4. Jalankan Server
```bash
cargo run -- serve
```

## Pengujian & Verifikasi Kualitas

```bash
# Seluruh unit & integration test (auth, users, devices, face recognition, attendance API, dashboard)
cargo test

# Lint Rust
cargo clippy --all-targets

# Typecheck & lint frontend
npm run types:check
npm run check
npm run build
```

## Integrasi ESP32-CAM

Lihat panduan lengkap wiring, konfigurasi `config.h`, dan upload PlatformIO di `firmware/esp32-cam/README.md`.

## Deployment Produksi

- `Dockerfile`: Multi-stage build (Node 22 frontend → Rust 1.100 backend → Debian slim + `libonnxruntime.so`).
- `docker-compose.yml`: PostgreSQL 16 & Redis 7 dengan healthcheck.
- `Caddyfile`: Reverse proxy HTTPS otomatis dengan header keamanan (`HSTS`, `X-Frame-Options`, `X-Content-Type-Options`).
