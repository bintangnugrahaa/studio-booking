import { useState } from 'react'
import {
  AlertCircle,
  CheckCircle2,
  Clock,
  Loader2,
  Mail,
  Phone,
  XCircle,
} from 'lucide-react'
import { toast } from 'sonner'
import { isApiError } from '@/api/client'
import StatusBadge from '@/components/StatusBadge'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import { Separator } from '@/components/ui/separator'
import { Skeleton } from '@/components/ui/skeleton'
import { Textarea } from '@/components/ui/textarea'
import {
  useAdminBookingDetail,
  useCancelAdminBooking,
} from '@/hooks/useAdminBookings'
import {
  formatDateSummaryWib,
  formatDateTimeWib,
  formatPhone,
  formatRupiah,
  formatTimeRangeWib,
} from '@/lib/format'
import type {
  NotificationChannel,
  NotificationStatus,
  NotificationType,
  PaymentStatus,
} from '@/types/api'

const MAX_CANCEL_REASON_LEN = 200

const PAYMENT_STATUS_LABEL: Record<PaymentStatus, string> = {
  pending: 'Menunggu pembayaran',
  settlement: 'Lunas (Settlement)',
  expire: 'Kedaluwarsa',
  cancel: 'Dibatalkan',
  deny: 'Ditolak',
}

const NOTIFICATION_CHANNEL_LABEL: Record<NotificationChannel, string> = {
  whatsapp: 'WhatsApp',
  email: 'Email',
}

const NOTIFICATION_TYPE_LABEL: Record<NotificationType, string> = {
  booking_confirmed: 'Konfirmasi booking',
  reminder_h1: 'Pengingat H-1',
  reminder_2h: 'Pengingat 2 jam',
}

const NOTIFICATION_STATUS_CONFIG: Record<
  NotificationStatus,
  { label: string; className: string }
> = {
  pending: {
    label: 'Terjadwal',
    className: 'bg-warning/10 text-warning',
  },
  sent: {
    label: 'Terkirim',
    className: 'bg-success/10 text-success',
  },
  failed: {
    label: 'Gagal',
    className: 'bg-destructive/10 text-destructive',
  },
}

interface AdminBookingDetailDialogProps {
  bookingId: string | null
  onOpenChange: (open: boolean) => void
}

function DetailSkeleton() {
  return (
    <div className="space-y-4" aria-busy="true" aria-label="Memuat detail booking">
      <div className="flex items-center justify-between gap-2">
        <Skeleton className="h-6 w-36 rounded-full" />
        <Skeleton className="h-4 w-24" />
      </div>
      <Skeleton className="h-24 w-full rounded-lg" />
      <Skeleton className="h-24 w-full rounded-lg" />
      <Skeleton className="h-28 w-full rounded-lg" />
    </div>
  )
}

interface DetailRowProps {
  label: string
  value: string
  tabular?: boolean
}

function DetailRow({ label, value, tabular = false }: DetailRowProps) {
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

export default function AdminBookingDetailDialog({
  bookingId,
  onOpenChange,
}: AdminBookingDetailDialogProps) {
  const detailQuery = useAdminBookingDetail(bookingId)
  const cancelMutation = useCancelAdminBooking()

  const [isCancelOpen, setIsCancelOpen] = useState(false)
  const [cancelReason, setCancelReason] = useState('')
  const [cancelError, setCancelError] = useState<string | null>(null)

  const handleDialogOpenChange = (open: boolean) => {
    if (!open) {
      setIsCancelOpen(false)
      setCancelReason('')
      setCancelError(null)
    }
    onOpenChange(open)
  }

  const handleOpenCancel = () => {
    setCancelReason('')
    setCancelError(null)
    setIsCancelOpen(true)
  }

  const handleConfirmCancel = async () => {
    if (!bookingId) {
      return
    }
    const trimmed = cancelReason.trim()
    if (trimmed.length > MAX_CANCEL_REASON_LEN) {
      setCancelError(
        `Alasan pembatalan maksimal ${MAX_CANCEL_REASON_LEN} karakter.`,
      )
      return
    }

    setCancelError(null)
    try {
      await cancelMutation.mutateAsync({
        id: bookingId,
        input: trimmed ? { reason: trimmed } : {},
      })
      await detailQuery.refetch()
      setIsCancelOpen(false)
      setCancelReason('')
      toast.success('Booking berhasil dibatalkan.')
    } catch (error) {
      if (isApiError(error)) {
        if (error.status === 401 || error.code === 'UNAUTHORIZED') {
          setIsCancelOpen(false)
          onOpenChange(false)
          return
        }
        setCancelError(error.message)
        return
      }
      setCancelError('Terjadi kesalahan. Coba lagi sebentar lagi.')
    }
  }

  const booking = detailQuery.data?.booking
  const payment = detailQuery.data?.payment ?? null
  const notifications = detailQuery.data?.notifications ?? []
  const canCancel =
    booking?.status === 'pending_payment' || booking?.status === 'confirmed'

  return (
    <>
      <Dialog open={Boolean(bookingId)} onOpenChange={handleDialogOpenChange}>
        <DialogContent className="max-h-[90vh] overflow-y-auto p-4 sm:max-w-xl md:p-6">
          <DialogHeader className="space-y-1 pr-6">
            <DialogTitle className="text-lg font-semibold">
              Detail Booking
            </DialogTitle>
            <DialogDescription>
              {booking
                ? `Kode ${booking.code} · Dibuat ${formatDateTimeWib(booking.createdAt)}`
                : 'Informasi lengkap pesanan, pembayaran, dan notifikasi.'}
            </DialogDescription>
          </DialogHeader>

          {detailQuery.isPending ? (
            <DetailSkeleton />
          ) : detailQuery.isError ? (
            <Alert variant="destructive">
              <AlertCircle aria-hidden="true" />
              <AlertTitle>Gagal memuat detail booking</AlertTitle>
              <AlertDescription className="space-y-3">
                <p>
                  {isApiError(detailQuery.error)
                    ? detailQuery.error.message
                    : 'Terjadi kesalahan. Coba lagi sebentar lagi.'}
                </p>
                <Button
                  type="button"
                  variant="outline"
                  disabled={detailQuery.isFetching}
                  onClick={() => void detailQuery.refetch()}
                  className="h-11 rounded-md"
                >
                  {detailQuery.isFetching ? (
                    <Loader2
                      className="size-4 animate-spin"
                      aria-hidden="true"
                    />
                  ) : null}
                  <span>Coba lagi</span>
                </Button>
              </AlertDescription>
            </Alert>
          ) : booking ? (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <StatusBadge status={booking.status} />
                <span className="text-xs font-medium text-muted-foreground tabular-nums">
                  Kode: {booking.code}
                </span>
              </div>

              <div className="space-y-2 rounded-lg bg-secondary p-4">
                <h2 className="text-sm font-semibold text-foreground">
                  Jadwal &amp; Biaya
                </h2>
                <DetailRow
                  label="Tanggal"
                  value={formatDateSummaryWib(booking.startAt)}
                />
                <DetailRow
                  label="Jam & durasi"
                  value={`${formatTimeRangeWib(booking.startAt, booking.endAt)} (${booking.durationHours} jam)`}
                  tabular
                />
                <DetailRow
                  label="Total bayar"
                  value={formatRupiah(booking.totalAmount)}
                  tabular
                />
                {booking.status === 'cancelled' && booking.cancelledAt ? (
                  <>
                    <DetailRow
                      label="Dibatalkan pada"
                      value={formatDateTimeWib(booking.cancelledAt)}
                      tabular
                    />
                    <DetailRow
                      label="Alasan batal"
                      value={booking.cancelReason ?? '-'}
                    />
                  </>
                ) : null}
              </div>

              <div className="space-y-2 rounded-lg border border-border p-4">
                <h2 className="text-sm font-semibold text-foreground">
                  Data Pelanggan
                </h2>
                <DetailRow label="Nama" value={booking.customerName} />
                <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-sm">
                  <span className="inline-flex items-center gap-1.5 text-muted-foreground">
                    <Phone className="size-3.5" aria-hidden="true" />
                    <span>WhatsApp</span>
                  </span>
                  <span className="font-medium text-foreground tabular-nums">
                    {formatPhone(booking.customerPhone)}
                  </span>
                </div>
                <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-sm">
                  <span className="inline-flex items-center gap-1.5 text-muted-foreground">
                    <Mail className="size-3.5" aria-hidden="true" />
                    <span>Email</span>
                  </span>
                  <span className="min-w-0 max-w-full break-all font-medium text-foreground">
                    {booking.customerEmail}
                  </span>
                </div>
                <DetailRow
                  label="Catatan"
                  value={booking.notes?.trim() ? booking.notes : '-'}
                />
              </div>

              <div className="space-y-2 rounded-lg border border-border p-4">
                <h2 className="text-sm font-semibold text-foreground">
                  Pembayaran
                </h2>
                {payment ? (
                  <>
                    <DetailRow
                      label="Status"
                      value={PAYMENT_STATUS_LABEL[payment.status]}
                    />
                    <DetailRow
                      label="Order ID Midtrans"
                      value={payment.midtransOrderId}
                      tabular
                    />
                    <DetailRow
                      label="Nominal"
                      value={formatRupiah(payment.grossAmount)}
                      tabular
                    />
                    <DetailRow
                      label="Waktu bayar"
                      value={
                        payment.paidAt
                          ? formatDateTimeWib(payment.paidAt)
                          : '-'
                      }
                      tabular
                    />
                  </>
                ) : (
                  <p className="text-sm text-muted-foreground">
                    Belum ada data pembayaran.
                  </p>
                )}
              </div>

              <div className="space-y-3 rounded-lg border border-border p-4">
                <h2 className="text-sm font-semibold text-foreground">
                  Status Notifikasi
                </h2>
                {notifications.length === 0 ? (
                  <p className="text-sm text-muted-foreground">
                    Belum ada notifikasi yang dijadwalkan.
                  </p>
                ) : (
                  <div className="space-y-2">
                    {notifications.map((item, index) => {
                      const statusCfg = NOTIFICATION_STATUS_CONFIG[item.status]
                      const StatusIcon =
                        item.status === 'sent'
                          ? CheckCircle2
                          : item.status === 'failed'
                            ? XCircle
                            : Clock

                      return (
                        <div
                          key={`${item.channel}-${item.type}-${index}`}
                          className="space-y-1.5 rounded-md bg-secondary p-3 text-sm"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="font-medium text-foreground">
                              {NOTIFICATION_CHANNEL_LABEL[item.channel]} ·{' '}
                              {NOTIFICATION_TYPE_LABEL[item.type]}
                            </span>
                            <Badge
                              variant="outline"
                              className={`h-auto gap-1 rounded-full border-transparent px-2 py-0.5 text-xs font-medium ${statusCfg.className}`}
                            >
                              <StatusIcon
                                className="size-3"
                                aria-hidden="true"
                              />
                              <span>{statusCfg.label}</span>
                            </Badge>
                          </div>
                          <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground tabular-nums">
                            <span>
                              Jadwal: {formatDateTimeWib(item.scheduledAt)}
                            </span>
                            {item.sentAt ? (
                              <span>
                                Terkirim: {formatDateTimeWib(item.sentAt)}
                              </span>
                            ) : null}
                            <span>Percobaan: {item.attempts}×</span>
                          </div>
                        </div>
                      )
                    })}
                  </div>
                )}
              </div>

              {canCancel ? (
                <>
                  <Separator />
                  <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                    <Button
                      type="button"
                      variant="outline"
                      onClick={() => handleDialogOpenChange(false)}
                      className="h-11 rounded-md"
                    >
                      Tutup
                    </Button>
                    <Button
                      type="button"
                      variant="destructive"
                      onClick={handleOpenCancel}
                      className="h-11 rounded-md"
                    >
                      <XCircle className="size-4" aria-hidden="true" />
                      <span>Batalkan</span>
                    </Button>
                  </div>
                </>
              ) : null}
            </div>
          ) : null}
        </DialogContent>
      </Dialog>

      <AlertDialog
        open={isCancelOpen}
        onOpenChange={(open) => {
          if (!cancelMutation.isPending) {
            setIsCancelOpen(open)
          }
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Batalkan booking ini?</AlertDialogTitle>
            <AlertDialogDescription>
              Slot jadwal akan dibuka kembali dan notifikasi yang masih menunggu
              tidak akan dikirim. Pembatalan tidak memproses refund otomatis —
              jika sudah dibayar, lakukan refund manual melalui dashboard
              Midtrans.
            </AlertDialogDescription>
          </AlertDialogHeader>

          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <Label htmlFor="cancel-reason">Alasan pembatalan (opsional)</Label>
              <span className="text-xs text-muted-foreground tabular-nums">
                {cancelReason.length}/{MAX_CANCEL_REASON_LEN}
              </span>
            </div>
            <Textarea
              id="cancel-reason"
              rows={3}
              placeholder="Contoh: Studio dipakai acara internal"
              value={cancelReason}
              disabled={cancelMutation.isPending}
              onChange={(event) => {
                setCancelReason(event.target.value)
                if (cancelError) {
                  setCancelError(null)
                }
              }}
              aria-invalid={Boolean(cancelError)}
              aria-describedby={cancelError ? 'cancel-reason-error' : undefined}
            />
            {cancelError ? (
              <p
                id="cancel-reason-error"
                role="alert"
                className="text-sm text-destructive"
              >
                {cancelError}
              </p>
            ) : null}
          </div>

          <AlertDialogFooter>
            <AlertDialogCancel
              disabled={cancelMutation.isPending}
              className="h-11 rounded-md"
            >
              Kembali
            </AlertDialogCancel>
            <Button
              type="button"
              variant="destructive"
              disabled={cancelMutation.isPending}
              onClick={() => void handleConfirmCancel()}
              className="h-11 rounded-md"
            >
              {cancelMutation.isPending ? (
                <>
                  <Loader2
                    className="size-4 animate-spin"
                    aria-hidden="true"
                  />
                  <span>Membatalkan...</span>
                </>
              ) : (
                <span>Ya, Batalkan</span>
              )}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
