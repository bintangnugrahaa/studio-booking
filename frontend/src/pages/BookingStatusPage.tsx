import { useParams } from 'react-router-dom'
import {
  AlertCircle,
  CheckCircle2,
  Loader2,
  TimerOff,
  XCircle,
} from 'lucide-react'
import CopyButton from '@/components/CopyButton'
import LimePillButton from '@/components/LimePillButton'
import PaymentQr from '@/components/PaymentQr'
import StatusBadge from '@/components/StatusBadge'
import StepProgress from '@/components/StepProgress'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { isApiError } from '@/api/client'
import { useBooking } from '@/hooks/useBooking'
import { useStudio } from '@/hooks/useStudio'
import {
  formatDateTimeWib,
  formatDateWib,
  formatRupiah,
  formatTimeRangeWib,
} from '@/lib/format'
import NotFoundPage from '@/pages/NotFoundPage'
import type { BookingStatus, PublicBooking, PublicPayment } from '@/types/api'

const STATUS_HEADING: Record<BookingStatus, string> = {
  pending_payment: 'Pembayaran QRIS',
  confirmed: 'Booking Terkonfirmasi',
  expired: 'Booking Kedaluwarsa',
  cancelled: 'Booking Dibatalkan',
}

function BookingStatusSkeleton() {
  return (
    <div
      className="mx-auto max-w-5xl space-y-6 px-2 py-4 sm:px-4"
      aria-busy="true"
      aria-label="Memuat status booking"
    >
      <Skeleton className="h-10 w-80 max-w-full rounded-full" />
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[1.15fr_0.85fr]">
        <Skeleton className="h-[460px] w-full rounded-[24px]" />
        <Skeleton className="h-80 w-full rounded-[24px]" />
      </div>
    </div>
  )
}

interface SummaryRowProps {
  label: string
  value: string
  tabular?: boolean
  mono?: boolean
}

function SummaryRow({
  label,
  value,
  tabular = false,
  mono = false,
}: SummaryRowProps) {
  return (
    <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-sm">
      <span className="text-white/65">{label}</span>
      <span
        className={[
          'min-w-0 max-w-full break-words text-right font-medium text-white',
          tabular ? 'tabular-nums' : '',
          mono ? 'font-mono text-lime tracking-wider' : '',
        ]
          .filter(Boolean)
          .join(' ')}
      >
        {value}
      </span>
    </div>
  )
}

interface BookingSummaryCardProps {
  booking: PublicBooking
  payment: PublicPayment | null
  studioName?: string
}

function BookingSummaryCard({
  booking,
  payment,
  studioName,
}: BookingSummaryCardProps) {
  return (
    <aside className="rounded-[24px] bg-carbon p-6 text-white shadow-lg lg:sticky lg:top-6">
      <div className="flex items-start justify-between gap-2">
        <div className="space-y-1">
          <p className="font-mono text-[10px] uppercase tracking-[0.14em] text-lime">
            Detail Booking
          </p>
          {studioName ? (
            <h2 className="text-xl font-medium tracking-[-0.02em]">
              {studioName}
            </h2>
          ) : null}
        </div>
        <CopyButton
          value={booking.code}
          label={booking.code}
          successMessage={`Kode booking ${booking.code} disalin.`}
          ariaLabel={`Salin kode booking ${booking.code}`}
          variant="ghost"
          size="xs"
          className="border border-white/20 bg-white/10 font-mono tracking-wider text-white hover:bg-white/20 hover:text-white"
        />
      </div>

      <div className="my-5 space-y-3 border-y border-white/15 py-4">
        <SummaryRow label="Kode booking" value={booking.code} mono />
        <SummaryRow label="Nama pemesan" value={booking.customerName} />
        <SummaryRow label="Tanggal" value={formatDateWib(booking.startAt)} />
        <SummaryRow
          label="Jam & durasi"
          value={`${formatTimeRangeWib(booking.startAt, booking.endAt)} (${booking.durationHours} jam)`}
          tabular
        />
        {booking.status === 'confirmed' && payment?.paidAt ? (
          <SummaryRow
            label="Waktu bayar"
            value={formatDateTimeWib(payment.paidAt)}
            tabular
          />
        ) : null}
      </div>

      <div className="flex items-baseline justify-between gap-3">
        <span className="text-sm text-white/75">Total bayar</span>
        <span className="font-mono text-2xl font-semibold text-lime tabular-nums">
          {formatRupiah(booking.totalAmount)}
        </span>
      </div>

      {booking.status === 'expired' || booking.status === 'cancelled' ? (
        <LimePillButton to="/" size="md" className="mt-6 w-full justify-between">
          Buat Booking Baru
        </LimePillButton>
      ) : null}

      {booking.status === 'confirmed' ? (
        <LimePillButton to="/" size="md" className="mt-6 w-full justify-between">
          Pesan Jadwal Lain
        </LimePillButton>
      ) : null}
    </aside>
  )
}

export default function BookingStatusPage() {
  const { code } = useParams<{ code: string }>()
  const bookingQuery = useBooking(code)
  const studioQuery = useStudio()

  if (!code?.trim()) {
    return <NotFoundPage />
  }

  if (bookingQuery.isPending) {
    return <BookingStatusSkeleton />
  }

  if (bookingQuery.isError) {
    if (isApiError(bookingQuery.error) && bookingQuery.error.status === 404) {
      return <NotFoundPage />
    }

    return (
      <div className="mx-auto max-w-xl px-2 py-6">
        <Alert variant="destructive" className="rounded-2xl">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>Gagal memuat status booking</AlertTitle>
          <AlertDescription className="space-y-3">
            <p>Terjadi kesalahan. Coba lagi sebentar lagi.</p>
            <Button
              type="button"
              variant="outline"
              disabled={bookingQuery.isFetching}
              onClick={() => void bookingQuery.refetch()}
              className="h-11 rounded-full"
            >
              {bookingQuery.isFetching ? (
                <Loader2 className="size-4 animate-spin" aria-hidden="true" />
              ) : null}
              <span>Coba lagi</span>
            </Button>
          </AlertDescription>
        </Alert>
      </div>
    )
  }

  const { booking, payment } = bookingQuery.data

  return (
    <div className="mx-auto max-w-5xl space-y-6 px-2 py-4 sm:px-4">
      <StepProgress
        activeStep={3}
        isStepThreeComplete={booking.status === 'confirmed'}
      />

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[1.15fr_0.85fr] lg:items-start">
        <section className="rounded-[24px] border border-border bg-secondary/55 p-5 sm:p-7">
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <StatusBadge status={booking.status} />
              <span className="rounded-full bg-white px-3 py-1 font-mono text-xs font-medium tracking-wider text-muted-foreground">
                #{booking.code}
              </span>
            </div>

            <h1 className="text-2xl font-medium tracking-[-0.03em] text-foreground sm:text-3xl">
              {STATUS_HEADING[booking.status]}
            </h1>

            {booking.status === 'pending_payment' ? (
              <p className="text-sm text-muted-foreground">
                Selesaikan pembayaran sebelum batas waktu berakhir agar jadwalmu
                langsung terkonfirmasi.
              </p>
            ) : null}
          </div>

          <div className="mt-6">
            {booking.status === 'pending_payment' ? (
              <PaymentQr
                booking={booking}
                payment={payment}
                expiryMinutes={studioQuery.data?.paymentExpiryMinutes}
                isRefreshing={bookingQuery.isFetching}
                onRefresh={() => void bookingQuery.refetch()}
              />
            ) : null}

            {booking.status === 'confirmed' ? (
              <div className="space-y-4">
                <div className="rounded-[20px] bg-lime p-5 text-carbon sm:p-6">
                  <div className="flex items-start gap-3">
                    <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-carbon text-lime">
                      <CheckCircle2 className="size-5" aria-hidden="true" />
                    </span>
                    <div className="space-y-1">
                      <p className="text-base font-semibold">
                        Pembayaran berhasil! Detail booking dikirim ke WhatsApp
                        dan email kamu.
                      </p>
                      <p className="text-sm text-carbon/80">
                        Pengingat otomatis akan dikirim H-1 (24 jam) dan 2 jam
                        sebelum jadwal sesi dimulai.
                      </p>
                    </div>
                  </div>
                </div>
              </div>
            ) : null}

            {booking.status === 'expired' ? (
              <div className="flex flex-col items-start gap-3 rounded-[20px] bg-white p-5 sm:p-6">
                <span className="flex size-10 items-center justify-center rounded-full bg-secondary text-muted-foreground">
                  <TimerOff className="size-5" aria-hidden="true" />
                </span>
                <div className="space-y-1">
                  <p className="text-base font-medium text-foreground">
                    Waktu pembayaran habis. Silakan buat booking baru.
                  </p>
                  <p className="text-sm text-muted-foreground">
                    Slot yang tidak dibayar dalam batas waktu otomatis terbuka
                    kembali.
                  </p>
                </div>
              </div>
            ) : null}

            {booking.status === 'cancelled' ? (
              <div className="flex flex-col items-start gap-3 rounded-[20px] border border-destructive/20 bg-destructive/8 p-5 sm:p-6">
                <span className="flex size-10 items-center justify-center rounded-full bg-destructive text-white">
                  <XCircle className="size-5" aria-hidden="true" />
                </span>
                <p className="text-base font-medium text-foreground">
                  Booking ini telah dibatalkan. Silakan buat booking baru jika
                  masih memerlukan jadwal.
                </p>
              </div>
            ) : null}
          </div>
        </section>

        <BookingSummaryCard
          booking={booking}
          payment={payment}
          studioName={studioQuery.data?.name}
        />
      </div>
    </div>
  )
}
