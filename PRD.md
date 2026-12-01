# PRD.md — Product Requirements (Studio Booking)

## 1. Ringkasan

Sistem booking online untuk **satu studio dengan satu ruangan**. Pelanggan memilih tanggal dan jam, mengisi data kontak (tanpa akun), membayar penuh lewat **QRIS (Midtrans)**, lalu menerima **konfirmasi dan pengingat via WhatsApp (Fonnte) dan email (Resend)**. Admin (pemilik studio) memantau booking dan bisa memblokir jadwal.

**Prinsip:** Simple & Sederhana. Tujuan MVP: *pelanggan bisa booking dan bayar sendiri tanpa admin harus membalas chat.*

## 2. Pengguna

| Peran | Deskripsi | Akses |
|---|---|---|
| Pelanggan (guest) | Orang yang ingin menyewa studio | Tanpa akun; cukup nama, WA, email |
| Admin | Pemilik/pengelola studio | Satu admin, login dengan `ADMIN_TOKEN` |

## 3. Asumsi Default (bisa diubah, tapi ubah di dokumen ini dulu)

| Parameter | Nilai default |
|---|---|
| Durasi slot | 1 jam, mulai tepat di jam bulat (09:00, 10:00, …) |
| Jam operasional | 09:00 – 21:00 WIB (booking terakhir mulai 20:00, selesai 21:00) |
| Durasi per booking | 1–4 jam berurutan |
| Harga | Flat per jam (`price_per_hour`), contoh seed: Rp100.000 |
| Maksimum booking ke depan | 30 hari |
| Minimum waktu sebelum mulai | 60 menit dari sekarang |
| Batas bayar | **15 menit** setelah booking dibuat, lalu otomatis expired |
| Zona waktu | Asia/Jakarta (WIB) |
| Pembayaran | Bayar penuh (tanpa DP) |

## 4. Fitur MVP

### F1. Lihat jadwal & ketersediaan
- Pelanggan memilih tanggal, sistem menampilkan daftar jam: tersedia / tidak tersedia.
- Slot tidak tersedia jika: sudah ada booking `confirmed`, ada booking `pending_payment` yang belum expired, diblokir admin, atau sudah lewat.

### F2. Buat booking (tanpa akun)
- Pilih tanggal, jam mulai, dan durasi (1–4 jam).
- Isi: nama, nomor WhatsApp, email, catatan (opsional).
- Sistem menahan slot selama 15 menit dan membuat kode booking.
- **Tidak boleh terjadi double booking**, bahkan jika dua orang submit bersamaan.

### F3. Pembayaran QRIS (Midtrans)
- Setelah booking dibuat, tampilkan QR QRIS, nominal, dan hitung mundur batas bayar.
- Halaman otomatis mengecek status (polling) dan berubah saat pembayaran berhasil.
- Status pembayaran hanya berubah lewat webhook Midtrans (diverifikasi signature).
- Jika tidak dibayar dalam 15 menit: booking `expired`, slot terbuka lagi.

### F4. Konfirmasi & pengingat otomatis
- Saat pembayaran sukses: kirim **konfirmasi** via WhatsApp **dan** email.
- Kirim **pengingat H-1 (24 jam sebelum)** dan **pengingat 2 jam sebelum** via WhatsApp **dan** email.
- Jika booking dibuat kurang dari 24 jam sebelum mulai, pengingat H-1 dilewati.
- Pengiriman gagal di-retry maksimal 3 kali; reminder tidak dikirim jika booking sudah dibatalkan.

### F5. Cek status booking
- Halaman `/booking/:code` untuk melihat detail dan status (pending, confirmed, expired, cancelled).

### F6. Admin sederhana
- Login dengan token.
- Daftar booking (filter tanggal & status) dan detail booking.
- **Batalkan booking** (manual; refund diurus di luar sistem lewat dashboard Midtrans).
- Blokir / buka blokir slot (mis. libur, maintenance, booking offline).

## 5. 🚫 JANGAN DIBUAT DULU (Anti Over-Engineering)

AI **dilarang** membuat hal berikut di MVP, walau terlihat "mudah ditambah":

**Akun & pengguna**
- ❌ Registrasi/login pelanggan, riwayat booking, reset password, OAuth/Google login
- ❌ Multi-admin, role & permission, audit log

**Booking**
- ❌ Banyak ruangan / banyak studio / banyak cabang
- ❌ Reschedule mandiri oleh pelanggan
- ❌ Pembatalan mandiri / refund otomatis
- ❌ Booking berulang (recurring), paket / membership, waiting list
- ❌ Harga dinamis (peak/off-peak, weekend), kode promo, voucher, biaya tambahan / add-on
- ❌ Slot selain kelipatan 1 jam

**Pembayaran**
- ❌ DP / cicilan / pembayaran parsial
- ❌ Metode selain QRIS (VA, kartu, e-wallet langsung, transfer manual)
- ❌ Invoice PDF, faktur pajak, laporan keuangan

**Notifikasi**
- ❌ Template WA interaktif / chatbot / balasan otomatis
- ❌ Notifikasi ke admin (WA/email), SMS, push notification
- ❌ Preferensi notifikasi per pelanggan

**Produk & teknis**
- ❌ Dashboard analitik / grafik / export CSV
- ❌ Multi-bahasa (i18n) — cukup Bahasa Indonesia
- ❌ Review/rating, chat, blog, CMS
- ❌ Panel pengaturan di UI (pengaturan jam/harga diubah lewat seed/SQL dulu)
- ❌ Dark mode, PWA, aplikasi mobile native
- ❌ Redis, message queue, microservice, GraphQL, WebSocket (cukup REST + polling)
- ❌ Caching layer, rate-limit kompleks, feature flags

Jika ada ide fitur di luar daftar MVP: **catat di bagian "Backlog" `TASKS.md`**, jangan dikerjakan.

## 6. Aturan Bisnis

**Status booking**

```
pending_payment ──(webhook settlement)──► confirmed ──(waktu selesai lewat)──► (tetap confirmed; dianggap selesai)
      │                                       │
      ├──(15 menit lewat / webhook expire)──► expired
      └──(admin batalkan)──► cancelled ◄──(admin batalkan)──┘
```

- `pending_payment` menahan slot sampai `expires_at`.
- `confirmed` menahan slot permanen.
- `expired` dan `cancelled` **tidak** menahan slot.
- Tidak ada status `completed` di MVP; "selesai" = `confirmed` dengan `end_at` sudah lewat.
- Total harga = `price_per_hour × duration_hours`, dihitung di backend.
- Pelanggan hanya bisa mengakses booking lewat `code` (10 karakter acak, tidak berurutan).
- Nomor WA dinormalisasi ke format `62xxxxxxxxxx`.

## 7. Alur Utama (Happy Path)

1. Pelanggan membuka halaman utama → pilih tanggal → melihat slot.
2. Pilih jam mulai + durasi → isi nama, WA, email → klik "Booking & Bayar".
3. Backend: cek slot, buat booking `pending_payment`, buat charge QRIS di Midtrans, simpan payment.
4. Pelanggan diarahkan ke `/booking/:code`, memindai QR dan membayar.
5. Midtrans memanggil webhook → backend verifikasi → booking `confirmed` → jadwalkan notifikasi (konfirmasi sekarang, H-1, 2 jam).
6. Scheduler mengirim WA + email sesuai jadwal.

## 8. Kriteria Penerimaan (Acceptance Criteria)

- [ ] Dua request booking bersamaan untuk slot yang sama → tepat satu berhasil, satu mendapat `SLOT_TAKEN`.
- [ ] Booking yang tidak dibayar 15 menit menjadi `expired` otomatis (maks. telat 1 menit) dan slotnya kembali tersedia.
- [ ] Webhook dengan signature salah ditolak dan tidak mengubah data.
- [ ] Webhook yang sama dikirim berulang → hasil tetap sama (idempoten), notifikasi tidak terkirim ganda.
- [ ] Setelah bayar, konfirmasi WA + email terkirim; reminder H-1 dan 2 jam terkirim pada waktunya.
- [ ] Slot yang diblokir admin tidak muncul sebagai tersedia.
- [ ] UI nyaman di layar HP 360px.

## 9. Non-Fungsional

- Respons API normal < 500 ms (di luar pemanggilan Midtrans).
- Satu instance backend cukup (tidak perlu horizontal scaling).
- Secret tidak pernah masuk repo; log tidak memuat data sensitif.
- Bisa dijalankan penuh dengan `docker compose up --build`.

## 10. Metrik Keberhasilan MVP

- Pelanggan menyelesaikan booking + bayar < 3 menit.
- 0 kasus double booking.
- ≥ 95% notifikasi terkirim pada percobaan pertama.
