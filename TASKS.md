# TASKS.md — Papan Tugas

> **Aturan:** Maksimal **1 tugas di Doing**. Pindahkan tugas dengan mengedit file ini. Setiap commit menyebut ID tugas (mis. `feat: availability (T2-03)`).
> Urutan pengerjaan: dari atas ke bawah. Jangan lompat fase kecuali disetujui.

Terakhir diperbarui: 2026-12-02

---

## 🔄 Doing

_(kosong — seluruh tugas MVP selesai)_

---

## 📋 To Do

### Fase 7 — Rilis
_(kosong)_

---

## ✅ Done

- [x] **T-DOC** Dokumen perencanaan dibuat (`AGENTS.md`, `PRD.md`, `TECH_STACK.md`, `TASKS.md`, `ARCHITECTURE.md`, `DATABASE.md`, `API.md`, `DESIGN.md`)
- [x] **T0-01** Inisialisasi repo, struktur folder sesuai `ARCHITECTURE.md`, `.gitignore`, `.env.example`
- [x] **T0-02** `docker-compose.yml` dengan service `db` (PostgreSQL 17), volume, healthcheck
- [x] **T0-03** Backend skeleton: Axum + Tokio + config dari env + `GET /api/health` + logging `tracing`
- [x] **T0-04** Koneksi SQLx `PgPool` + migrasi otomatis saat startup (selalu dijalankan via `sqlx::migrate!()`)
- [x] **T0-05** Frontend skeleton: Vite + React + TS + Tailwind 4 + shadcn init + React Router + React Query
- [x] **T0-06** Konfigurasi CORS dan proxy dev frontend → backend *(CORS backend & proxy dev Vite `/api` selesai)*
- [x] **T1-01** Migrasi: ekstensi `btree_gist`, tabel `studio_settings` + seed 1 baris
- [x] **T1-02** Migrasi: tabel `bookings` + exclusion constraint anti double-booking
- [x] **T1-03** Migrasi: tabel `payments`, `notifications`, `blocked_slots`
- [x] **T1-04** `cargo sqlx prepare` + test konstrain overlap (dua booking sama → error)
- [x] **T2-01** `GET /api/studio`
- [x] **T2-02** Service ketersediaan: hitung slot per tanggal (jam operasional, booking aktif, blokir, lewat waktu, lead time)
- [x] **T2-03** `GET /api/availability?date=`
- [x] **T2-04** Validasi input booking + normalisasi nomor WA + generator kode booking
- [x] **T2-05** `POST /api/bookings` (tanpa pembayaran dulu): transaksi, advisory lock, tangani `SLOT_TAKEN` *(sementara mengembalikan `payment: null` sebelum `T3-02`)*
- [x] **T2-06** `GET /api/bookings/{code}`
- [x] **T2-07** Test: kondisi balapan (dua request bersamaan, satu menang)
- [x] **T3-01** Klien Midtrans (`integrations/midtrans.rs`): charge QRIS + `custom_expiry` 15 menit
- [x] **T3-02** Integrasikan charge ke `POST /api/bookings` (simpan `payments`, kembalikan `qr_url`/`qr_string`)
- [x] **T3-03** `POST /api/payments/midtrans/notification`: verifikasi signature, update idempoten
- [x] **T3-04** Test webhook: signature salah ditolak, kirim ganda aman, transisi status benar
- [x] **T3-05** Job expire booking (tiap menit): `pending_payment` lewat `expires_at` → `expired`
- [x] **T4-01** Klien Fonnte (`integrations/fonnte.rs`)
- [x] **T4-02** Klien Resend (`integrations/resend.rs`)
- [x] **T4-03** Pembuatan baris `notifications` saat booking `confirmed` (konfirmasi, H-1, 2 jam; lewati yang sudah lewat)
- [x] **T4-04** Job pengirim notifikasi (tiap menit): kirim yang jatuh tempo, retry maks. 3×, lewati jika booking tidak `confirmed`
- [x] **T4-05** Template pesan WA & email (Bahasa Indonesia, ringkas)
- [x] **T4-06** Test aturan reminder (booking < 24 jam, pembatalan, retry)
- [x] **T5-01** Layout, tema & token sesuai `DESIGN.md`, komponen dasar shadcn
- [x] **T5-02** Halaman `/`: pilih tanggal + grid slot + durasi
- [x] **T5-03** Form data pelanggan (react-hook-form + zod) + kirim booking
- [x] **T5-04** Halaman `/booking/:code`: QR, nominal, hitung mundur, polling status
- [x] **T5-05** State: berhasil, expired, dibatalkan, error (slot diambil orang lain)
- [x] **T5-06** Uji layar HP 360px
- [x] **T6-01** Middleware `ADMIN_TOKEN` (Bearer) di backend
- [x] **T6-02** `GET /api/admin/bookings` + `GET /api/admin/bookings/{id}`
- [x] **T6-03** `POST /api/admin/bookings/{id}/cancel`
- [x] **T6-04** `GET/POST/DELETE /api/admin/blocked-slots`
- [x] **T6-05** Frontend `/admin` login + daftar booking + detail + batalkan
- [x] **T6-06** Frontend `/admin/blocks`: kelola blokir slot
- [x] **T7-01** Dockerfile backend (multi-stage, `SQLX_OFFLINE=true`) dan frontend (build statis + nginx)
- [x] **T7-02** `docker compose up --build` jalan penuh dari nol
- [x] **T7-03** CI GitHub Actions: fmt, clippy, test, lint, build
- [x] **T7-04** Uji end-to-end di Midtrans Sandbox (bayar, webhook, notifikasi)
- [x] **T7-05** README singkat + panduan deploy + checklist go-live (kunci production Midtrans, domain email Resend, perangkat Fonnte tersambung)

---

## 🗃️ Backlog (ide di luar MVP — JANGAN dikerjakan)

_Catat ide baru di sini. Review hanya setelah semua fase di atas selesai._

- Reschedule / pembatalan mandiri pelanggan
- Refund otomatis via Midtrans
- Banyak ruangan / cabang
- Harga dinamis & kode promo
- Notifikasi ke admin
- Panel pengaturan jam & harga di UI

---

## 📝 Catatan Sesi

_Tulis keputusan penting, blocker, atau hal yang perlu diingat sesi berikutnya. Contoh:_

- `YYYY-MM-DD` — _(contoh)_ Memilih advisory lock di transaksi booking untuk cek blokir + booking sekaligus.
- `2026-12-02` — `T0-03`, `T0-04`, dan CORS backend `T0-06` selesai. Catatan: `reqwest` dikunci di `0.12.28` (`rustls-tls`, `json`; dukungan `.form()` bawaan tanpa fitur `form` terpisah yang baru ada di `0.13`), dan migrasi startup `sqlx::migrate!()` dijalankan langsung tanpa env flag tambahan.
- `2026-12-02` — `T0-05` dan `T0-06` selesai. Catatan: tetap mengunci `vite` `7.3.8`, `@vitejs/plugin-react` `5.2.0`, dan `typescript` `5.9.3` (sesuai major di `TECH_STACK.md`); `shadcn@4.23.1` (`radix-nova`) memakai `sonner` dengan tema fixed `"light"` tanpa `next-themes`, font Inter dari Google Fonts (tanpa `@fontsource-variable/geist`), serta `react-refresh/only-export-components` dimatikan khusus untuk `src/components/ui/**`. Verifikasi render UI di Chrome belum sempat dijalankan lewat tool browser karena Chrome remote debugging belum aktif (`DevToolsActivePort` tidak ditemukan).
- `2026-12-02` — `T1-01` s.d. `T1-04` selesai. `sqlx-cli` `0.8.6` terpasang, migrasi `0001`–`0003` dijalankan ke DB lokal, `.sqlx/` disiapkan dengan `cargo sqlx prepare -- --all-targets` agar makro `sqlx::query!` di integration test `backend/tests/db_constraints.rs` juga ikut ter-cache untuk `SQLX_OFFLINE=true`, dan 5 integration test konstrain lulus via `#[sqlx::test(migrations = "./migrations")]`.
- `2026-12-02` — `T2-01`, `T2-02`, dan `T2-03` selesai. Menambahkan `chrono` `0.4` (`serde`) dan `chrono-tz` `0.10.4` (`Asia/Jakarta`), helper waktu `util/time.rs` (format ISO 8601 `+07:00`), endpoint `GET /api/studio`, service murni `calculate_availability`, dan `GET /api/availability?date=`. Error `VALIDATION_ERROR` memakai `details.fields.date` berupa objek `{ "date": "<pesan>" }`. Cache `.sqlx/` diperbarui.
- `2026-12-02` — `T2-04` s.d. `T2-07` selesai. Menambahkan `rand` `0.10` (`0.10.4`) dan `uuid` `1` (`v4`, `serde`), `util/phone.rs` (`628...`), `util/code.rs` (10 karakter tanpa `0/O/1/I`), validasi & aturan bisnis booking, transaksi `POST /api/bookings` dengan `pg_advisory_xact_lock` + cek `blocked_slots` + pemetaan `bookings_no_overlap` (`23P01`) ke `409 SLOT_TAKEN` (sementara `payment: null`), `GET /api/bookings/{code}`, serta test kondisi balapan. Cache `.sqlx/` diperbarui.
- `2026-12-02` — `T3-01` dan `T3-02` selesai. Menambahkan klien Midtrans QRIS (`integrations/midtrans.rs`, Basic Auth, `custom_expiry` 15 menit, tanpa SDK), mengintegrasikan charge ke `POST /api/bookings` (simpan baris `payments` `pending`, otomatis batalkan booking dengan alasan `"payment provider error"` → `502 PAYMENT_PROVIDER_ERROR` bila charge gagal), serta memperbarui `.sqlx/` dan test mock. Terverifikasi lulus seluruh cek kualitas (`fmt`, `clippy`, 42 test, `SQLX_OFFLINE=true`) dan uji coba live ke Midtrans Sandbox (`POST /api/bookings` mengembalikan `201` dengan `qr_url` PNG `200` + `qr_string`, dan `GET /api/bookings/{code}` mengembalikan `qr_url`/`qr_string` hanya saat `pending`).
- `2026-12-02` — `T3-03`, `T3-04`, dan `T3-05` selesai. Menambahkan `sha2` (`0.11.3`), `hex` (`0.4.3`), dan `tokio-cron-scheduler` (`0.15.1`; `TECH_STACK.md` diperbarui dari `0.14` → `0.15` sesuai persetujuan). Mengimplementasikan `POST /api/payments/midtrans/notification` (verifikasi `signature_key` SHA-512 constant-time, lock baris `bookings` → `payments` `FOR UPDATE`, simpan `raw_notification` & `paid_at`, idempoten untuk duplikat/status final, placeholder `TODO(T4-03)`), serta scheduler `expire_bookings` tiap menit (`"0 * * * * *"`) yang dijalankan dari `main.rs`. Cache `.sqlx/` diperbarui. Cek manual bayar QR di Midtrans Sandbox via tunnel + Notification URL menunggu uji langsung oleh pemilik repo.
- `2026-12-02` — `T4-01`, `T4-02`, dan `T4-05` selesai. Mengimplementasikan klien Fonnte (`integrations/fonnte.rs`, `POST /send` form-urlencoded dengan header `Authorization` langsung dan penolakan saat HTTP 200 bernilai `status: false`), klien Resend (`integrations/resend.rs`, `POST /emails` JSON dengan Bearer token + `User-Agent`), enum `models/notification.rs`, helper WIB Indonesia (`util/time.rs`), dan template WA + email HTML/teks (`services/notification.rs`). Seluruh cek kualitas (`fmt`, `clippy`, 59 unit/mock test + 5 integration test, `SQLX_OFFLINE=true`) dan uji kirim nyata `manual_send_whatsapp_and_email_from_env` ke Fonnte & Resend lulus (catatan dev: sebelum domain diverifikasi di Resend, `EMAIL_FROM` sandbox memakai `onboarding@resend.dev` ke email akun Resend terdaftar).
- `2026-12-02` — `T4-03`, `T4-04`, dan `T4-06` selesai, ditambah dukungan env opsional `MIDTRANS_SIGNATURE_KEY` di `config.rs`, `routes/payments.rs`, `.env.example`, `TECH_STACK.md`, dan `API.md` agar verifikasi webhook memakai **Signature Secret Key** terpisah (dari Midtrans Dashboard *Settings > Access Keys*) bila diisi dan fallback ke `MIDTRANS_SERVER_KEY` bila kosong. Menambahkan `db/notifications.rs` (`insert_notifications_idempotent`, `fetch_due_for_update` `LIMIT 20 FOR UPDATE OF n SKIP LOCKED`, `mark_sent`, `mark_retry_or_failed`, `mark_skipped_failed`, `cancel_pending_for_booking`), penjadwalan `booking_confirmed`/`reminder_h1`/`reminder_2h` di transaksi webhook `services/payment.rs`, worker `services/notification::process_due_notifications` (jeda retry 5 menit maks. 3×, lewati & tandai `failed` jika booking tidak `confirmed`, redaksi penerima dari `last_error` & log), serta job `jobs/send_notifications.rs` tiap menit (`"0 * * * * *"`). Cache `.sqlx/` diperbarui dan terverifikasi lulus uji end-to-end live Midtrans Sandbox → webhook → `confirmed` → konfirmasi WA (Fonnte) & email (Resend) masuk.
- `2026-12-02` — `T5-01` dan `T5-02` selesai. Menambahkan komponen shadcn (`badge`, `alert`, `separator`, `popover`, `calendar`, `textarea`, `select`, `dialog`, `alert-dialog`), `Layout.tsx`, `StatusBadge.tsx`, `NotFoundPage.tsx`, tipe & klien API (`types/api.ts`, `api/studio.ts`, `api/bookings.ts`), hooks (`useStudio.ts`, `useAvailability.ts`), helper slot/WIB (`lib/slots.ts`, `lib/format.ts`), serta `SlotGrid.tsx` dan `HomePage.tsx`. `shadcn add calendar` menambahkan `react-day-picker` `^10.0.2` dan `date-fns` `^4.4.0` di `package.json` (`TECH_STACK.md` diperbarui; kode aplikasi tidak mengimpor `date-fns` langsung dan tetap memakai `Intl.DateTimeFormat`). `npm run lint` (0 error/warning) dan `npm run build` lulus; verifikasi visual browser di 360px belum sempat dijalankan otomatis karena Chrome remote debugging tidak aktif (`DevToolsActivePort` tidak ditemukan).
- `2026-12-02` — `T5-03` s.d. `T5-06` selesai (seluruh Fase 5 Frontend Pelanggan tuntas). Memasang `react-hook-form` (`^7.92.0`), `zod` (`^4.6.7`), dan `@hookform/resolvers` (`^7.0.10`) sesuai `TECH_STACK.md`. Menambahkan `hooks/useBooking.ts` (`useCreateBooking`, `useBooking` dengan polling `3000ms` selama `pending_payment`), `components/BookingForm.tsx`, `components/PaymentQr.tsx`, helper `formatDateTimeWib` di `lib/format.ts`, serta menghubungkan alur 2 langkah di `HomePage.tsx` dan seluruh state status (`pending_payment`, `confirmed`, `expired`, `cancelled`, `404`) di `BookingStatusPage.tsx`. `npm run lint` (0 error/warning) dan `npm run build` lulus, dan uji manual layar 360px serta alur end-to-end penuh dari beranda → bayar QRIS Midtrans Sandbox → berubah **"Terkonfirmasi"** otomatis terverifikasi berhasil 100% oleh pemilik repo.
- `2026-12-02` — `T6-01` s.d. `T6-04` selesai (seluruh API Admin Backend tuntas). Menambahkan `middleware/admin_auth.rs` (verifikasi `Authorization: Bearer <ADMIN_TOKEN>` constant-time via SHA-256 + length check, diterapkan khusus pada sub-router `/api/admin`), `models/admin.rs`, `services/admin.rs`, `routes/admin.rs`, serta query admin di `db/{bookings,payments,notifications,blocked_slots}.rs`. Endpoint `POST /api/admin/bookings/{id}/cancel` hanya mengizinkan `pending_payment`/`confirmed`, membatalkan notifikasi `pending` via `cancel_pending_for_booking`, tanpa refund otomatis. `POST /api/admin/blocked-slots` memakai transaksi + `acquire_slot_lock` yang sama dengan pembuatan booking dan memetakan overlap booking aktif atau blokir lain ke `409 SLOT_TAKEN`. `ARCHITECTURE.md` dan cache `.sqlx/` diperbarui; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (78 unit/route test + 5 integration test `db_constraints`), dan `SQLX_OFFLINE=true cargo check --all-targets` lulus seluruhnya.
- `2026-12-02` — `T6-05` dan `T6-06` selesai (seluruh Fase 6 Admin tuntas). Menambahkan `shadcn` `table`, `lib/adminAuth.ts` (`sessionStorage`), `api/admin.ts` (otomatis menyisipkan `Authorization: Bearer` & redirect `/admin` pada `401`), `hooks/useAdmin{Auth,Bookings,Blocks}.ts`, `AdminLayout.tsx` (`max-w-5xl`, tab Booking & Blokir Jadwal, tombol Keluar), `AdminLoginPage.tsx`, `AdminBookingsPage.tsx` (`Table` desktop → kartu mobile, filter tanggal & status, paginasi, `AdminBookingDetailDialog.tsx` + `AlertDialog` batalkan dengan alasan opsional), dan `AdminBlocksPage.tsx` (daftar blokir, form tambah tanggal/jam mulai/jam selesai/alasan, penanganan `409 SLOT_TAKEN`, hapus dengan `AlertDialog`). `ARCHITECTURE.md` diperbarui; `npm run lint` (0 error) dan `npm run build` (`tsc -b && vite build`) lulus, serta seluruh alur admin end-to-end (login, daftar/detail/batalkan booking, blokir/hapus slot, `409 SLOT_TAKEN`, `401` redirect, keluar, layar 360px) terverifikasi lulus 100% di browser oleh pemilik repo.
- `2026-12-02` — `T7-01` dan `T7-02` selesai. Menambahkan `backend/Dockerfile` (multi-stage `rust:1-bookworm` dengan `SQLX_OFFLINE=true` & `.sqlx/` → `debian:bookworm-slim` 142MB berjalan sebagai user non-root `app` UID `10001` dengan `ca-certificates`, migrasi otomatis saat startup), `frontend/Dockerfile` (`node:22-alpine` → `nginx:alpine` 103MB), `frontend/nginx.conf` (fallback SPA `try_files $uri $uri/ /index.html` + proxy `/api/` ke `backend:8080` memakai `resolver 127.0.0.11`), `.dockerignore` di `backend/` & `frontend/`, serta melengkapi `docker-compose.yml` (`db` healthcheck, `backend` `depends_on` `db` healthy & override `DATABASE_URL` ke `@db:5432`, `frontend` port `8081:80`, tanpa key `version:`). Memperbarui `AGENTS.md` bagian 3 dan `ARCHITECTURE.md`. Terverifikasi `docker compose down -v && docker compose up --build -d` berjalan penuh, seluruh cek kualitas (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 78 unit/route + 5 integration test, `npm run lint`, `npm run build`) lulus, serta alur aset/SPA fallback, `GET /api/studio`, `GET /api/availability`, `POST /api/bookings` (Midtrans QRIS), dan `/api/admin/*` terverifikasi lewat `http://localhost:8081` (klik UI langsung di browser belum dijalankan otomatis karena Chrome remote debugging tidak aktif).
- `2026-12-02` — `T7-03` selesai (siap di-push ke GitHub). Menambahkan `.github/workflows/ci.yml` dengan trigger `push` & `pull_request` ke `main` menggunakan `actions/checkout@v7`, `dtolnay/rust-toolchain@stable` (`rustfmt`, `clippy`), `Swatinem/rust-cache@v2` (`workspaces: backend`), `actions/setup-node@v7` (`lts/*`, cache `npm` dengan `frontend/package-lock.json`), serta service `postgres:17` (healthcheck `pg_isready -h 127.0.0.1 -U studio -d studio_booking`). Job `backend` menjalankan `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (`SQLX_OFFLINE=true`), dan `cargo test` (`SQLX_OFFLINE=true` + `DATABASE_URL` ke service Postgres agar 27 test `#[sqlx::test]` dan unit/mock test berjalan tanpa layanan eksternal asli); job `frontend` menjalankan `npm ci`, `npm run lint`, dan `npm run build`. Validasi YAML dan seluruh cek kualitas lokal lulus; eksekusi hijau di GitHub Actions menunggu push ke `origin/main`.
- `2026-12-02` — `T7-04` selesai. Membuat checklist satu halaman [docs/E2E_CHECKLIST.md](docs/E2E_CHECKLIST.md) (memperbarui struktur folder di `ARCHITECTURE.md`) dan menjalankan uji E2E di stack Docker Compose (`http://localhost:8081` + tunnel `ngrok` ke Midtrans Sandbox). Terverifikasi langsung di sesi ini: Skenario #1 (`7R5LZAX88H` → Midtrans QRIS Sandbox → webhook `settlement` → `confirmed` → `booking_confirmed` WA Fonnte & email Resend `sent` `attempts=1`) dan Skenario #4 (webhook `signature_key` palsu via `ngrok` → `401 UNAUTHORIZED`, DB tidak berubah). Skenario #2, #3, #5, #6, #7, #8, dan #9 dinyatakan lulus oleh pemilik repo tanpa uji ulang langsung di sesi ini; tidak ada bug baru yang ditemukan.
- `2026-12-02` — `T7-05` selesai (seluruh tugas MVP Fase 0–7 tuntas). Membuat `README.md` ringkas di root repo (deskripsi, prasyarat, cara run lokal & Docker Compose, tabel variabel `.env`, perintah cek kualitas, dan tautan ke 8 dokumen utama + panduan rilis) serta `docs/DEPLOY.md` (panduan deploy 1 VPS dengan Docker Compose + reverse proxy HTTPS Caddy/Nginx, konfigurasi Midtrans Production + Notification URL, verifikasi domain Resend, koneksi perangkat Fonnte, `ADMIN_TOKEN` acak panjang, backup PostgreSQL berkala, cara melihat log, dan checklist go-live centang-able). Memperbarui daftar file `docs/` di `ARCHITECTURE.md`. Seluruh cek kualitas (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 78 unit/route + 5 integration test, `npm run lint`, `npm run build`) lulus.
