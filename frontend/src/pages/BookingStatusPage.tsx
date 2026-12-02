import { Link, useParams } from 'react-router-dom'
import {
  AlertCircle,
  CheckCircle2,
  Loader2,
  TimerOff,
  XCircle,
} from 'lucide-react'
import PaymentQr from '@/components/PaymentQr'
import StatusBadge from '@/components/StatusBadge'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
} from '@/components/ui/card'
import { Separator } from '@/components/ui/separator'
import { Skeleton } from '@/components/ui/skeleton'
import { isApiError } from '@/api/client'
import { useBooking } from '@/hooks/useBooking'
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
    <Card
      className="rounded-lg shadow-sm"
      aria-busy="true"
      aria-label="Memuat status booking"
    >
      <CardHeader className="space-y-3 p-4 md:p-6">
        <div className="flex items-center justify-between gap-2">
          <Skeleton className="h-6 w-40 rounded-full" />
          <Skeleton className="h-4 w-28" />
        </div>
        <Skeleton className="h-8 w-56" />
      </CardHeader>
      <CardContent className="space-y-6 p-4 pt-0 md:p-6 md:pt-0">
        <div className="space-y-2 text-center">
          <Skeleton className="mx-auto h-4 w-28" />
          <Skeleton className="mx-auto h-9 w-40" />
        </div>
        <Skeleton className="mx-auto aspect-square w-full max-w-70 rounded-lg" />
        <div className="space-y-3">
          <Skeleton className="h-4 w-full" />
          <Skeleton className="h-4 w-4/5" />
          <Skeleton className="h-4 w-3/5" />
        </div>
      </CardContent>
    </Card>
  )
}

interface SummaryRowProps {
  label: string
  value: string
  tabular?: boolean
}

function SummaryRow({ label, value, tabular = false }: SummaryRowProps) {
  return (
    <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-sm">
      <span className="text-muted-foreground">{label}</span>
      <span
        className={
          tabular
            ? 'min-w-0 max-w-full break-words font-medium text-foreground tabular-nums'
            : 'min-w-0 max-w-full break-words font-medium text-foreground'
        }
      >
        {value}
      </span>
    </div>
  )
}

interface BookingSummaryProps {
  booking: PublicBooking
  payment: PublicPayment | null
}

function BookingSummary({ booking, payment }: BookingSummaryProps) {
  return (
    <div className="space-y-3">
      <h2 className="text-lg font-semibold text-foreground">Detail booking</h2>
      <div className="space-y-2.5 rounded-lg bg-secondary p-4">
        <SummaryRow label="Kode booking" value={booking.code} tabular />
        <SummaryRow label="Nama pemesan" value={booking.customerName} />
        <SummaryRow label="Tanggal" value={formatDateWib(booking.startAt)} />
        <SummaryRow
          label="Jam & durasi"
          value={`${formatTimeRangeWib(booking.startAt, booking.endAt)} (${booking.durationHours} jam)`}
          tabular
        />
        <SummaryRow
          label="Total bayar"
          value={formatRupiah(booking.totalAmount)}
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
    </div>
  )
}

export default function BookingStatusPage() {
  const { code } = useParams<{ code: string }>()
  const bookingQuery = useBooking(code)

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
      <Alert variant="destructive">
        <AlertCircle aria-hidden="true" />
        <AlertTitle>Gagal memuat status booking</AlertTitle>
        <AlertDescription className="space-y-3">
          <p>Terjadi kesalahan. Coba lagi sebentar lagi.</p>
          <Button
            type="button"
            variant="outline"
            disabled={bookingQuery.isFetching}
            onClick={() => void bookingQuery.refetch()}
            className="h-11 rounded-md"
          >
            {bookingQuery.isFetching ? (
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            ) : null}
            <span>Coba lagi</span>
          </Button>
        </AlertDescription>
      </Alert>
    )
  }

  const { booking, payment } = bookingQuery.data

  return (
    <Card className="rounded-lg shadow-sm">
      <CardHeader className="space-y-3 p-4 md:p-6">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <StatusBadge status={booking.status} />
          <span className="text-xs font-medium text-muted-foreground tabular-nums">
            Kode: {booking.code}
          </span>
        </div>
        <h1
          data-slot="card-title"
          className="text-2xl font-semibold tracking-tight md:text-3xl"
        >
          {STATUS_HEADING[booking.status]}
        </h1>
        {booking.status === 'pending_payment' ? (
          <CardDescription className="text-sm text-muted-foreground">
            Selesaikan pembayaran sebelum batas waktu berakhir agar jadwalmu
            terkonfirmasi.
          </CardDescription>
        ) : null}
      </CardHeader>

      <CardContent className="space-y-6 p-4 pt-0 md:p-6 md:pt-0">
        {booking.status === 'pending_payment' ? (
          <PaymentQr
            booking={booking}
            payment={payment}
            isRefreshing={bookingQuery.isFetching}
            onRefresh={() => void bookingQuery.refetch()}
          />
        ) : null}

        {booking.status === 'confirmed' ? (
          <div className="flex flex-col items-center gap-3 rounded-lg bg-success/10 p-4 text-center md:p-6">
            <CheckCircle2
              className="size-12 text-success"
              aria-hidden="true"
            />
            <p className="text-sm font-medium text-foreground md:text-base">
              Pembayaran berhasil! Detail booking dikirim ke WhatsApp dan email
              kamu.
            </p>
          </div>
        ) : null}

        {booking.status === 'expired' ? (
          <div className="flex flex-col items-center gap-3 rounded-lg bg-muted p-4 text-center md:p-6">
            <TimerOff
              className="size-10 text-muted-foreground"
              aria-hidden="true"
            />
            <p className="text-sm font-medium text-foreground md:text-base">
              Waktu pembayaran habis. Silakan buat booking baru.
            </p>
          </div>
        ) : null}

        {booking.status === 'cancelled' ? (
          <div className="flex flex-col items-center gap-3 rounded-lg bg-destructive/10 p-4 text-center md:p-6">
            <XCircle
              className="size-10 text-destructive"
              aria-hidden="true"
            />
            <p className="text-sm font-medium text-foreground md:text-base">
              Booking ini telah dibatalkan. Silakan buat booking baru jika masih
              memerlukan jadwal.
            </p>
          </div>
        ) : null}

        <Separator />

        <BookingSummary booking={booking} payment={payment} />

        {booking.status === 'expired' || booking.status === 'cancelled' ? (
          <Button asChild className="h-11 w-full rounded-md">
            <Link to="/">Buat booking baru</Link>
          </Button>
        ) : null}

        {booking.status === 'confirmed' ? (
          <Button asChild variant="outline" className="h-11 w-full rounded-md">
            <Link to="/">Kembali ke Beranda</Link>
          </Button>
        ) : null}
      </CardContent>
    </Card>
  )
}
