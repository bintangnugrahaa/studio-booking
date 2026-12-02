# Panduan Deploy & Checklist Go-Live (1 VPS)

Panduan ini menjelaskan cara men-deploy **Studio Booking** ke satu VPS Linux menggunakan **Docker Compose** dan **reverse proxy HTTPS** (Caddy atau Nginx + Certbot), serta checklist verifikasi sebelum membuka sistem ke pelanggan nyata.

Dokumen terkait: [README.md](../README.md) · [.env.example](../.env.example) · [docker-compose.yml](../docker-compose.yml) · [E2E_CHECKLIST.md](E2E_CHECKLIST.md)

---

## 1. Gambaran Arsitektur di VPS

```text
Internet (HTTPS :443)
   │
   ▼
Reverse Proxy di Host VPS (Caddy / Nginx + TLS)
   │  proxy ke 127.0.0.1:8081
   ▼
Container frontend (Nginx :80)
   ├── /*     ──► file statis React (SPA fallback ke /index.html)
   └── /api/* ──► Container backend (Axum :8080) ──► Container db (PostgreSQL 17 :5432)
```

---

## 2. Prasyarat VPS & Firewall

1. Satu VPS Linux (mis. Ubuntu 24.04 LTS; minimal 1 vCPU, 1–2 GB RAM) dengan **Docker Engine**, **Docker Compose v2**, dan **Git** terpasang.
2. Satu domain/subdomain (mis. `booking.domainkamu.com`) dengan DNS `A` record mengarah ke IP publik VPS.
3. **Atur firewall jaringan (Security Group penyedia VPS + `ufw`)**:
   - Buka **hanya** port `22` (SSH), `80` (HTTP untuk redirect/ACME TLS), dan `443` (HTTPS).
   - **Tutup port `5432` (PostgreSQL) dan `8081` (Nginx container)** dari akses internet publik.

> **Penting:** Docker mengelola aturan `iptables` secara langsung sehingga port yang dipublish di `docker-compose.yml` (`5432` dan `8081`) bisa menembus `ufw` jika tidak dibatasi di firewall cloud/Security Group atau diblokir di chain `DOCKER-USER`. Pastikan firewall cloud penyedia VPS hanya mengizinkan masuk ke port `22`, `80`, dan `443`.

---

## 3. Siapkan Repo & `.env` Production

1. Masuk ke server dan clone repo ke direktori kerja (mis. `/opt/studio-booking`):
   ```bash
   git clone <URL_REPO_KAMU> /opt/studio-booking
   cd /opt/studio-booking
   cp .env.example .env
   chmod 600 .env
   ```
2. Buat nilai rahasia acak yang kuat untuk `ADMIN_TOKEN` dan `POSTGRES_PASSWORD`:
   ```bash
   openssl rand -hex 32   # pakai untuk ADMIN_TOKEN
   openssl rand -hex 24   # pakai untuk POSTGRES_PASSWORD
   ```
3. Isi `.env` untuk lingkungan production (ganti `booking.domainkamu.com` dengan domain asli):
   ```env
   # App
   APP_ENV=production
   BACKEND_PORT=8080
   FRONTEND_ORIGIN=https://booking.domainkamu.com
   PUBLIC_BASE_URL=https://booking.domainkamu.com
   ADMIN_TOKEN=<hasil-openssl-rand-hex-32>

   # Database
   DATABASE_URL=postgres://studio:<password-postgres-kuat>@localhost:5432/studio_booking
   POSTGRES_USER=studio
   POSTGRES_PASSWORD=<password-postgres-kuat>
   POSTGRES_DB=studio_booking

   # Midtrans (Production)
   MIDTRANS_SERVER_KEY=<Server-Key-Production-Midtrans>
   # Opsional: isi jika memakai Signature Secret Key terpisah di Midtrans Dashboard
   MIDTRANS_SIGNATURE_KEY=
   MIDTRANS_IS_PRODUCTION=true

   # Fonnte (WhatsApp)
   FONNTE_TOKEN=<Token-Perangkat-Fonnte>

   # Resend (Email)
   RESEND_API_KEY=<API-Key-Resend>
   EMAIL_FROM="Nama Studio <no-reply@domainkamu.com>"
   ```

> **Catatan keamanan:** Jangan menulis trailing slash `/` di akhir `FRONTEND_ORIGIN` dan `PUBLIC_BASE_URL`. Saat `APP_ENV=production`, backend menolak startup bila `MIDTRANS_SERVER_KEY`, `FONNTE_TOKEN`, atau `RESEND_API_KEY` kosong.

---

## 4. Konfigurasi Layanan Pihak Ketiga (Production)

### A. Midtrans Production
1. Masuk ke **Midtrans Dashboard** dan ubah mode dari Sandbox ke **Production** (pastikan metode **QRIS** sudah aktif di akun merchant).
2. Buka **Settings > Access Keys**, salin **Server Key** Production ke `MIDTRANS_SERVER_KEY` di `.env`, dan set:
   ```env
   MIDTRANS_IS_PRODUCTION=true
   ```
   *(Jika dashboard menampilkan **Signature Secret Key** terpisah dan kamu menggunakannya untuk verifikasi webhook, isi juga `MIDTRANS_SIGNATURE_KEY`.)*
3. Buka **Settings > Configuration** di dashboard Production, lalu isi **Payment Notification URL** dengan:
   ```text
   https://booking.domainkamu.com/api/payments/midtrans/notification
   ```

### B. Resend (Verifikasi Domain Email)
1. Masuk ke dashboard **Resend > Domains > Add Domain**, masukkan domain kamu (mis. `domainkamu.com` atau subdomain `mail.domainkamu.com`).
2. Tambahkan seluruh DNS record (**SPF**, **DKIM**, serta **DMARC** sesuai petunjuk Resend) di penyedia DNS domain kamu hingga status berubah menjadi **Verified**.
3. Pastikan `EMAIL_FROM` di `.env` memakai alamat pada domain terverifikasi tersebut (bukan `onboarding@resend.dev`) dan `RESEND_API_KEY` aktif.

### C. Fonnte (Perangkat WhatsApp)
1. Masuk ke dashboard **Fonnte**, sambungkan nomor WhatsApp studio dengan memindai QR perangkat (**Scan QR**) hingga status perangkat menunjukkan **Connected**.
2. Pastikan nomor WhatsApp tersebut tetap aktif/terhubung, lalu salin token perangkat ke `FONNTE_TOKEN` di `.env`.

---

## 5. Build & Jalankan Stack

1. Jalankan container di background:
   ```bash
   cd /opt/studio-booking
   docker compose up --build -d
   ```
   Container `backend` otomatis menjalankan migrasi SQLx (`0001`–`0003`) saat startup dan menyalakan scheduler per menit (`expire_bookings` & `send_notifications`).
2. Verifikasi semua container sehat dan endpoint hidup:
   ```bash
   docker compose ps
   curl -fsS http://127.0.0.1:8081/api/health
   ```
   Output yang diharapkan: `{"status":"ok"}`.
3. **(Opsional) Sesuaikan data studio** (nama studio, jam buka/tutup, harga per jam) di baris `id = 1` tabel `studio_settings`:
   ```bash
   docker compose exec db psql -U studio -d studio_booking -c \
     "UPDATE studio_settings SET name = 'Nama Studio Kamu', open_hour = 9, close_hour = 21, price_per_hour = 100000, updated_at = now() WHERE id = 1;"
   ```

---

## 6. Pasang Reverse Proxy HTTPS

Midtrans Production mewajibkan endpoint webhook berjalan di atas **HTTPS**. Pilih salah satu reverse proxy di host VPS:

### Opsi A — Caddy (Paling Sederhana, TLS Otomatis)

Install Caddy, lalu edit `/etc/caddy/Caddyfile`:

```caddy
booking.domainkamu.com {
    reverse_proxy 127.0.0.1:8081
}
```

Terapkan konfigurasi:

```bash
sudo systemctl reload caddy
```

Caddy otomatis menerbitkan dan memperpanjang sertifikat Let's Encrypt serta mengarahkan HTTP (`:80`) ke HTTPS (`:443`).

### Opsi B — Nginx + Certbot

Install `nginx` dan `certbot` (`python3-certbot-nginx`), lalu buat `/etc/nginx/sites-available/studio-booking`:

```nginx
server {
    listen 80;
    server_name booking.domainkamu.com;

    location / {
        proxy_pass http://127.0.0.1:8081;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

Aktifkan konfigurasi dan terbitkan sertifikat HTTPS:

```bash
sudo ln -s /etc/nginx/sites-available/studio-booking /etc/nginx/sites-enabled/
sudo nginx -t && sudo systemctl reload nginx
sudo certbot --nginx -d booking.domainkamu.com
```

Verifikasi akses publik HTTPS:

```bash
curl -fsS https://booking.domainkamu.com/api/health
```

---

## 7. Backup PostgreSQL Berkala

Siapkan direktori backup dan jalankan backup manual terlebih dahulu untuk memverifikasi proses:

```bash
sudo mkdir -p /var/backups/studio-booking
cd /opt/studio-booking
set -a && . ./.env && set +a
docker compose exec -T db pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" | gzip > /var/backups/studio-booking/studio_manual_$(date +%F_%H%M).sql.gz
```

Jadwalkan backup otomatis setiap hari pukul `02:00` dengan menyimpan 14 hari terakhir via `crontab -e`:

```cron
0 2 * * * cd /opt/studio-booking && set -a && . ./.env && set +a && docker compose exec -T db pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" | gzip > /var/backups/studio-booking/studio_$(date +\%F_\%H\%M).sql.gz && find /var/backups/studio-booking -name 'studio_*.sql.gz' -mtime +14 -delete
```

> **Saran praktis:** Salin file backup ke penyimpanan eksternal (object storage atau mesin lain) secara berkala agar tetap aman jika disk VPS bermasalah. Untuk uji restore ke database baru/kosong: `gunzip -c /var/backups/studio-booking/<file>.sql.gz | docker compose exec -T db psql -U "$POSTGRES_USER" -d "$POSTGRES_DB"`.

---

## 8. Cara Melihat Log & Update Aplikasi

- **Lihat status semua container**:
  ```bash
  cd /opt/studio-booking
  docker compose ps
  ```
- **Lihat log backend real-time** (HTTP request, webhook Midtrans, scheduler `expire_bookings` & `send_notifications`):
  ```bash
  docker compose logs -f --tail=100 backend
  ```
- **Lihat log frontend (Nginx) atau database**:
  ```bash
  docker compose logs -f --tail=100 frontend
  docker compose logs -f --tail=100 db
  ```
- **Ubah level log sementara (opsional)**: Tambahkan `RUST_LOG=debug,tower_http=info` di `.env` lalu restart container backend (`docker compose up -d backend`). Kembalikan ke default setelah selesai.
- **Deploy pembaruan kode**:
  ```bash
  cd /opt/studio-booking
  git pull origin main
  docker compose up --build -d
  ```

---

## 9. Checklist Go-Live Production

Pastikan seluruh item di bawah ini sudah dicentang sebelum aplikasi dibuka ke pelanggan:

### Kualitas & Uji Fungsional
- [ ] Seluruh skenario di [E2E_CHECKLIST.md](E2E_CHECKLIST.md) lulus di lingkungan Sandbox / staging.
- [ ] Cek kualitas backend (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) dan frontend (`npm run lint`, `npm run build`) lulus (CI GitHub Actions hijau).

### Keamanan & Konfigurasi Produksi
- [ ] Tidak ada file secret (`.env`, API key, Server Key, token) yang masuk ke repo atau riwayat commit Git (`git status` bersih, `.env` ter-ignore).
- [ ] `APP_ENV=production` aktif di `.env`.
- [ ] `ADMIN_TOKEN` memakai string acak panjang (`>= 32` karakter) dan `POSTGRES_PASSWORD` sudah diganti dari nilai default.
- [ ] `FRONTEND_ORIGIN` (CORS) dan `PUBLIC_BASE_URL` diset tepat ke domain produksi HTTPS (mis. `https://booking.domainkamu.com`, tanpa trailing slash).
- [ ] HTTPS aktif dengan sertifikat TLS valid; akses HTTP otomatis redirect ke HTTPS.
- [ ] Firewall VPS / Security Group hanya membuka port `22`, `80`, dan `443` (port `5432` dan `8081` tidak bisa diakses langsung dari internet publik).
- [ ] Data studio (`studio_settings` id `1`: nama, jam operasional, `price_per_hour`) sudah disesuaikan.

### Kesiapan Layanan Pihak Ketiga (Production)
- [ ] Midtrans memakai **Server Key Production**, `MIDTRANS_IS_PRODUCTION=true` (serta `MIDTRANS_SIGNATURE_KEY` jika dipakai), dan **Payment Notification URL** di Midtrans Dashboard Production diset ke `https://<domain>/api/payments/midtrans/notification`.
- [ ] Domain email di **Resend** berstatus **Verified** (SPF/DKIM terpasang) dan `EMAIL_FROM` menggunakan alamat di domain tersebut dengan `RESEND_API_KEY` aktif.
- [ ] Perangkat WhatsApp di dashboard **Fonnte** berstatus **Connected** dengan `FONNTE_TOKEN` aktif.

### Operasional & Smoke Test Akhir
- [ ] Cron backup PostgreSQL berkala aktif dan file hasil `pg_dump` terverifikasi tidak kosong.
- [ ] `curl -fsS https://<domain>/api/health` mengembalikan `{"status":"ok"}` dan log `docker compose logs backend` bersih tanpa error startup.
- [ ] **Uji transaksi kecil nyata**: buat 1 booking melalui `https://<domain>/` → pindai QRIS dan bayar sungguhan → pastikan status di `/booking/:code` berubah otomatis menjadi **Terkonfirmasi**, pesan WhatsApp & email konfirmasi masuk dengan tautan domain produksi, cek detailnya di `/admin`, lalu batalkan booking uji jika diperlukan (refund manual lewat dashboard Midtrans bila perlu).
