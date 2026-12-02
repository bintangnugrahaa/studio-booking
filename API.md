# API.md — Kontrak Endpoint Backend

> AI **wajib** memakai URL, nama field, dan bentuk respons persis seperti di sini. Mau ubah kontrak? Tanya dulu, lalu update dokumen ini.

## 1. Konvensi

- Base path: `/api`. Format: JSON (`Content-Type: application/json`), field `snake_case`.
- Waktu dalam respons: **ISO 8601 dengan offset WIB**, contoh `2026-12-10T09:00:00+07:00`. Input tanggal: `YYYY-MM-DD` (WIB).
- Uang: integer Rupiah.
- Auth admin: header `Authorization: Bearer <ADMIN_TOKEN>`.
- Tidak ada versi URL di MVP (`/api/...`, bukan `/api/v1/...`).

### Format error (semua endpoint)

```json
{
  "error": {
    "code": "SLOT_TAKEN",
    "message": "Slot yang dipilih sudah tidak tersedia.",
    "details": { "field": "start_at" }
  }
}
```

`details` opsional.

| HTTP | `code` | Kapan |
|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid (`details.fields` berisi daftar field + pesan) |
| 401 | `UNAUTHORIZED` | Token admin salah/tidak ada; signature webhook salah |
| 404 | `NOT_FOUND` | Data tidak ditemukan |
| 409 | `SLOT_TAKEN` | Slot sudah terisi / diblokir |
| 409 | `INVALID_STATE` | Aksi tidak diizinkan pada status saat ini (mis. batalkan booking yang sudah expired) |
| 422 | `OUTSIDE_RULES` | Di luar aturan (lewat jam operasional, terlalu jauh, kurang dari lead time, durasi > maks) |
| 502 | `PAYMENT_PROVIDER_ERROR` | Gagal membuat charge di Midtrans |
| 500 | `INTERNAL_ERROR` | Kesalahan tak terduga (jangan bocorkan detail) |

### Enum status

- `booking.status`: `pending_payment` | `confirmed` | `expired` | `cancelled`
- `payment.status`: `pending` | `settlement` | `expire` | `cancel` | `deny`

---

## 2. Endpoint Publik

### `GET /api/health`
Respons `200`:
```json
{ "status": "ok" }
```

### `GET /api/studio`
Info studio untuk UI.

Respons `200`:
```json
{
  "name": "Studio Kami",
  "open_hour": 9,
  "close_hour": 21,
  "price_per_hour": 100000,
  "max_hours_per_booking": 4,
  "max_days_ahead": 30,
  "payment_expiry_minutes": 15,
  "timezone": "Asia/Jakarta"
}
```

### `GET /api/availability?date=YYYY-MM-DD`
Daftar slot 1 jam pada tanggal tersebut.

Respons `200`:
```json
{
  "date": "2026-12-10",
  "slots": [
    { "start_at": "2026-12-10T09:00:00+07:00", "end_at": "2026-12-10T10:00:00+07:00", "available": true },
    { "start_at": "2026-12-10T10:00:00+07:00", "end_at": "2026-12-10T11:00:00+07:00", "available": false }
  ]
}
```

Error: `400 VALIDATION_ERROR` (format tanggal salah), `422 OUTSIDE_RULES` (tanggal lampau / lebih dari `max_days_ahead`).

### `POST /api/bookings`
Buat booking + charge QRIS.

Request:
```json
{
  "start_at": "2026-12-10T09:00:00+07:00",
  "duration_hours": 2,
  "customer_name": "Budi Santoso",
  "customer_phone": "081234567890",
  "customer_email": "budi@example.com",
  "notes": "Bawa 3 orang"
}
```

Validasi:
- `start_at`: tepat jam bulat, dalam jam operasional (`start + durasi ≤ close_hour`), ≥ `min_lead_minutes` dari sekarang, ≤ `max_days_ahead`.
- `duration_hours`: 1 – `max_hours_per_booking`.
- `customer_name`: 2–100 karakter. `customer_phone`: diterima `08…`, `62…`, atau `+62…`, disimpan `62…`. `customer_email`: format email valid. `notes`: opsional, maks. 500 karakter.

Respons `201`:
```json
{
  "booking": {
    "code": "K7M2QX9HTA",
    "status": "pending_payment",
    "start_at": "2026-12-10T09:00:00+07:00",
    "end_at": "2026-12-10T11:00:00+07:00",
    "duration_hours": 2,
    "total_amount": 200000,
    "customer_name": "Budi Santoso",
    "expires_at": "2026-12-02T00:45:00+07:00"
  },
  "payment": {
    "status": "pending",
    "gross_amount": 200000,
    "qr_url": "https://api.sandbox.midtrans.com/v2/qris/.../qr-code",
    "qr_string": "000201010212...",
    "expires_at": "2026-12-02T00:45:00+07:00"
  }
}
```

Error: `400`, `409 SLOT_TAKEN`, `422 OUTSIDE_RULES`, `502 PAYMENT_PROVIDER_ERROR`.

### `GET /api/bookings/{code}`
Status booking (untuk halaman `/booking/:code` dan polling tiap ±3 detik).

Respons `200`:
```json
{
  "booking": {
    "code": "K7M2QX9HTA",
    "status": "confirmed",
    "start_at": "2026-12-10T09:00:00+07:00",
    "end_at": "2026-12-10T11:00:00+07:00",
    "duration_hours": 2,
    "total_amount": 200000,
    "customer_name": "Budi Santoso",
    "expires_at": "2026-12-02T00:45:00+07:00"
  },
  "payment": {
    "status": "settlement",
    "gross_amount": 200000,
    "qr_url": null,
    "qr_string": null,
    "expires_at": "2026-12-02T00:45:00+07:00",
    "paid_at": "2026-12-02T00:33:10+07:00"
  }
}
```

Catatan: `qr_url` dan `qr_string` hanya diisi saat `payment.status = pending`; selain itu `null`. Email/WA pelanggan **tidak** dikembalikan di endpoint publik.
Error: `404 NOT_FOUND`.

### `POST /api/payments/midtrans/notification`
Webhook dari Midtrans. **Bukan untuk frontend.**

Request: payload notifikasi Midtrans (antara lain `order_id`, `status_code`, `gross_amount`, `transaction_status`, `transaction_id`, `signature_key`).

Proses: verifikasi `signature_key = SHA512(order_id + status_code + gross_amount + SecretKey)` (`SecretKey` memakai `MIDTRANS_SIGNATURE_KEY` jika diisi, atau `MIDTRANS_SERVER_KEY`) → salah ⇒ `401 UNAUTHORIZED`. Lalu proses idempoten (lihat `ARCHITECTURE.md` bagian 5B).

Pemetaan `transaction_status`:

| Midtrans | `payments.status` | `bookings.status` |
|---|---|---|
| `settlement` | `settlement` | `confirmed` |
| `pending` | `pending` | tidak berubah |
| `expire` | `expire` | `expired` |
| `cancel` | `cancel` | `cancelled` |
| `deny` | `deny` | `cancelled` |

Respons `200`: `{ "status": "ok" }` (juga untuk notifikasi duplikat / sudah final). Order ID tidak dikenal ⇒ `200` + dicatat di log (agar Midtrans tidak retry terus).

---

## 3. Endpoint Admin
Semua wajib `Authorization: Bearer <ADMIN_TOKEN>`. Tanpa/salah ⇒ `401 UNAUTHORIZED`.

### `GET /api/admin/bookings?date=YYYY-MM-DD&status=confirmed&page=1&per_page=20`
Semua query opsional. `status` salah satu enum booking. Urut `start_at` menurun.

Respons `200`:
```json
{
  "items": [
    {
      "id": "6f1c2d1e-3f55-4d8e-9a77-0c1b2a3d4e5f",
      "code": "K7M2QX9HTA",
      "status": "confirmed",
      "start_at": "2026-12-10T09:00:00+07:00",
      "end_at": "2026-12-10T11:00:00+07:00",
      "duration_hours": 2,
      "total_amount": 200000,
      "customer_name": "Budi Santoso",
      "customer_phone": "6281234567890",
      "customer_email": "budi@example.com",
      "created_at": "2026-12-02T00:30:00+07:00"
    }
  ],
  "page": 1,
  "per_page": 20,
  "total": 1
}
```

### `GET /api/admin/bookings/{id}`
Detail lengkap, termasuk `notes`, `payment`, dan daftar `notifications`.

Respons `200`:
```json
{
  "booking": { "id": "…", "code": "…", "status": "confirmed", "start_at": "…", "end_at": "…",
               "duration_hours": 2, "total_amount": 200000, "customer_name": "…",
               "customer_phone": "…", "customer_email": "…", "notes": "…",
               "cancelled_at": null, "cancel_reason": null, "created_at": "…" },
  "payment": { "status": "settlement", "gross_amount": 200000, "midtrans_order_id": "BK-K7M2QX9HTA",
               "paid_at": "…" },
  "notifications": [
    { "channel": "whatsapp", "type": "booking_confirmed", "status": "sent",
      "scheduled_at": "…", "sent_at": "…", "attempts": 1 }
  ]
}
```
Error: `404 NOT_FOUND`.

### `POST /api/admin/bookings/{id}/cancel`
Request:
```json
{ "reason": "Studio dipakai acara internal" }
```
`reason` opsional (maks. 200 karakter).

Efek: booking → `cancelled` (slot terbuka), notifikasi `pending` dibatalkan (tidak dikirim). **Tidak ada refund otomatis**; refund manual lewat dashboard Midtrans.

Respons `200`: `{ "booking": { "id": "…", "status": "cancelled", "cancelled_at": "…" } }`
Error: `404`, `409 INVALID_STATE` (hanya `pending_payment` / `confirmed` yang bisa dibatalkan).

### `GET /api/admin/blocked-slots?from=YYYY-MM-DD&to=YYYY-MM-DD`
`from`/`to` opsional (default: hari ini s/d 60 hari ke depan).

Respons `200`:
```json
{
  "items": [
    { "id": "…", "start_at": "2026-12-25T09:00:00+07:00", "end_at": "2026-12-25T21:00:00+07:00", "reason": "Libur Natal" }
  ]
}
```

### `POST /api/admin/blocked-slots`
Request:
```json
{ "start_at": "2026-12-25T09:00:00+07:00", "end_at": "2026-12-25T21:00:00+07:00", "reason": "Libur Natal" }
```
Validasi: `start_at`/`end_at` jam bulat, `end_at > start_at`, dalam hari yang sama atau lintas hari (bebas), `reason` opsional maks. 200.

Respons `201`: objek blokir (`id`, `start_at`, `end_at`, `reason`).
Error: `400`, `409 SLOT_TAKEN` (overlap dengan booking aktif atau blokir lain).

### `DELETE /api/admin/blocked-slots/{id}`
Respons `204` tanpa body. Error: `404 NOT_FOUND`.

---

## 4. Ringkasan Rute

| Method | Path | Auth | Fungsi |
|---|---|---|---|
| GET | `/api/health` | – | Cek hidup |
| GET | `/api/studio` | – | Info & aturan studio |
| GET | `/api/availability` | – | Slot per tanggal |
| POST | `/api/bookings` | – | Buat booking + QRIS |
| GET | `/api/bookings/{code}` | – | Status booking |
| POST | `/api/payments/midtrans/notification` | signature | Webhook Midtrans |
| GET | `/api/admin/bookings` | admin | Daftar booking |
| GET | `/api/admin/bookings/{id}` | admin | Detail booking |
| POST | `/api/admin/bookings/{id}/cancel` | admin | Batalkan booking |
| GET | `/api/admin/blocked-slots` | admin | Daftar blokir |
| POST | `/api/admin/blocked-slots` | admin | Tambah blokir |
| DELETE | `/api/admin/blocked-slots/{id}` | admin | Hapus blokir |

## 5. Halaman Frontend ↔ Endpoint

| Halaman | Endpoint yang dipakai |
|---|---|
| `/` | `GET /api/studio`, `GET /api/availability`, `POST /api/bookings` |
| `/booking/:code` | `GET /api/bookings/{code}` (polling) |
| `/admin` | (simpan token di `sessionStorage`; validasi dengan `GET /api/admin/bookings`) |
| `/admin/bookings` | `GET /api/admin/bookings`, `GET …/{id}`, `POST …/{id}/cancel` |
| `/admin/blocks` | `GET/POST/DELETE /api/admin/blocked-slots` |

## 6. Isi Pesan Notifikasi (acuan ringkas)

Bahasa Indonesia, singkat, selalu memuat: nama studio, tanggal & jam (WIB), durasi, kode booking, dan tautan `PUBLIC_BASE_URL/booking/{code}`.

| Jenis | Kapan | Isi inti |
|---|---|---|
| `booking_confirmed` | Segera setelah bayar | "Booking terkonfirmasi" + detail |
| `reminder_h1` | `start_at − 24 jam` | "Pengingat besok" + detail |
| `reminder_2h` | `start_at − 2 jam` | "Pengingat 2 jam lagi" + detail |
