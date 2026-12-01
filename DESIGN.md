# DESIGN.md — Aturan Visual UI

> Tujuan: semua halaman terlihat seragam. AI **wajib** memakai token di dokumen ini dan komponen shadcn/ui. **Dilarang** hardcode warna hex, ukuran font, atau spacing acak di komponen.

## 1. Prinsip

1. **Sederhana & bersih** — banyak ruang kosong, satu aksi utama per layar.
2. **Mobile-first** — didesain untuk 360px dulu, baru diperluas ke desktop.
3. **Jelas, bukan hias** — status, harga, dan jam harus langsung terbaca.
4. **Konsisten** — komponen yang sama untuk fungsi yang sama.
5. **Bahasa Indonesia** — ramah, singkat, tanpa jargon.

## 2. Warna (token)

Didefinisikan sebagai CSS variable shadcn di `src/index.css` (Tailwind 4: lewat `:root` dan `@theme inline`). Pakai lewat class `bg-primary`, `text-muted-foreground`, dst.

| Token | Hex | Pakai untuk |
|---|---|---|
| `--background` | `#FAFAF9` | Latar halaman |
| `--foreground` | `#1C1917` | Teks utama |
| `--card` | `#FFFFFF` | Kartu, panel |
| `--card-foreground` | `#1C1917` | Teks di kartu |
| `--primary` | `#4F46E5` | Tombol utama, slot terpilih, link |
| `--primary-foreground` | `#FFFFFF` | Teks di atas primary |
| `--secondary` | `#F5F5F4` | Tombol sekunder, latar halus |
| `--secondary-foreground` | `#1C1917` | Teks di secondary |
| `--muted` | `#F5F5F4` | Latar slot tak tersedia, skeleton |
| `--muted-foreground` | `#78716C` | Teks pendukung, label |
| `--accent` | `#EEF2FF` | Hover ringan, highlight |
| `--accent-foreground` | `#3730A3` | Teks di accent |
| `--border` | `#E7E5E4` | Garis tepi |
| `--input` | `#E7E5E4` | Tepi input |
| `--ring` | `#4F46E5` | Fokus |
| `--destructive` | `#DC2626` | Error, batalkan |
| `--success` | `#16A34A` | Berhasil, `confirmed` |
| `--warning` | `#D97706` | Menunggu, hitung mundur hampir habis |

Aturan:
- Warna **primary** hanya untuk satu aksi utama per layar.
- Jangan mengandalkan warna saja untuk status; selalu sertakan teks/ikon.
- Kontras teks minimal WCAG AA (4.5:1).
- Tidak ada dark mode di MVP.

### Warna status booking (komponen `StatusBadge`)

| Status | Label UI | Gaya |
|---|---|---|
| `pending_payment` | Menunggu pembayaran | latar `warning/10`, teks `warning`, ikon `Clock` |
| `confirmed` | Terkonfirmasi | latar `success/10`, teks `success`, ikon `CheckCircle2` |
| `expired` | Kedaluwarsa | latar `muted`, teks `muted-foreground`, ikon `TimerOff` |
| `cancelled` | Dibatalkan | latar `destructive/10`, teks `destructive`, ikon `XCircle` |

## 3. Tipografi

- Font: **Inter** (400, 500, 600, 700), fallback `system-ui, sans-serif`. Satu font untuk seluruh UI.
- Angka harga & jam memakai `tabular-nums`.

| Peran | Class Tailwind | Catatan |
|---|---|---|
| Judul halaman (H1) | `text-2xl font-semibold tracking-tight md:text-3xl` | Satu per halaman |
| Judul seksi (H2) | `text-lg font-semibold` | |
| Judul kartu | `text-base font-medium` | |
| Teks isi | `text-sm md:text-base` | |
| Teks pendukung | `text-sm text-muted-foreground` | |
| Label form | `text-sm font-medium` | |
| Keterangan kecil | `text-xs text-muted-foreground` | |
| Harga besar | `text-3xl font-semibold tabular-nums` | Halaman pembayaran |

## 4. Spacing, Ukuran, Bentuk

- Skala spacing: kelipatan 4px (`1`=4, `2`=8, `3`=12, `4`=16, `6`=24, `8`=32). Hindari nilai arbitrer `[13px]`.
- Gutter halaman: `px-4` (mobile), `md:px-6`.
- Lebar konten: pelanggan `max-w-lg mx-auto` (form/pembayaran), admin `max-w-5xl mx-auto`.
- Jarak antar seksi: `space-y-6`. Jarak dalam kartu: `p-4` (mobile) / `md:p-6`, isi `space-y-4`.
- Radius: `--radius: 0.5rem` (kartu & input `rounded-lg`, tombol `rounded-md`, badge `rounded-full`).
- Bayangan: hanya `shadow-sm` pada kartu. Tidak ada bayangan besar.
- Target sentuh minimal **44×44px** (tombol tinggi `h-11` di mobile).
- Breakpoint: mobile default, `md` (768px) untuk tablet/desktop. Cukup dua tingkat.

## 5. Komponen (pakai shadcn/ui)

Komponen yang boleh di-`add`: `button`, `input`, `textarea`, `label`, `form`, `card`, `badge`, `calendar`, `popover`, `select`, `table`, `dialog`, `alert`, `alert-dialog`, `skeleton`, `sonner` (toast), `separator`.

| Kebutuhan | Pakai |
|---|---|
| Tombol utama | `Button` varian default (primary), tinggi `h-11`, lebar penuh di mobile |
| Tombol sekunder | `Button variant="secondary"` / `outline` |
| Aksi berbahaya | `Button variant="destructive"` + konfirmasi `AlertDialog` |
| Pilih tanggal | `Calendar` dalam `Popover` (atau tampil langsung di desktop) |
| Input teks | `Input` + `Label` + pesan error `text-sm text-destructive` di bawahnya |
| Notifikasi singkat | `sonner` (toast) |
| Pesan penting di halaman | `Alert` |
| Loading | `Skeleton`; di tombol: ikon `Loader2` berputar + `disabled` |
| Tabel admin | `Table` (di mobile ubah jadi daftar kartu) |

### Pola khusus

**SlotGrid** (pemilih jam)
- Grid `grid-cols-3 sm:grid-cols-4 gap-2`; tiap slot tombol `h-11`, teks jam `09:00` (WIB).
- Tersedia: `outline`, hover `accent`. Terpilih: `bg-primary text-primary-foreground`. Tidak tersedia: `bg-muted text-muted-foreground line-through`, `disabled`.
- Durasi (1–4 jam): `ToggleGroup`-style tombol segmented di atas grid, atau `Select` sederhana. Rentang terpilih disorot berurutan.
- Ringkasan di bawah grid: "Rabu, 10 Des 2026 · 09:00–11:00 (2 jam) · Rp200.000".

**PaymentQr** (halaman pembayaran)
- Kartu tengah: QR (`aspect-square`, max 280px, latar putih, padding 16px), nominal besar, hitung mundur `mm:ss`.
- Hitung mundur `warning` saat < 2 menit. Di bawahnya teks: "Buka aplikasi bank atau e-wallet, pilih Scan QRIS."
- Setelah `confirmed`: ganti dengan ikon `CheckCircle2` besar (`success`) + ringkasan booking.

**Layout**
- Header sederhana: nama studio (kiri). Footer kecil: info kontak.
- Admin: header dengan tab "Booking" dan "Blokir Jadwal", tombol keluar.

## 6. Ikon (Lucide React)

- Impor per ikon: `import { Clock } from "lucide-react"`.
- Ukuran: `size-4` (di teks/tombol), `size-5` (judul), `size-10`+ (state kosong/sukses).
- Stroke default (`strokeWidth` 1.75 bila perlu disetel global); warna mengikuti `currentColor`.
- Ikon yang dipakai: `Calendar`, `Clock`, `CheckCircle2`, `XCircle`, `TimerOff`, `Loader2`, `QrCode`, `Phone`, `Mail`, `Ban`, `Trash2`, `LogOut`, `AlertCircle`.

## 7. Format Tampilan

| Data | Format | Contoh |
|---|---|---|
| Uang | `Intl.NumberFormat('id-ID', {style:'currency', currency:'IDR', maximumFractionDigits:0})` | `Rp200.000` |
| Tanggal | `Intl.DateTimeFormat('id-ID', {weekday:'long', day:'numeric', month:'long', year:'numeric', timeZone:'Asia/Jakarta'})` | Rabu, 10 Desember 2026 |
| Jam | 24 jam, `HH:mm`, tambah "WIB" di ringkasan | `09:00–11:00 WIB` |
| Nomor WA | tampilkan `0812-3456-7890` | |
| Hitung mundur | `mm:ss` | `14:32` |

Semua format lewat helper di `src/lib/format.ts`. Jangan format manual di komponen.

## 8. State & Salinan Teks

Setiap layar data wajib punya tiga state: **loading** (skeleton), **kosong**, **error** (pesan + tombol "Coba lagi").

| Situasi | Teks |
|---|---|
| Slot diambil orang lain | "Maaf, jam itu baru saja dipesan orang lain. Silakan pilih jam lain." |
| Booking kedaluwarsa | "Waktu pembayaran habis. Silakan buat booking baru." |
| Pembayaran berhasil | "Pembayaran berhasil! Detail booking dikirim ke WhatsApp dan email kamu." |
| Error umum | "Terjadi kesalahan. Coba lagi sebentar lagi." |
| Slot kosong semua | "Tidak ada jam tersedia di tanggal ini." |

Gaya bahasa: sapaan "kamu", kalimat pendek, tanpa tanda seru berlebihan.

## 9. Aksesibilitas Minimum

- Semua input punya `Label` terkait; error dibacakan lewat `aria-describedby`.
- Fokus terlihat jelas (`ring`); bisa dinavigasi keyboard.
- Tombol ikon-saja wajib punya `aria-label`.
- Gambar QR punya `alt="Kode QRIS untuk pembayaran booking"`.
- Uji di lebar 360px: tidak ada scroll horizontal.
