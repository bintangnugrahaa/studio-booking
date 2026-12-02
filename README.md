# Studio Booking

Sistem booking online untuk **satu studio dengan satu ruangan**, jadwal per jam (zona waktu **Asia/Jakarta / WIB**), pembayaran penuh via **QRIS (Midtrans Core API)**, notifikasi konfirmasi & pengingat otomatis lewat **WhatsApp (Fonnte)** dan **email (Resend)**, serta panel **admin** berbasis token.

Dibangun dengan prinsip **Simple & Sederhana**: satu backend monolit (**Rust + Axum + SQLx**), satu database (**PostgreSQL 17**), dan satu frontend (**React 19 + Vite + Tailwind CSS 4 + shadcn/ui**).

---

## Ringkasan Fitur

- **Pelanggan (tanpa akun)**:
  - `/` — Pilih tanggal, lihat ketersediaan slot per jam (`09:00–21:00 WIB` default), pilih durasi 1–4 jam, isi data kontak, lalu buat booking.
  - `/booking/:code` — Tampilkan kode QRIS, nominal, hitung mundur batas bayar 15 menit, dan polling status otomatis (`±3 detik`) hingga **Terkonfirmasi** / **Kedaluwarsa**.
- **Otomatisasi Backend**:
  - Anti double-booking 3 lapis (validasi ketersediaan, `pg_advisory_xact_lock`, dan exclusion constraint `btree_gist`).
  - Verifikasi webhook Midtrans (`SHA-512` + idempoten).
  - Job per menit: expire booking `pending_payment` yang lewat `expires_at` dan kirim notifikasi terjadwal (konfirmasi, pengingat H-1, pengingat 2 jam sebelum mulai) dengan retry maks. 3×.
- **Admin**:
  - `/admin`, `/admin/bookings`, `/admin/blocks` — Login via `ADMIN_TOKEN`, lihat & batalkan booking, serta blokir/buka blokir slot.

---

## Prasyarat

- **Mode Docker (disarankan untuk mulai cepat)**:
  - Docker + Docker Compose v2
- **Tambahan jika menjalankan lokal tanpa Docker penuh**:
  - Rust toolchain stable (edition 2024, via `rustup`)
  - Node.js LTS (≥ 22) + npm
  - `sqlx-cli` (opsional; dipakai jika ingin menjalankan `cargo sqlx migrate run` manual)
- **Kunci layanan eksternal** *(dibutuhkan untuk uji pembayaran & notifikasi live)*:
  - Akun **Midtrans** (Sandbox / Production)
  - Token perangkat **Fonnte** (WhatsApp)
  - API Key **Resend** (Email)

---

## Cara Menjalankan

### 1. Siapkan file environment

Salin `.env.example` menjadi `.env`:

```bash
cp .env.example .env
```

> Pada mode `APP_ENV=development`, backend tetap dapat dijalankan meski `MIDTRANS_SERVER_KEY`, `FONNTE_TOKEN`, dan `RESEND_API_KEY` masih kosong (Midtrans dibutuhkan saat membuat booking QRIS; Fonnte & Resend dibutuhkan saat mengirim notifikasi).

### Opsi A — Jalankan Full Stack via Docker Compose

Cocok untuk menjalankan seluruh aplikasi (PostgreSQL + Backend + Frontend Nginx) dalam satu perintah:

1. Di `.env`, arahkan origin & URL publik ke port Docker lokal (`8081`):
   ```env
   FRONTEND_ORIGIN=http://localhost:8081
   PUBLIC_BASE_URL=http://localhost:8081
   ```
2. Jalankan build & stack:
   ```bash
   docker compose up --build
   ```
   *(Tambahkan `-d` untuk berjalan di background. Untuk mengulang dari database kosong: `docker compose down -v && docker compose up --build`.)*
3. Akses aplikasi:
   - **Frontend & API proxy (`/api/`)**: `http://localhost:8081`
   - **Panel Admin**: `http://localhost:8081/admin` (login memakai nilai `ADMIN_TOKEN` di `.env`)
   - **Healthcheck**: `http://localhost:8081/api/health`
   - **PostgreSQL**: `localhost:5432`

> Catatan Docker: `docker-compose.yml` otomatis mengarahkan `DATABASE_URL` container `backend` ke service `db:5432`, sehingga konfigurasi `.env` lokal tetap bisa dipakai.

### Opsi B — Jalankan Lokal (DB di Docker, Backend & Frontend Lokal)

Cocok untuk development aktif dengan hot-reload:

1. Jalankan PostgreSQL saja:
   ```bash
   docker compose up -d db
   ```
2. Pastikan di `.env` nilai dev lokal memakai port Vite `5173`:
   ```env
   FRONTEND_ORIGIN=http://localhost:5173
   PUBLIC_BASE_URL=http://localhost:5173
   DATABASE_URL=postgres://studio:studio@localhost:5432/studio_booking
   ```
3. Jalankan migrasi & backend (`http://localhost:8080`):
   ```bash
   cd backend
   cargo sqlx migrate run
   cargo run
   ```
   > **Catatan kompilasi pertama**: Jika belum memasang `sqlx-cli` pada database yang masih kosong, jalankan dengan cache `.sqlx/` offline: `SQLX_OFFLINE=true cargo run` (`backend` tetap menjalankan `sqlx::migrate!()` otomatis saat startup).
4. Di terminal lain, jalankan frontend (`http://localhost:5173`):
   ```bash
   cd frontend
   npm install
   npm run dev
   ```
   Dev server Vite otomatis mem-proxy `/api` ke `http://localhost:8080` (lihat `frontend/vite.config.ts`).

### Menguji Webhook Midtrans Saat Lokal

Midtrans Sandbox memerlukan URL publik untuk mengirim webhook ke `POST /api/payments/midtrans/notification`. Jalankan tunnel (mis. `ngrok` atau `cloudflared`):

- Untuk dev lokal: `ngrok http 8080`
- Untuk Docker Compose: `ngrok http 8081`

Lalu isi **Payment Notification URL** di Midtrans Sandbox Dashboard dengan `https://<subdomain-tunnel>/api/payments/midtrans/notification`.

### Mengubah Pengaturan Studio (Nama, Jam Buka/Tutup, Tarif)

Di MVP, pengaturan studio berada di baris tunggal (`id = 1`) pada tabel `studio_settings` (default: `Studio Kami`, `09:00–21:00 WIB`, `Rp100.000/jam`). Perubahan dilakukan langsung lewat SQL (lihat [DATABASE.md](DATABASE.md)).

---

## Cek Kualitas & Test

```bash
# Backend (butuh PostgreSQL aktif pada DATABASE_URL untuk test #[sqlx::test])
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend
cd frontend
npm run lint
npm run build
```

---

## Variabel Environment

Semua konfigurasi dibaca dari `.env` (template di [.env.example](.env.example)):

| Variabel | Wajib | Default / Contoh | Keterangan |
|---|---|---|---|
| `APP_ENV` | Tidak | `development` | `development` atau `production`. Jika `production`, key Midtrans, Fonnte, dan Resend wajib terisi |
| `BACKEND_PORT` | Tidak | `8080` | Port HTTP backend (di Docker Compose diset `8080` internal) |
| `FRONTEND_ORIGIN` | **Ya** | `http://localhost:5173` | Origin frontend yang diizinkan oleh CORS backend (ganti ke `http://localhost:8081` untuk Docker lokal, atau `https://domain` di produksi) |
| `PUBLIC_BASE_URL` | **Ya** | `http://localhost:5173` | Base URL publik untuk tautan `/booking/{code}` di pesan WhatsApp & email |
| `ADMIN_TOKEN` | **Ya** | `ganti-dengan-string-acak-panjang` | Token rahasia Bearer untuk login & endpoint `/api/admin/*` |
| `DATABASE_URL` | **Ya** | `postgres://studio:studio@localhost:5432/studio_booking` | Connection string PostgreSQL (di Docker Compose otomatis di-override ke host `db:5432`) |
| `POSTGRES_USER` | Ya (Docker) | `studio` | User PostgreSQL untuk container `db` & koneksi Compose |
| `POSTGRES_PASSWORD` | Ya (Docker) | `studio` | Password PostgreSQL untuk container `db` |
| `POSTGRES_DB` | Ya (Docker) | `studio_booking` | Nama database PostgreSQL |
| `MIDTRANS_SERVER_KEY` | Saat `production` | — | Server Key Midtrans (Sandbox atau Production) |
| `MIDTRANS_SIGNATURE_KEY` | Tidak | — | Opsional; isi jika dashboard Midtrans memiliki *Signature Secret Key* terpisah (fallback ke `MIDTRANS_SERVER_KEY`) |
| `MIDTRANS_IS_PRODUCTION` | Tidak | `false` | `false` (Sandbox) atau `true` (Production) |
| `FONNTE_TOKEN` | Saat `production` | — | Token perangkat WhatsApp dari dashboard Fonnte |
| `RESEND_API_KEY` | Saat `production` | — | API Key dari dashboard Resend |
| `EMAIL_FROM` | **Ya** | `"Studio <no-reply@domainkamu.com>"` | Alamat pengirim email (di Sandbox Resend sebelum verifikasi domain bisa memakai `onboarding@resend.dev`) |
| `RUST_LOG` | Tidak | `info,tower_http=info` | Filter level log `tracing` backend (opsional) |

---

## Dokumentasi Proyek

### 8 Dokumen Utama

1. [AGENTS.md](AGENTS.md) — Buku panduan utama, aturan kerja, konvensi kode, dan definisi selesai
2. [PRD.md](PRD.md) — Kebutuhan produk MVP, aturan bisnis, dan daftar fitur yang **jangan dibuat dulu**
3. [TASKS.md](TASKS.md) — Papan tugas dan catatan progres setiap sesi
4. [TECH_STACK.md](TECH_STACK.md) — Daftar library, versi yang dikunci, dan jebakan versi
5. [ARCHITECTURE.md](ARCHITECTURE.md) — Peta struktur folder, aturan dependensi lapisan, dan alur data
6. [DATABASE.md](DATABASE.md) — Skema PostgreSQL, enum, constraint anti double-booking, dan query acuan
7. [API.md](API.md) — Kontrak endpoint REST, format error standar, dan bentuk JSON
8. [DESIGN.md](DESIGN.md) — Token warna, tipografi, komponen shadcn/ui, dan aturan visual UI

### Panduan Operasional & Pengujian

- [docs/DEPLOY.md](docs/DEPLOY.md) — Panduan deploy ke satu VPS (Docker Compose + reverse proxy HTTPS) dan checklist go-live
- [docs/E2E_CHECKLIST.md](docs/E2E_CHECKLIST.md) — Daftar skenario uji end-to-end Sandbox
