import { useEffect, useState } from 'react'
import { Clock, Loader2, QrCode, RefreshCw } from 'lucide-react'
import CopyButton from '@/components/CopyButton'
import { Button } from '@/components/ui/button'
import { formatCountdown, formatRupiah } from '@/lib/format'
import { cn } from '@/lib/utils'
import type { PublicBooking, PublicPayment } from '@/types/api'

const WARNING_THRESHOLD_SECONDS = 120
const DEFAULT_EXPIRY_MINUTES = 15

interface PaymentQrProps {
  booking: PublicBooking
  payment: PublicPayment | null
  expiryMinutes?: number
  isRefreshing: boolean
  onRefresh: () => void
}

export default function PaymentQr({
  booking,
  payment,
  expiryMinutes = DEFAULT_EXPIRY_MINUTES,
  isRefreshing,
  onRefresh,
}: PaymentQrProps) {
  const [nowMs, setNowMs] = useState<number>(() => Date.now())
  const [failedQrUrl, setFailedQrUrl] = useState<string | null>(null)

  useEffect(() => {
    const timer = window.setInterval(() => {
      setNowMs(Date.now())
    }, 1000)

    return () => {
      window.clearInterval(timer)
    }
  }, [])

  const expiresAtIso = payment?.expiresAt ?? booking.expiresAt
  const expiresAtMs = Date.parse(expiresAtIso)
  const remainingSeconds = Number.isNaN(expiresAtMs)
    ? 0
    : Math.max(0, Math.floor((expiresAtMs - nowMs) / 1000))
  const totalWindowSeconds = Math.max(60, expiryMinutes * 60)
  const progressPercent = Math.min(
    100,
    Math.max(0, (remainingSeconds / totalWindowSeconds) * 100),
  )
  const isAlmostExpired = remainingSeconds < WARNING_THRESHOLD_SECONDS

  const qrUrl = payment?.qrUrl ?? null
  const qrString = payment?.qrString ?? null
  const hasImageError = Boolean(qrUrl && failedQrUrl === qrUrl)
  const amount = payment?.grossAmount ?? booking.totalAmount

  return (
    <div className="space-y-5">
      <div className="space-y-3 rounded-[20px] bg-white p-5 text-center shadow-xs">
        <div className="space-y-1">
          <p className="font-mono text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
            Total Pembayaran QRIS
          </p>
          <p className="font-mono text-3xl font-semibold text-foreground tabular-nums">
            {formatRupiah(amount)}
          </p>
        </div>

        <div
          className={cn(
            'mx-auto inline-flex items-center gap-2 rounded-full px-3.5 py-1.5 font-mono text-xs font-medium tabular-nums',
            isAlmostExpired
              ? 'bg-amber-100 text-amber-800'
              : 'bg-carbon text-lime',
          )}
        >
          <Clock className="size-3.5 shrink-0" aria-hidden="true" />
          <span>
            {remainingSeconds > 0
              ? `Sisa waktu ${formatCountdown(remainingSeconds)}`
              : `Waktu habis (${formatCountdown(0)})`}
          </span>
        </div>

        <div
          className="mx-auto h-1.5 w-full max-w-xs overflow-hidden rounded-full bg-secondary"
          aria-hidden="true"
        >
          <div
            className={cn(
              'h-full rounded-full transition-all duration-700',
              isAlmostExpired ? 'bg-warning' : 'bg-skybrand',
            )}
            style={{ width: `${progressPercent}%` }}
          />
        </div>
      </div>

      <div className="mx-auto flex aspect-square w-full max-w-72 items-center justify-center rounded-[24px] border border-border bg-white p-5 shadow-sm">
        {qrUrl && !hasImageError ? (
          <img
            src={qrUrl}
            alt="Kode QRIS untuk pembayaran booking"
            onError={() => setFailedQrUrl(qrUrl)}
            className="h-full w-full object-contain"
          />
        ) : (
          <div className="flex flex-col items-center gap-2 text-center text-muted-foreground">
            <QrCode className="size-10" aria-hidden="true" />
            <p className="text-sm">
              Kode QRIS belum dapat dimuat. Silakan cek ulang status.
            </p>
          </div>
        )}
      </div>

      <div className="space-y-1 text-center">
        <p className="text-sm font-medium text-foreground">
          Buka aplikasi bank atau e-wallet, lalu pilih Scan QRIS.
        </p>
        <p className="text-xs text-muted-foreground">
          {remainingSeconds > 0
            ? 'Halaman ini memeriksa status pembayaran secara otomatis setiap ±3 detik.'
            : 'Sedang memeriksa status pembayaran terbaru...'}
        </p>
      </div>

      {qrString ? (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-full border border-border bg-white px-4 py-2 text-xs">
          <span className="text-muted-foreground">Salin payload QRIS</span>
          <CopyButton
            value={qrString}
            label="Salin QRIS"
            successMessage="String QRIS berhasil disalin."
            ariaLabel="Salin kode string QRIS"
            size="xs"
          />
        </div>
      ) : null}

      <Button
        type="button"
        variant="outline"
        disabled={isRefreshing}
        onClick={onRefresh}
        className="h-11 w-full rounded-full bg-white font-mono text-xs font-medium uppercase tracking-[0.1em]"
      >
        {isRefreshing ? (
          <>
            <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            <span>Memeriksa status...</span>
          </>
        ) : (
          <>
            <RefreshCw className="size-4" aria-hidden="true" />
            <span>Cek status pembayaran</span>
          </>
        )}
      </Button>
    </div>
  )
}
