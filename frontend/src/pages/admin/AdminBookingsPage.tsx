import { useMemo, useState } from 'react'
import { id as idLocale } from 'react-day-picker/locale/id'
import {
  AlertCircle,
  Calendar as CalendarIcon,
  Loader2,
  RefreshCw,
  XCircle,
} from 'lucide-react'
import skyHeroBackdrop from '@/assets/sky-hero.jpg'
import { isApiError } from '@/api/client'
import AdminBookingDetailDialog from '@/components/AdminBookingDetailDialog'
import CopyButton from '@/components/CopyButton'
import StatusBadge from '@/components/StatusBadge'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import { Label } from '@/components/ui/label'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { Skeleton } from '@/components/ui/skeleton'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { useAdminBookings } from '@/hooks/useAdminBookings'
import {
  calendarDateToDateString,
  dateStringToCalendarDate,
  formatDateSummaryWib,
  formatPhone,
  formatRupiah,
  formatTimeRangeWib,
} from '@/lib/format'
import { cn } from '@/lib/utils'
import type { BookingStatus } from '@/types/api'

const PER_PAGE = 20

const STATUS_FILTER_OPTIONS: Array<{
  value: 'all' | BookingStatus
  label: string
}> = [
  { value: 'all', label: 'Semua' },
  { value: 'pending_payment', label: 'Menunggu' },
  { value: 'confirmed', label: 'Terkonfirmasi' },
  { value: 'expired', label: 'Kedaluwarsa' },
  { value: 'cancelled', label: 'Dibatalkan' },
]

function BookingsSkeleton() {
  return (
    <div
      className="space-y-3"
      aria-busy="true"
      aria-label="Memuat daftar booking"
    >
      {Array.from({ length: 5 }, (_, index) => (
        <Skeleton key={index} className="h-18 w-full rounded-[20px]" />
      ))}
    </div>
  )
}

export default function AdminBookingsPage() {
  const [dateFilter, setDateFilter] = useState<string>('')
  const [statusFilter, setStatusFilter] = useState<'all' | BookingStatus>('all')
  const [page, setPage] = useState(1)
  const [isCalendarOpen, setIsCalendarOpen] = useState(false)
  const [selectedBookingId, setSelectedBookingId] = useState<string | null>(
    null,
  )

  const bookingsQuery = useAdminBookings({
    date: dateFilter || undefined,
    status: statusFilter === 'all' ? undefined : statusFilter,
    page,
    perPage: PER_PAGE,
  })

  const selectedCalendarDate = useMemo(
    () => (dateFilter ? dateStringToCalendarDate(dateFilter) : undefined),
    [dateFilter],
  )

  const hasActiveFilters = Boolean(dateFilter) || statusFilter !== 'all'

  const handleDateSelect = (date: Date | undefined) => {
    if (!date) {
      return
    }
    setDateFilter(calendarDateToDateString(date))
    setPage(1)
    setIsCalendarOpen(false)
  }

  const handleClearDate = () => {
    setDateFilter('')
    setPage(1)
  }

  const handleStatusChange = (value: 'all' | BookingStatus) => {
    setStatusFilter(value)
    setPage(1)
  }

  const handleResetFilters = () => {
    setDateFilter('')
    setStatusFilter('all')
    setPage(1)
  }

  const items = useMemo(
    () => bookingsQuery.data?.items ?? [],
    [bookingsQuery.data?.items],
  )
  const total = bookingsQuery.data?.total ?? 0
  const perPage = bookingsQuery.data?.perPage ?? PER_PAGE
  const currentPage = bookingsQuery.data?.page ?? page
  const totalPages = Math.max(1, Math.ceil(total / perPage))

  const pageMetrics = useMemo(() => {
    let confirmedCount = 0
    let pendingCount = 0
    let confirmedRevenue = 0
    for (const item of items) {
      if (item.status === 'confirmed') {
        confirmedCount += 1
        confirmedRevenue += item.totalAmount
      } else if (item.status === 'pending_payment') {
        pendingCount += 1
      }
    }
    return { confirmedCount, pendingCount, confirmedRevenue }
  }, [items])

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div className="space-y-1.5">
          <div className="inline-flex items-center gap-2 font-mono text-[11px] font-medium uppercase tracking-[0.14em] text-foreground">
            <span className="size-1.5 rounded-full bg-skybrand" />
            <span>Manajemen Pesanan</span>
          </div>
          <h1 className="text-3xl font-medium tracking-[-0.03em] text-foreground">
            Daftar <span className="text-[#8B8F99]">Booking</span>
          </h1>
          <p className="text-sm text-muted-foreground">
            Pantau pesanan masuk, status pembayaran QRIS, pengiriman notifikasi,
            atau batalkan booking.
          </p>
        </div>

        <Button
          type="button"
          variant="outline"
          disabled={bookingsQuery.isFetching}
          onClick={() => void bookingsQuery.refetch()}
          className="h-10 w-full rounded-full bg-white font-mono text-[11px] font-medium uppercase tracking-[0.1em] sm:w-auto"
        >
          <RefreshCw
            className={cn(
              'size-3.5',
              bookingsQuery.isFetching && 'animate-spin',
            )}
            aria-hidden="true"
          />
          <span>Muat Ulang</span>
        </Button>
      </div>

      {/* Bento KPI Row matching Aeline reference colors */}
      {!bookingsQuery.isPending && !bookingsQuery.isError ? (
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <div className="sky-hero-gradient relative flex flex-col justify-end overflow-hidden rounded-[20px] p-3">
            <img
              src={skyHeroBackdrop}
              alt=""
              aria-hidden="true"
              className="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-80"
            />
            <div className="relative z-10 rounded-[14px] bg-white p-3.5 shadow-xs">
              <p className="text-xs text-muted-foreground">Total (Filter)</p>
              <p className="mt-1 font-mono text-2xl font-semibold text-foreground tabular-nums">
                {total}
              </p>
            </div>
          </div>

          <div className="flex flex-col justify-between rounded-[20px] bg-secondary p-4 sm:p-5">
            <p className="text-xs text-muted-foreground">Terkonfirmasi (Hal.)</p>
            <p className="mt-2 font-mono text-3xl font-semibold text-foreground tabular-nums">
              {pageMetrics.confirmedCount}
            </p>
          </div>

          <div className="flex flex-col justify-between rounded-[20px] bg-lime p-4 text-carbon sm:p-5">
            <p className="text-xs font-medium text-carbon/75">
              Menunggu (Hal.)
            </p>
            <p className="mt-2 font-mono text-3xl font-semibold tabular-nums">
              {pageMetrics.pendingCount}
            </p>
          </div>

          <div className="flex flex-col justify-between rounded-[20px] bg-carbon p-4 text-white sm:p-5">
            <p className="text-xs text-white/70">Lunas (Hal. Ini)</p>
            <p className="mt-2 truncate font-mono text-xl font-semibold text-lime tabular-nums sm:text-2xl">
              {formatRupiah(pageMetrics.confirmedRevenue)}
            </p>
          </div>
        </div>
      ) : null}

      <section className="rounded-[24px] border border-border bg-secondary/60 p-4 sm:p-5">
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-[1fr_auto] lg:items-end">
          <div className="space-y-2">
            <Label>Filter status</Label>
            <div
              role="group"
              aria-label="Filter status booking"
              className="flex flex-wrap gap-1.5"
            >
              {STATUS_FILTER_OPTIONS.map((option) => {
                const isSelected = statusFilter === option.value
                return (
                  <Button
                    key={option.value}
                    type="button"
                    variant={isSelected ? 'default' : 'outline'}
                    aria-pressed={isSelected}
                    onClick={() => handleStatusChange(option.value)}
                    className={cn(
                      'h-9 rounded-full px-4 font-mono text-[11px] font-medium uppercase tracking-[0.08em]',
                      isSelected
                        ? 'border-carbon bg-carbon text-lime hover:bg-carbon/90'
                        : 'bg-white text-foreground hover:border-skybrand hover:bg-accent/55',
                    )}
                  >
                    {option.label}
                  </Button>
                )
              })}
            </div>
          </div>

          <div className="flex flex-col gap-2 sm:flex-row sm:items-end">
            <div className="space-y-2 sm:min-w-60">
              <Label htmlFor="admin-filter-date">Filter tanggal</Label>
              <div className="flex items-center gap-2">
                <Popover
                  open={isCalendarOpen}
                  onOpenChange={setIsCalendarOpen}
                >
                  <PopoverTrigger asChild>
                    <Button
                      id="admin-filter-date"
                      type="button"
                      variant="outline"
                      className="h-10 flex-1 justify-start gap-2 rounded-full bg-white px-4 text-left font-normal"
                    >
                      <CalendarIcon
                        className="size-4 shrink-0 text-skybrand"
                        aria-hidden="true"
                      />
                      <span className="truncate">
                        {dateFilter
                          ? formatDateSummaryWib(dateFilter)
                          : 'Semua tanggal'}
                      </span>
                    </Button>
                  </PopoverTrigger>
                  <PopoverContent className="w-auto p-0" align="end">
                    <Calendar
                      mode="single"
                      selected={selectedCalendarDate}
                      onSelect={handleDateSelect}
                      locale={idLocale}
                      autoFocus
                    />
                  </PopoverContent>
                </Popover>

                {dateFilter ? (
                  <Button
                    type="button"
                    variant="outline"
                    size="icon"
                    aria-label="Hapus filter tanggal"
                    onClick={handleClearDate}
                    className="size-10 shrink-0 rounded-full bg-white"
                  >
                    <XCircle className="size-4" aria-hidden="true" />
                  </Button>
                ) : null}
              </div>
            </div>

            {hasActiveFilters ? (
              <Button
                type="button"
                variant="ghost"
                onClick={handleResetFilters}
                className="h-10 rounded-full px-4 font-mono text-[11px] uppercase tracking-[0.1em] text-muted-foreground hover:text-foreground"
              >
                Reset
              </Button>
            ) : null}
          </div>
        </div>
      </section>

      {bookingsQuery.isPending ? (
        <BookingsSkeleton />
      ) : bookingsQuery.isError ? (
        <Alert variant="destructive" className="rounded-2xl">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>Gagal memuat daftar booking</AlertTitle>
          <AlertDescription className="space-y-3">
            <p>
              {isApiError(bookingsQuery.error)
                ? bookingsQuery.error.message
                : 'Terjadi kesalahan. Coba lagi sebentar lagi.'}
            </p>
            <Button
              type="button"
              variant="outline"
              disabled={bookingsQuery.isFetching}
              onClick={() => void bookingsQuery.refetch()}
              className="h-11 rounded-full"
            >
              {bookingsQuery.isFetching ? (
                <Loader2 className="size-4 animate-spin" aria-hidden="true" />
              ) : null}
              <span>Coba lagi</span>
            </Button>
          </AlertDescription>
        </Alert>
      ) : items.length === 0 ? (
        <div className="flex flex-col items-center gap-3 rounded-[24px] bg-secondary/60 p-8 text-center">
          <span className="flex size-12 items-center justify-center rounded-full bg-white text-skybrand shadow-xs">
            <CalendarIcon className="size-6" aria-hidden="true" />
          </span>
          <div className="space-y-1">
            <p className="text-base font-medium text-foreground">
              {hasActiveFilters
                ? 'Tidak ada booking yang sesuai filter'
                : 'Belum ada booking'}
            </p>
            <p className="text-sm text-muted-foreground">
              {hasActiveFilters
                ? 'Coba ubah tanggal atau status untuk melihat booking lain.'
                : 'Booking dari pelanggan akan muncul di sini.'}
            </p>
          </div>
          {hasActiveFilters ? (
            <Button
              type="button"
              variant="outline"
              onClick={handleResetFilters}
              className="h-10 rounded-full bg-white px-5"
            >
              Tampilkan semua booking
            </Button>
          ) : null}
        </div>
      ) : (
        <>
          <div className="hidden md:block">
            <div className="overflow-hidden rounded-[24px] border border-border bg-white shadow-xs">
              <div className="overflow-x-auto">
                <Table>
                  <TableHeader className="bg-secondary/70">
                    <TableRow>
                      <TableHead className="pl-5 font-mono text-[11px] uppercase tracking-wider">
                        Kode
                      </TableHead>
                      <TableHead className="font-mono text-[11px] uppercase tracking-wider">
                        Jadwal (WIB)
                      </TableHead>
                      <TableHead className="font-mono text-[11px] uppercase tracking-wider">
                        Pelanggan
                      </TableHead>
                      <TableHead className="text-right font-mono text-[11px] uppercase tracking-wider">
                        Total
                      </TableHead>
                      <TableHead className="font-mono text-[11px] uppercase tracking-wider">
                        Status
                      </TableHead>
                      <TableHead className="pr-5 text-right font-mono text-[11px] uppercase tracking-wider">
                        Aksi
                      </TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {items.map((item) => (
                      <TableRow
                        key={item.id}
                        onClick={() => setSelectedBookingId(item.id)}
                        className="cursor-pointer transition-colors hover:bg-accent/35"
                      >
                        <TableCell className="pl-5 font-mono text-xs font-semibold tracking-wider text-foreground">
                          {item.code}
                        </TableCell>
                        <TableCell>
                          <div className="space-y-0.5">
                            <div className="font-medium text-foreground">
                              {formatDateSummaryWib(item.startAt)}
                            </div>
                            <div className="font-mono text-xs text-muted-foreground tabular-nums">
                              {formatTimeRangeWib(item.startAt, item.endAt)} (
                              {item.durationHours} jam)
                            </div>
                          </div>
                        </TableCell>
                        <TableCell>
                          <div className="space-y-0.5">
                            <div className="font-medium text-foreground">
                              {item.customerName}
                            </div>
                            <div className="text-xs text-muted-foreground tabular-nums">
                              {formatPhone(item.customerPhone)}
                              <span className="hidden lg:inline">
                                {' '}
                                · {item.customerEmail}
                              </span>
                            </div>
                          </div>
                        </TableCell>
                        <TableCell className="text-right font-mono text-sm font-semibold text-foreground tabular-nums">
                          {formatRupiah(item.totalAmount)}
                        </TableCell>
                        <TableCell>
                          <StatusBadge status={item.status} />
                        </TableCell>
                        <TableCell className="pr-5 text-right">
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={(event) => {
                              event.stopPropagation()
                              setSelectedBookingId(item.id)
                            }}
                            className="h-9 rounded-full px-4 font-mono text-[11px] uppercase tracking-wider"
                          >
                            Detail
                          </Button>
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
            </div>
          </div>

          <div className="space-y-3 md:hidden">
            {items.map((item) => (
              <div
                key={item.id}
                className="space-y-3 rounded-[20px] border border-border bg-secondary/50 p-4"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <StatusBadge status={item.status} />
                  <CopyButton
                    value={item.code}
                    label={item.code}
                    successMessage={`Kode booking ${item.code} disalin.`}
                    ariaLabel={`Salin kode booking ${item.code}`}
                    variant="secondary"
                    size="xs"
                    className="bg-white font-mono tracking-wider text-foreground"
                  />
                </div>

                <div className="space-y-0.5">
                  <p className="text-base font-medium text-foreground">
                    {item.customerName}
                  </p>
                  <p className="text-sm text-muted-foreground tabular-nums">
                    {formatPhone(item.customerPhone)}
                  </p>
                </div>

                <div className="flex flex-wrap items-baseline justify-between gap-2 rounded-2xl bg-white p-3.5 text-sm">
                  <div className="space-y-0.5">
                    <p className="font-medium text-foreground">
                      {formatDateSummaryWib(item.startAt)}
                    </p>
                    <p className="font-mono text-xs text-muted-foreground tabular-nums">
                      {formatTimeRangeWib(item.startAt, item.endAt)} (
                      {item.durationHours} jam)
                    </p>
                  </div>
                  <span className="rounded-full bg-lime px-3 py-1 font-mono text-xs font-semibold text-carbon tabular-nums">
                    {formatRupiah(item.totalAmount)}
                  </span>
                </div>

                <Button
                  type="button"
                  variant="outline"
                  onClick={() => setSelectedBookingId(item.id)}
                  className="h-11 w-full rounded-full bg-white font-mono text-xs font-medium uppercase tracking-[0.1em]"
                >
                  Lihat Detail
                </Button>
              </div>
            ))}
          </div>

          <div className="flex flex-col gap-3 rounded-full border border-border bg-secondary/50 px-5 py-3 sm:flex-row sm:items-center sm:justify-between">
            <p className="text-sm text-muted-foreground tabular-nums">
              Halaman{' '}
              <span className="font-mono font-semibold text-foreground">
                {currentPage}
              </span>{' '}
              dari{' '}
              <span className="font-mono font-semibold text-foreground">
                {totalPages}
              </span>{' '}
              · {total} booking
            </p>
            <div className="flex items-center gap-2">
              <Button
                type="button"
                variant="outline"
                disabled={currentPage <= 1 || bookingsQuery.isFetching}
                onClick={() => setPage((prev) => Math.max(1, prev - 1))}
                className="h-10 flex-1 rounded-full bg-white px-4 font-mono text-[11px] uppercase tracking-wider sm:flex-none"
              >
                Sebelumnya
              </Button>
              <Button
                type="button"
                variant="outline"
                disabled={currentPage >= totalPages || bookingsQuery.isFetching}
                onClick={() => setPage((prev) => prev + 1)}
                className="h-10 flex-1 rounded-full bg-white px-4 font-mono text-[11px] uppercase tracking-wider sm:flex-none"
              >
                Berikutnya
              </Button>
            </div>
          </div>
        </>
      )}

      <AdminBookingDetailDialog
        bookingId={selectedBookingId}
        onOpenChange={(open) => {
          if (!open) {
            setSelectedBookingId(null)
          }
        }}
      />
    </div>
  )
}
