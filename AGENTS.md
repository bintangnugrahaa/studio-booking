# AGENTS.md — Buku Panduan Utama untuk AI

Proyek: **Studio Booking** (nama kerja) — sistem booking untuk 1 studio / 1 ruangan, dengan jadwal per jam, pembayaran QRIS (Midtrans), dan pengingat WhatsApp (Fonnte) + email (Resend).

Prinsip proyek ini: **Simple & Sederhana**. Kalau ada dua cara, pilih yang lebih sedikit kodenya.

---

## 1. WAJIB BACA DULU (urutan penting)

Sebelum menulis satu baris kode pun, baca file berikut sesuai urutan:

1. `AGENTS.md` (file ini)
2. `PRD.md` — apa yang dibuat, dan **apa yang JANGAN dibuat**
3. `TASKS.md` — tugas mana yang sedang dikerjakan
4. `TECH_STACK.md` — library & versi yang dikunci
5. `ARCHITECTURE.md` — di mana menaruh file baru
6. Sesuai tugas:
   - Menyentuh database / query → `DATABASE.md`
   - Menyentuh endpoint / request / response → `API.md`
   - Menyentuh tampilan → `DESIGN.md`

Kalau isi dokumen bertentangan dengan permintaan di chat, **hentikan dan tanyakan**. Jangan memilih sendiri.

---

## 2. Aturan Main

### Wajib
- Kerjakan **satu tugas dari `TASKS.md` per sesi**. Pindahkan ke **Doing** saat mulai, ke **Done** saat selesai.
- Pakai **hanya** library di `TECH_STACK.md`. Library baru = tanya dulu.
- Nama tabel/kolom **harus persis** seperti di `DATABASE.md`. Nama endpoint & bentuk JSON **harus persis** seperti di `API.md`.
- Jika mengubah skema/endpoint/struktur folder, **update dokumen terkait di commit yang sama**.
- Semua uang disimpan sebagai **integer Rupiah** (bukan float/decimal).
- Semua waktu disimpan sebagai `timestamptz` (UTC) dan **ditampilkan dalam Asia/Jakarta (WIB)**.
- Validasi semua input di backend. Frontend validation hanya untuk UX.
- Tulis test untuk logika bisnis inti (ketersediaan slot, anti double-booking, verifikasi signature webhook, aturan reminder).

### Dilarang
- Menambah fitur yang ada di daftar **"JANGAN DIBUAT DULU"** di `PRD.md`.
- Over-engineering: tidak ada microservice, message queue, Redis, GraphQL, event sourcing, generic abstraction "untuk jaga-jaga".
- Mengarang endpoint, tabel, kolom, atau parameter API pihak ketiga. Jika ragu, cek dokumentasi resmi atau tanya.
- Menulis secret (token, server key, API key) di kode atau commit. Semua lewat `.env`.
- Memakai `unwrap()` / `expect()` di kode request-handling (boleh di test dan saat startup config).
- Memakai `any` di TypeScript.
- Mengubah file migrasi lama yang sudah di-commit. Buat migrasi baru.
- Refactor besar di luar lingkup tugas.

---

## 3. Cara Menjalankan Project

Prasyarat: Docker + Docker Compose v2, Rust stable (via rustup), Node.js LTS, `sqlx-cli`.

```bash
# 1. Siapkan env
cp .env.example .env            # lalu isi nilai yang diperlukan

# 2. Jalankan database saja (untuk development lokal)
docker compose up -d db

# 3. Migrasi database
cd backend
cargo sqlx migrate run

# 4. Backend (http://localhost:8080)
cargo run

# 5. Frontend (http://localhost:5173) — terminal lain
cd frontend
npm install
npm run dev
```

Jalankan semuanya via Docker (frontend di `http://localhost:8081`, backend internal di port `8080` di-proxy lewat `/api/`, PostgreSQL di `localhost:5432`):

```bash
docker compose up --build

# Atau mulai ulang bersih dari volume database kosong
docker compose down -v && docker compose up --build
```

> Catatan Docker: `docker-compose.yml` otomatis mengarahkan `DATABASE_URL` container `backend` ke service `db:5432`, sehingga `.env` lokal (`localhost:5432`) tetap bisa dipakai. Jika ingin tautan booking di notifikasi WA/email memakai URL Docker lokal, atur `PUBLIC_BASE_URL=http://localhost:8081` (dan `FRONTEND_ORIGIN=http://localhost:8081`) di `.env`.

### Cek kualitas (jalankan sebelum menandai tugas Done)

```bash
# Backend
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend
cd frontend
npm run lint
npm run build
```

### Webhook Midtrans saat development
Midtrans butuh URL publik. Gunakan tunnel (mis. `cloudflared` atau `ngrok`) ke `localhost:8080` (jika backend dijalankan lokal) atau `localhost:8081` (jika menjalankan stack penuh via Docker Compose), lalu isi **Payment Notification URL** di dashboard Midtrans Sandbox dengan `https://<tunnel>/api/payments/midtrans/notification`.

---

## 4. Konvensi Kode

**Rust**
- Format: `rustfmt` default. Lint: `clippy` tanpa warning.
- Error: satu tipe `AppError` (di `error.rs`) yang di-map ke response JSON sesuai `API.md`.
- Query: gunakan `sqlx::query!` / `query_as!` (compile-time checked) dan commit folder `.sqlx/`.
- Layering: `routes` (HTTP) → `services` (logika bisnis) → `db` (query). Route tidak boleh berisi SQL.
- Logging: `tracing`. Jangan log data sensitif (nomor HP penuh, token, server key).

**TypeScript / React**
- `strict: true`. Komponen fungsi, file `PascalCase.tsx`, hook `useXxx.ts`.
- Semua panggilan API lewat `src/api/`. Komponen tidak memanggil `fetch` langsung.
- Gunakan komponen shadcn/ui dan token di `DESIGN.md`. Jangan hardcode warna hex di komponen.
- Teks UI dalam **Bahasa Indonesia**. Kode, nama variabel, dan komentar dalam Bahasa Inggris.

**Nama**
- DB & JSON: `snake_case`. Rust: standar (`snake_case` / `PascalCase`). TS: `camelCase` di kode, mapping dari `snake_case` di `src/api/`.

---

## 5. Git

- Branch: `main` (stabil), `feat/<singkat>`, `fix/<singkat>`.
- Commit: Conventional Commits — `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`.
- Satu tugas `TASKS.md` = satu branch/PR kecil. Sebutkan ID tugas di pesan commit (mis. `feat: availability endpoint (T2-03)`).
- Jangan commit: `.env`, `target/`, `node_modules/`, `dist/`.

---

## 6. Definisi "Selesai"

Tugas boleh dipindah ke **Done** hanya jika:
- [ ] Sesuai `PRD.md` (tidak menambah fitur di luar MVP)
- [ ] Cek kualitas (bagian 3) lulus
- [ ] Test untuk logika bisnis baru ada dan lulus
- [ ] Dokumen terkait (`DATABASE.md`, `API.md`, dst.) sudah diperbarui jika ada perubahan
- [ ] `TASKS.md` diperbarui

---

## 7. Kapan AI HARUS Bertanya

- Permintaan tidak ada di `PRD.md` atau malah ada di daftar "JANGAN DIBUAT DULU".
- Perlu library/dependency baru.
- Perlu mengubah skema database yang sudah ada di `DATABASE.md`.
- Perlu mengubah kontrak endpoint di `API.md`.
- Ada celah/ambiguitas di dokumen, atau dua dokumen saling bertentangan.
- Ada keputusan yang menyangkut uang, keamanan, atau data pelanggan.

Format bertanya: tulis singkat **apa yang bingung, opsi yang kamu lihat, dan rekomendasimu**.

---

## 8. Keamanan Minimum

- Secret hanya di `.env` (di-ignore Git). Sediakan `.env.example` tanpa nilai asli.
- Webhook Midtrans **wajib** diverifikasi `signature_key` dan diproses secara idempoten.
- Status pembayaran dipercaya hanya dari webhook / query status Midtrans, **bukan** dari frontend.
- Endpoint admin wajib `Authorization: Bearer <ADMIN_TOKEN>`.
- CORS hanya mengizinkan origin frontend yang dikonfigurasi.
- Gunakan query berparameter (SQLx) — jangan merangkai SQL dari string input.
