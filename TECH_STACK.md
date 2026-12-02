# TECH_STACK.md — Kunci Framework & Library

> **Aturan emas:** hanya pakai library di dokumen ini. Library baru = tanya dulu (lihat `AGENTS.md` bagian 7).
>
> **Tentang versi:** kolom "Versi target" adalah *baris versi (major/minor)* yang dipakai. Saat inisialisasi proyek, install versi stabil terbaru **dalam major yang sama**, lalu kunci via `Cargo.lock` dan `package-lock.json` (commit keduanya). Jangan turun ke versi lama, dan jangan pakai API yang sudah deprecated. Jika versi terbaru berbeda major dari tabel ini, **tanya dulu**.

## 1. Backend

| Teknologi | Versi target | Fungsi |
|---|---|---|
| Rust | stable, edition 2024 | Bahasa backend |
| Axum | 0.8 | Web framework / routing |
| Tokio | 1.x (`features = ["full"]`) | Async runtime |
| SQLx | 0.8 | Akses PostgreSQL + migrasi |
| Serde / serde_json | 1.x | Serialisasi JSON |
| Tower HTTP | 0.6 | CORS, tracing, timeout, kompresi |
| tokio-cron-scheduler | 0.15 | Job terjadwal (expire booking, kirim notifikasi) |

### Crate pendukung yang DIIZINKAN

| Crate | Untuk apa |
|---|---|
| `reqwest` (`rustls-tls`, `json`, `form`) | HTTP client ke Midtrans, Fonnte, Resend |
| `chrono` + `chrono-tz` | Waktu & zona Asia/Jakarta |
| `uuid` (`v4`, `serde`) | ID |
| `thiserror`, `anyhow` | Error handling |
| `tracing`, `tracing-subscriber` | Logging |
| `dotenvy` | Membaca `.env` |
| `sha2`, `hex` | Verifikasi signature Midtrans (SHA-512) |
| `rand` | Generate kode booking |

Selain daftar ini: **tanya dulu.** (Tidak ada ORM lain, tidak ada crate JWT/auth, tidak ada crate SDK Midtrans/Fonnte/Resend — panggil REST langsung via `reqwest`.)

## 2. Frontend

| Teknologi | Versi target | Fungsi |
|---|---|---|
| React | 19 | UI library |
| TypeScript | 5.x (`strict: true`) | Bahasa frontend |
| Vite | 7 (ikut stabil terbaru) | Build tool & dev server |
| Tailwind CSS | 4 (pakai plugin `@tailwindcss/vite`) | Styling |
| shadcn/ui | CLI `shadcn@latest` | Komponen UI (disalin ke repo) |
| Lucide React | stabil terbaru | Ikon |

### Paket pendukung yang DIIZINKAN

| Paket | Untuk apa |
|---|---|
| `react-router-dom` | Routing halaman |
| `@tanstack/react-query` | Fetch, cache, polling status booking |
| `react-hook-form`, `zod`, `@hookform/resolvers` | Form & validasi |
| `clsx`, `tailwind-merge`, `class-variance-authority` (atau `cn`, `radix-ui`, `tw-animate-css` bawaan `shadcn@latest`) | Utilitas class & primitif UI (dibawa shadcn) |
| `sonner` | Toast notifikasi (dibawa komponen `sonner` shadcn; tema fixed `light` tanpa `next-themes`) |
| `react-day-picker` (+ `date-fns` bawaan komponen `calendar` `shadcn@latest`) | Pemilih tanggal `Calendar` shadcn (kode aplikasi tetap memakai `Intl.DateTimeFormat`, tidak mengimpor `date-fns` langsung) |

Tidak dipakai: Redux/Zustand, axios, moment/dayjs/date-fns (pakai `Intl.DateTimeFormat`), CSS-in-JS, UI library lain (MUI, Chakra, Ant).

## 3. Data & Infrastruktur

| Teknologi | Versi target | Catatan |
|---|---|---|
| PostgreSQL | 17 | Butuh ekstensi `btree_gist` (untuk anti double-booking) |
| Docker | stabil terbaru | Image build backend/frontend |
| Docker Compose | v2 | **Jangan** tulis key `version:` di `docker-compose.yml` |
| Git + GitHub | — | Repo & PR |
| Node.js | LTS aktif (≥ 22) | Untuk build frontend |

## 4. Layanan Pihak Ketiga

| Layanan | Dipakai untuk | Endpoint / catatan |
|---|---|---|
| **Midtrans Core API** | Charge QRIS + webhook | Sandbox: `https://api.sandbox.midtrans.com`; Production: `https://api.midtrans.com`. Auth: HTTP Basic, username = Server Key, password kosong. |
| **QRIS** | Metode bayar | `payment_type: "qris"`, `qris.acquirer: "gopay"` (lewat Midtrans) |
| **Fonnte** | WhatsApp | `POST https://api.fonnte.com/send`, header `Authorization: <FONNTE_TOKEN>`, field `target`, `message` |
| **Resend** | Email | `POST https://api.resend.com/emails`, header `Authorization: Bearer <RESEND_API_KEY>`, JSON `from`, `to`, `subject`, `html` |

Selalu cek dokumentasi resmi masing-masing layanan sebelum mengubah format request. Jangan mengarang field.

## 5. Variabel Environment (`.env.example`)

```env
# App
APP_ENV=development
BACKEND_PORT=8080
FRONTEND_ORIGIN=http://localhost:5173
PUBLIC_BASE_URL=http://localhost:5173
ADMIN_TOKEN=ganti-dengan-string-acak-panjang

# Database
DATABASE_URL=postgres://studio:studio@localhost:5432/studio_booking
POSTGRES_USER=studio
POSTGRES_PASSWORD=studio
POSTGRES_DB=studio_booking

# Midtrans
MIDTRANS_SERVER_KEY=
# Opsional: isi jika dashboard Midtrans memiliki Signature Secret Key terpisah
MIDTRANS_SIGNATURE_KEY=
MIDTRANS_IS_PRODUCTION=false

# Fonnte
FONNTE_TOKEN=

# Resend
RESEND_API_KEY=
EMAIL_FROM="Studio <no-reply@domainkamu.com>"
```

## 6. Jebakan Versi yang Sering Bikin AI Salah (BACA!)

**Axum 0.8**
- Path parameter pakai `/{id}` — **bukan** `/:id` (itu sintaks lama 0.7).
- Server dijalankan dengan `tokio::net::TcpListener` + `axum::serve(listener, app)`. **Tidak ada** `axum::Server::bind` (sudah dihapus).
- Extractor custom tidak lagi perlu `#[async_trait]`.
- `State` untuk berbagi `PgPool` dan config.

**SQLx 0.8**
- Gunakan `PgPool`, `sqlx::migrate!()`, dan makro `query!`/`query_as!`. Aktifkan fitur `runtime-tokio`, `tls-rustls`, `postgres`, `uuid`, `chrono`, `migrate`, `macros`.
- Build offline/Docker: jalankan `cargo sqlx prepare` dan commit folder `.sqlx/`.

**tower-http 0.6**
- Aktifkan fitur yang dipakai saja: `cors`, `trace`, `timeout`, `compression-gzip`.

**tokio-cron-scheduler**
- Ekspresi cron **6 field** (dengan detik): `"0 * * * * *"` = tiap menit.
- Pola: `Job::new_async(expr, |_uuid, _lock| Box::pin(async move { ... }))` lalu `scheduler.add(job).await` dan `scheduler.start().await`.

**React 19**
- Tidak perlu `forwardRef` (ref bisa jadi prop biasa). Jangan pakai `ReactDOM.render` — pakai `createRoot`.

**Tailwind CSS 4**
- CSS entry: `@import "tailwindcss";`. **Tidak ada** `tailwind.config.js` dan **tidak ada** `@tailwind base/components/utilities`.
- Token kustom lewat `@theme { ... }` di CSS. Plugin Vite: `@tailwindcss/vite`.

**shadcn/ui**
- Perintah: `npx shadcn@latest init` dan `npx shadcn@latest add button` — **bukan** `shadcn-ui`.
- Komponen disalin ke `src/components/ui/`. Boleh diedit, tapi jangan ganti library dasarnya.

**Midtrans**
- QRIS lewat **Core API** `POST /v2/charge`, bukan Snap.
- Signature webhook: `SHA512(order_id + status_code + gross_amount + SecretKey)` (string digabung, hasil hex; `SecretKey` memakai `MIDTRANS_SIGNATURE_KEY` bila diisi, atau fallback ke `MIDTRANS_SERVER_KEY`).
- Gunakan `custom_expiry` agar sesuai batas bayar 15 menit.
- `gross_amount` untuk IDR berupa angka bulat.
