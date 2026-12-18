# ESP32-CAM Firmware — Smart Attendance System

Firmware untuk modul **AI-Thinker ESP32-CAM (OV2640)** menggunakan PlatformIO + Arduino framework.

## Fitur Firmware
- Pengambilan gambar wajah berformat JPEG (VGA 640×480 dengan PSRAM, fallback QVGA 320×240).
- Pengiriman `multipart/form-data` ke `POST /api/v1/device/attendance` dengan header `X-Device-Key` dan `X-Idempotency-Key`.
- Sinkronisasi waktu NTP (`+07:00` default) untuk timestamp RFC3339 & perlindungan replay attack.
- Heartbeat otomatis berkala ke `POST /api/v1/device/heartbeat` (melaporkan firmware version, IP, Wi-Fi RSSI, dan free heap).
- Dukungan HTTPS (`SERVER_USE_HTTPS = true` + `ROOT_CA_CERT`).
- Indikator LED Hijau/Merah dan Buzzer untuk status hadir/terlambat, wajah tidak dikenal/duplikat, atau error jaringan.

## Wiring (AI-Thinker ESP32-CAM)

| Komponen | Pin ESP32-CAM | Keterangan |
|---|---|---|
| Push Button / PIR Trigger | GPIO 13 | Active LOW (gunakan pull-up internal) |
| LED Hijau (Sukses) | GPIO 12 | Melalui resistor 220 Ω ke GND |
| LED Merah (Gagal/Unknown) | GPIO 15 | Melalui resistor 220 Ω ke GND |
| Active Buzzer | GPIO 14 | Ke GND |
| Flash LED (Built-in) | GPIO 4 | Otomatis menyala singkat saat capture |

## Cara Build & Upload (PlatformIO)

1. Salin `include/config.h.example` menjadi `include/config.h`:
   ```bash
   cp include/config.h.example include/config.h
   ```
2. Buat perangkat di Dashboard Admin (**Perangkat → Tambah Perangkat**), generate API Key, lalu isi `DEVICE_ID`, `DEVICE_API_KEY`, `WIFI_SSID`, `WIFI_PASSWORD`, `SERVER_HOST`, dan `SERVER_PORT` di `include/config.h`.
3. Build & flash ke ESP32-CAM:
   ```bash
   pio run -t upload
   pio device monitor
   ```
4. Tekan tombol trigger (GPIO 13) atau ketik `c` di Serial Monitor untuk menguji pengambilan foto & absensi.
