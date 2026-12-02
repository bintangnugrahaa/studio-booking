# ARCHITECTURE.md — Peta Struktur & Alur Data

## 1. Gambaran Besar

```
┌────────────────┐   REST/JSON    ┌───────────────────────────┐    SQLx    ┌────────────┐
│ React (Vite)   │ ─────────────► │ Rust + Axum (1 instance)  │ ─────────► │ PostgreSQL │
│ Pelanggan+Admin│ ◄───────────── │  routes → services → db   │ ◄───────── │            │
└────────────────┘                │  jobs (tokio-cron)        │            └────────────┘
                                  └──────┬──────────┬─────────┘
                                         │          │ HTTPS (reqwest)
                          webhook ◄──────┘          ├──► Midtrans (charge QRIS)
                         (Midtrans → kita)          ├──► Fonnte  (WhatsApp)
                                                    └──► Resend  (Email)
```

Monolit sederhana: **satu backend, satu database, satu frontend**. Tidak ada queue/cache terpisah. Job terjadwal berjalan **di dalam proses backend**.

## 2. Struktur Folder

```
studio-booking/
├── AGENTS.md
├── PRD.md
├── TECH_STACK.md
├── TASKS.md
├── ARCHITECTURE.md
├── DATABASE.md
├── API.md
├── DESIGN.md
├── README.md
├── docker-compose.yml
├── .env.example
├── .gitignore
├── .github/
│   └── workflows/ci.yml
├── docs/
│   ├── DEPLOY.md                   # panduan deploy VPS & checklist go-live (T7-05)
│   └── E2E_CHECKLIST.md            # daftar uji end-to-end terpandu (T7-04)
│
├── backend/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── Dockerfile
│   ├── .dockerignore
│   ├── .sqlx/                      # hasil `cargo sqlx prepare` (commit)
│   ├── migrations/                 # SQL migrasi berurutan: 0001_*.sql, 0002_*.sql
│   └── src/
│       ├── main.rs                 # startup: config, pool, router, scheduler
│       ├── config.rs               # baca env → struct Config
│       ├── state.rs                # AppState { pool, config, http }
│       ├── error.rs                # AppError → response JSON (lihat API.md)
│       ├── routes/                 # LAPISAN HTTP (parse request, panggil service)
│       │   ├── mod.rs              # susun Router
│       │   ├── health.rs
│       │   ├── studio.rs
│       │   ├── availability.rs
│       │   ├── bookings.rs
│       │   ├── payments.rs         # webhook Midtrans
│       │   └── admin.rs
│       ├── middleware/
│       │   ├── mod.rs
│       │   └── admin_auth.rs       # cek Bearer ADMIN_TOKEN
│       ├── services/               # LOGIKA BISNIS (tanpa detail HTTP)
│       │   ├── admin.rs
│       │   ├── studio.rs
│       │   ├── availability.rs
│       │   ├── booking.rs
│       │   ├── payment.rs
│       │   └── notification.rs
│       ├── db/                     # QUERY SQL (satu file per tabel)
│       │   ├── settings.rs
│       │   ├── bookings.rs
│       │   ├── payments.rs
│       │   ├── notifications.rs
│       │   └── blocked_slots.rs
│       ├── models/                 # struct data + DTO request/response
│       │   ├── admin.rs
│       │   ├── studio.rs
│       │   ├── availability.rs
│       │   ├── booking.rs
│       │   ├── payment.rs
│       │   ├── notification.rs
│       │   └── mod.rs
│       ├── integrations/           # klien API pihak ketiga (reqwest)
│       │   ├── midtrans.rs
│       │   ├── fonnte.rs
│       │   └── resend.rs
│       ├── jobs/                   # tokio-cron-scheduler
│       │   ├── mod.rs              # daftar & start scheduler
│       │   ├── expire_bookings.rs
│       │   └── send_notifications.rs
│       └── util/
│           ├── phone.rs            # normalisasi nomor → 62xxx
│           ├── code.rs             # generator kode booking
│           └── time.rs             # helper Asia/Jakarta
│   └── tests/                      # integration test (butuh DB test)
│
└── frontend/
    ├── package.json
    ├── package-lock.json
    ├── Dockerfile
    ├── .dockerignore
    ├── nginx.conf
    ├── vite.config.ts
    ├── components.json             # konfigurasi shadcn
    ├── index.html
    └── src/
        ├── main.tsx
        ├── App.tsx                 # definisi route
        ├── index.css               # @import "tailwindcss" + token @theme
        ├── api/                    # SATU-SATUNYA tempat fetch ke backend
        │   ├── client.ts           # fetch wrapper + error handling
        │   ├── studio.ts
        │   ├── bookings.ts
        │   └── admin.ts
        ├── types/                  # tipe TS sesuai API.md
        ├── hooks/                  # useStudio, useAvailability, useBooking, ...
        ├── lib/
        │   ├── utils.ts            # cn() dari shadcn
        │   ├── format.ts           # format Rupiah, tanggal WIB
        │   ├── slots.ts            # helper validasi rentang slot berurutan
        │   └── adminAuth.ts        # simpan & baca token admin di sessionStorage
        ├── components/
        │   ├── ui/                 # komponen shadcn (hasil `shadcn add`)
        │   ├── SlotGrid.tsx
        │   ├── BookingForm.tsx
        │   ├── PaymentQr.tsx
        │   ├── StatusBadge.tsx
        │   ├── Layout.tsx
        │   ├── AdminLayout.tsx
        │   └── AdminBookingDetailDialog.tsx
        └── pages/
            ├── HomePage.tsx            # /
            ├── BookingStatusPage.tsx   # /booking/:code
            ├── NotFoundPage.tsx
            └── admin/
                ├── AdminLoginPage.tsx      # /admin
                ├── AdminBookingsPage.tsx   # /admin/bookings
                └── AdminBlocksPage.tsx     # /admin/blocks
```

## 3. Di Mana Menaruh File Baru?

| Kamu mau menambah… | Taruh di |
|---|---|
| Endpoint baru | `backend/src/routes/<nama>.rs` + daftarkan di `routes/mod.rs` + dokumentasikan di `API.md` |
| Aturan bisnis | `backend/src/services/` |
| Query SQL | `backend/src/db/` (nama file = nama tabel) |
| Struct request/response | `backend/src/models/` |
| Panggilan ke layanan luar | `backend/src/integrations/` |
| Tugas terjadwal | `backend/src/jobs/` + daftarkan di `jobs/mod.rs` |
| Perubahan skema DB | `backend/migrations/000N_<deskripsi>.sql` (file baru) + update `DATABASE.md` |
| Halaman | `frontend/src/pages/` + route di `App.tsx` |
| Komponen reusable | `frontend/src/components/` (shadcn → `components/ui/`) |
| Panggilan API dari UI | `frontend/src/api/` + tipe di `frontend/src/types/` |
| Helper umum | `backend/src/util/` atau `frontend/src/lib/` |

## 4. Aturan Dependensi Antar Lapisan

```
routes ──► services ──► db
   │           │
   │           └──► integrations
   └──► models (dipakai semua)
jobs ──► services
```

- `routes` **tidak** berisi SQL atau logika bisnis.
- `db` **tidak** memanggil `services` atau `integrations`.
- `services` boleh memanggil `db` dan `integrations`.
- Frontend: `pages` → `hooks` → `api`. Komponen tidak memanggil `fetch`.

## 5. Alur Data Utama

### A. Membuat booking + QRIS

```
Frontend            Backend (routes → services)                     DB / Eksternal
   │ POST /api/bookings │                                                │
   │───────────────────►│ validasi input, normalisasi WA                 │
   │                    │ BEGIN; advisory lock                           │
   │                    │ cek blocked_slots + hitung total               │
   │                    │ INSERT bookings(pending_payment, expires_at)───► constraint cegah overlap
   │                    │ COMMIT                                         │
   │                    │ POST /v2/charge (QRIS) ────────────────────────► Midtrans
   │                    │ INSERT payments(qr_string, qr_url) ────────────► DB
   │◄───────────────────│ 201 {booking, payment}                         │
   │ redirect /booking/:code → tampilkan QR, polling GET /api/bookings/:code
```

Jika charge Midtrans gagal setelah booking dibuat → booking langsung di-set `cancelled`, kembalikan error `PAYMENT_PROVIDER_ERROR`.

### B. Webhook pembayaran

```
Midtrans ─► POST /api/payments/midtrans/notification
            1. verifikasi signature_key (SHA-512)    ── salah → 401, berhenti
            2. cari payment via order_id
            3. BEGIN; kunci baris payment (FOR UPDATE)
            4. status "settlement"/"capture" & booking masih pending_payment
                  → payments.status=settlement, booking=confirmed
                  → buat baris notifications (konfirmasi, H-1, 2 jam)
               status "expire"  → payment=expire, booking=expired
               status "cancel"/"deny" → payment diperbarui, booking=cancelled
               status sudah final / duplikat → abaikan (idempoten)
            5. COMMIT; balas 200 OK
```

### C. Job terjadwal (di dalam backend)

| Job | Jadwal (cron 6 field) | Tugas |
|---|---|---|
| `expire_bookings` | `0 * * * * *` (tiap menit) | `pending_payment` dengan `expires_at < now()` → `expired` (+ payment `expire`) |
| `send_notifications` | `0 * * * * *` (tiap menit) | Ambil `notifications` `pending` dengan `scheduled_at <= now()`, kirim via Fonnte/Resend, tandai `sent` / catat `failed` (retry ≤ 3) |

Pengambilan baris notifikasi memakai `FOR UPDATE SKIP LOCKED` agar aman jika proses berjalan dobel.

## 6. Cara Menghindari Double Booking (Tiga Lapis)

1. **Cek aplikasi** — service ketersediaan menolak slot yang sudah terisi/diblokir.
2. **Advisory lock** — `pg_advisory_xact_lock` di awal transaksi pembuatan booking dan pembuatan blokir, agar cek `bookings` dan `blocked_slots` tidak balapan.
3. **Constraint database** — exclusion constraint `tstzrange(start_at, end_at) WITH &&` pada booking aktif. Ini jaring pengaman terakhir; pelanggaran → `SLOT_TAKEN`.

## 7. Konfigurasi & Lingkungan

| Lingkungan | DB | Midtrans | Catatan |
|---|---|---|---|
| Lokal | Docker Compose `db` | Sandbox | Webhook via tunnel |
| Production | Postgres terkelola / container | Production key | HTTPS wajib, set Notification URL |

Port default: backend `8080` (internal di Docker), frontend dev `5173`, frontend Docker `8081`, PostgreSQL `5432`.
