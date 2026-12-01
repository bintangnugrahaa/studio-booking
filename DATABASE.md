# DATABASE.md — Skema Database (Sumber Kebenaran)

> AI **wajib** memakai nama tabel & kolom persis seperti di sini. Tidak boleh mengarang kolom. Mau mengubah skema? Buat **migrasi baru**, lalu update dokumen ini di commit yang sama.

- DBMS: PostgreSQL 17
- Konvensi: `snake_case`, PK `uuid` (`gen_random_uuid()`), waktu `timestamptz` (UTC), uang `integer` (Rupiah).
- Ekstensi: `btree_gist`.
- Migrasi: `backend/migrations/` dijalankan oleh `sqlx migrate`.

## 1. Diagram Relasi

```
studio_settings (1 baris)

bookings 1 ──── 1..n payments
   │
   └──── 1 ──── 0..n notifications

blocked_slots (berdiri sendiri)
```

## 2. Enum

```sql
CREATE TYPE booking_status AS ENUM ('pending_payment', 'confirmed', 'expired', 'cancelled');
CREATE TYPE payment_status AS ENUM ('pending', 'settlement', 'expire', 'cancel', 'deny');
CREATE TYPE notification_channel AS ENUM ('whatsapp', 'email');
CREATE TYPE notification_type AS ENUM ('booking_confirmed', 'reminder_h1', 'reminder_2h');
CREATE TYPE notification_status AS ENUM ('pending', 'sent', 'failed');
```

## 3. Tabel

### `studio_settings` (selalu tepat 1 baris, `id = 1`)

| Kolom | Tipe | Null | Keterangan |
|---|---|---|---|
| `id` | smallint PK | no | selalu `1` (`CHECK (id = 1)`) |
| `name` | text | no | Nama studio |
| `open_hour` | smallint | no | Jam buka (0–23), default 9 |
| `close_hour` | smallint | no | Jam tutup (1–24), default 21; `CHECK (close_hour > open_hour)` |
| `price_per_hour` | integer | no | Rupiah, `CHECK (> 0)` |
| `max_hours_per_booking` | smallint | no | Default 4 |
| `max_days_ahead` | smallint | no | Default 30 |
| `min_lead_minutes` | smallint | no | Default 60 |
| `payment_expiry_minutes` | smallint | no | Default 15 |
| `updated_at` | timestamptz | no | default `now()` |

Seed:

```sql
INSERT INTO studio_settings (id, name, open_hour, close_hour, price_per_hour,
  max_hours_per_booking, max_days_ahead, min_lead_minutes, payment_expiry_minutes)
VALUES (1, 'Studio Kami', 9, 21, 100000, 4, 30, 60, 15);
```

### `bookings`

| Kolom | Tipe | Null | Keterangan |
|---|---|---|---|
| `id` | uuid PK | no | default `gen_random_uuid()` |
| `code` | text UNIQUE | no | 10 karakter acak huruf besar/angka (tanpa 0/O/1/I), dipakai di URL publik |
| `customer_name` | text | no | |
| `customer_phone` | text | no | Format `62xxxxxxxxxx` |
| `customer_email` | text | no | |
| `notes` | text | yes | |
| `start_at` | timestamptz | no | Tepat di jam bulat WIB |
| `end_at` | timestamptz | no | `CHECK (end_at > start_at)` |
| `duration_hours` | smallint | no | 1–4 |
| `total_amount` | integer | no | `price_per_hour × duration_hours`, dihitung backend |
| `status` | booking_status | no | default `pending_payment` |
| `expires_at` | timestamptz | no | batas bayar (`created_at + payment_expiry_minutes`) |
| `cancelled_at` | timestamptz | yes | |
| `cancel_reason` | text | yes | |
| `created_at` | timestamptz | no | default `now()` |
| `updated_at` | timestamptz | no | default `now()` |

Constraint & indeks:

```sql
-- Anti double-booking: booking aktif tidak boleh overlap
ALTER TABLE bookings ADD CONSTRAINT bookings_no_overlap
  EXCLUDE USING gist (tstzrange(start_at, end_at, '[)') WITH &&)
  WHERE (status IN ('pending_payment', 'confirmed'));

CREATE INDEX idx_bookings_start_at ON bookings (start_at);
CREATE INDEX idx_bookings_status_expires ON bookings (status, expires_at);
```

> Catatan: booking `pending_payment` yang sudah lewat `expires_at` tapi belum diproses job **masih menahan slot** di constraint. Job `expire_bookings` jalan tiap menit; query ketersediaan tetap boleh menganggap slot itu bebas **hanya setelah** statusnya berubah `expired`.

### `payments`

| Kolom | Tipe | Null | Keterangan |
|---|---|---|---|
| `id` | uuid PK | no | |
| `booking_id` | uuid FK → `bookings(id)` | no | `ON DELETE RESTRICT` |
| `midtrans_order_id` | text UNIQUE | no | Format: `BK-<code>` |
| `midtrans_transaction_id` | text | yes | dari respons Midtrans |
| `gross_amount` | integer | no | sama dengan `bookings.total_amount` |
| `status` | payment_status | no | default `pending` |
| `qr_string` | text | yes | string QRIS |
| `qr_url` | text | yes | URL gambar QR dari Midtrans |
| `expires_at` | timestamptz | no | sama dengan `bookings.expires_at` |
| `paid_at` | timestamptz | yes | diisi saat `settlement` |
| `raw_notification` | jsonb | yes | payload webhook terakhir (audit) |
| `created_at` | timestamptz | no | default `now()` |
| `updated_at` | timestamptz | no | default `now()` |

```sql
CREATE INDEX idx_payments_booking_id ON payments (booking_id);
```

### `notifications`

| Kolom | Tipe | Null | Keterangan |
|---|---|---|---|
| `id` | uuid PK | no | |
| `booking_id` | uuid FK → `bookings(id)` | no | `ON DELETE CASCADE` |
| `channel` | notification_channel | no | `whatsapp` / `email` |
| `type` | notification_type | no | `booking_confirmed`, `reminder_h1`, `reminder_2h` |
| `recipient` | text | no | nomor `62xxx` atau email |
| `scheduled_at` | timestamptz | no | kapan harus dikirim |
| `status` | notification_status | no | default `pending` |
| `attempts` | smallint | no | default 0, maksimal 3 |
| `last_error` | text | yes | |
| `sent_at` | timestamptz | yes | |
| `created_at` | timestamptz | no | default `now()` |
| `updated_at` | timestamptz | no | default `now()` |

```sql
-- Mencegah notifikasi ganda untuk booking+channel+jenis yang sama
ALTER TABLE notifications
  ADD CONSTRAINT notifications_unique UNIQUE (booking_id, channel, type);

CREATE INDEX idx_notifications_due ON notifications (status, scheduled_at)
  WHERE status = 'pending';
```

### `blocked_slots`

| Kolom | Tipe | Null | Keterangan |
|---|---|---|---|
| `id` | uuid PK | no | |
| `start_at` | timestamptz | no | kelipatan jam |
| `end_at` | timestamptz | no | `CHECK (end_at > start_at)` |
| `reason` | text | yes | mis. "Libur", "Maintenance" |
| `created_at` | timestamptz | no | default `now()` |

```sql
-- Blokir tidak boleh saling overlap
ALTER TABLE blocked_slots ADD CONSTRAINT blocked_slots_no_overlap
  EXCLUDE USING gist (tstzrange(start_at, end_at, '[)') WITH &&);
```

> Overlap antara `bookings` dan `blocked_slots` tidak bisa dijaga constraint (beda tabel). Dijaga oleh **advisory lock + cek di transaksi** (lihat `ARCHITECTURE.md` bagian 6). Menambah blokir pada rentang yang sudah punya booking aktif → ditolak dengan `SLOT_TAKEN`.

## 4. Query Penting (acuan)

**Slot terisi pada rentang hari tertentu**

```sql
SELECT start_at, end_at FROM bookings
WHERE status IN ('pending_payment', 'confirmed')
  AND tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
UNION ALL
SELECT start_at, end_at FROM blocked_slots
WHERE tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)');
```

**Expire booking (job)**

```sql
UPDATE bookings SET status = 'expired', updated_at = now()
WHERE status = 'pending_payment' AND expires_at < now()
RETURNING id;
```

**Notifikasi jatuh tempo (job)**

```sql
SELECT n.* FROM notifications n
JOIN bookings b ON b.id = n.booking_id
WHERE n.status = 'pending' AND n.scheduled_at <= now() AND n.attempts < 3
ORDER BY n.scheduled_at
LIMIT 20
FOR UPDATE OF n SKIP LOCKED;
```

## 5. Aturan Data

- Tidak ada hard delete untuk `bookings` dan `payments` (jejak keuangan). Pembatalan = ubah `status`.
- `updated_at` diperbarui manual di query `UPDATE` (tanpa trigger, agar sederhana).
- Jangan simpan data kartu/rekening. QR dan status dari Midtrans sudah cukup.
- Data pribadi (nama, WA, email) hanya dipakai untuk booking & notifikasi; jangan dicetak penuh di log.
