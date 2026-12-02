import { useEffect, useState } from 'react'
import { Clock, Loader2, QrCode } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { formatCountdown, formatRupiah } from '@/lib/format'
import type { PublicBooking, PublicPayment } from '@/types/api'

const WARNING_THRESHOLD_SECONDS = 120

interface PaymentQrProps {
  booking: PublicBooking
  payment: PublicPayment | null
  isRefreshing: boolean
  onRefresh: () => void
}

export default function PaymentQr({
  booking,
  payment,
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
  const isAlmostExpired = remainingSeconds < WARNING_THRESHOLD_SECONDS

  const qrUrl = payment?.qrUrl ?? null
  const hasImageError = Boolean(qrUrl && failedQrUrl === qrUrl)
  const amount = payment?.grossAmount ?? booking.totalAmount

  return (
    <div className="space-y-4">
      <div className="space-y-1 text-center">
        <p className="text-sm text-muted-foreground">Total pembayaran</p>
        <p className="text-3xl font-semibold text-foreground tabular-nums">
          {formatRupiah(amount)}
        </p>
      </div>

      <div
        className={
          isAlmostExpired
            ? 'mx-auto flex w-fit items-center gap-2 rounded-full bg-warning/10 px-3 py-1.5 text-sm font-medium text-warning tabular-nums'
            : 'mx-auto flex w-fit items-center gap-2 rounded-full bg-secondary px-3 py-1.5 text-sm font-medium text-foreground tabular-nums'
        }
      >
        <Clock className="size-4 shrink-0" aria-hidden="true" />
        <span>
          {remainingSeconds > 0
            ? `Sisa waktu bayar ${formatCountdown(remainingSeconds)}`
            : `Batas waktu habis (${formatCountdown(0)})`}
        </span>
      </div>

      <div className="mx-auto flex aspect-square w-full max-w-70 items-center justify-center rounded-lg border border-border bg-card p-4">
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
          Buka aplikasi bank atau e-wallet, pilih Scan QRIS.
        </p>
        <p className="text-xs text-muted-foreground">
          {remainingSeconds > 0
            ? 'Halaman ini memperbarui status pembayaran secara otomatis.'
            : 'Sedang memeriksa status pembayaran terbaru...'}
        </p>
      </div>

      <Button
        type="button"
        variant="outline"
        disabled={isRefreshing}
        onClick={onRefresh}
        className="h-11 w-full rounded-md"
      >
        {isRefreshing ? (
          <>
            <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            <span>Memeriksa status...</span>
          </>
        ) : (
          <span>Cek status pembayaran</span>
        )}
      </Button>
    </div>
  )
}
