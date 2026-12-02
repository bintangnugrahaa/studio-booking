import { useMemo, useState } from 'react'
import { id as idLocale } from 'react-day-picker/locale/id'
import {
  AlertCircle,
  Calendar as CalendarIcon,
  Loader2,
  XCircle,
} from 'lucide-react'
import { isApiError } from '@/api/client'
import AdminBookingDetailDialog from '@/components/AdminBookingDetailDialog'
import StatusBadge from '@/components/StatusBadge'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import { Card, CardContent } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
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
import type { BookingStatus } from '@/types/api'

const PER_PAGE = 20

const STATUS_FILTER_OPTIONS: Array<{
  value: 'all' | BookingStatus
  label: string
}> = [
  { value: 'all', label: 'Semua status' },
  { value: 'pending_payment', label: 'Menunggu pembayaran' },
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
        <Skeleton key={index} className="h-20 w-full rounded-lg" />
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

  const handleStatusChange = (value: string) => {
    setStatusFilter(value as 'all' | BookingStatus)
    setPage(1)
  }

  const handleResetFilters = () => {
    setDateFilter('')
    setStatusFilter('all')
    setPage(1)
  }

  const items = bookingsQuery.data?.items ?? []
  const total = bookingsQuery.data?.total ?? 0
  const perPage = bookingsQuery.data?.perPage ?? PER_PAGE
  const currentPage = bookingsQuery.data?.page ?? page
  const totalPages = Math.max(1, Math.ceil(total / perPage))

  return (
    <div className="space-y-6">
      <div className="space-y-1">
        <h1 className="text-2xl font-semibold tracking-tight md:text-3xl">
          Daftar Booking
        </h1>
        <p className="text-sm text-muted-foreground">
          Lihat pesanan masuk, cek status pembayaran dan notifikasi, atau
          batalkan booking.
        </p>
      </div>

      <Card className="rounded-lg shadow-sm">
        <CardContent className="p-4 md:p-6">
          <div className="grid grid-cols-1 gap-4 md:grid-cols-[1fr_1fr_auto] md:items-end">
            <div className="space-y-2">
              <Label htmlFor="admin-filter-date">Filter tanggal</Label>
              <div className="flex items-center gap-2">
                <Popover open={isCalendarOpen} onOpenChange={setIsCalendarOpen}>
                  <PopoverTrigger asChild>
                    <Button
                      id="admin-filter-date"
                      type="button"
                      variant="outline"
                      className="h-11 flex-1 justify-start gap-2 rounded-md text-left font-normal"
                    >
                      <CalendarIcon
                        className="size-4 text-muted-foreground"
                        aria-hidden="true"
                      />
                      <span className="truncate">
                        {dateFilter
                          ? formatDateSummaryWib(dateFilter)
                          : 'Semua tanggal'}
                      </span>
                    </Button>
                  </PopoverTrigger>
                  <PopoverContent className="w-auto p-0" align="start">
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
                    className="h-11 w-11 shrink-0 rounded-md"
                  >
                    <XCircle className="size-4" aria-hidden="true" />
                  </Button>
                ) : null}
              </div>
            </div>

            <div className="space-y-2">
              <Label htmlFor="admin-filter-status">Filter status</Label>
              <Select value={statusFilter} onValueChange={handleStatusChange}>
                <SelectTrigger
                  id="admin-filter-status"
                  className="h-11 w-full rounded-lg data-[size=default]:h-11"
                >
                  <SelectValue placeholder="Semua status" />
                </SelectTrigger>
                <SelectContent>
                  {STATUS_FILTER_OPTIONS.map((option) => (
                    <SelectItem key={option.value} value={option.value}>
                      {option.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            {hasActiveFilters ? (
              <Button
                type="button"
                variant="outline"
                onClick={handleResetFilters}
                className="h-11 rounded-md"
              >
                Reset filter
              </Button>
            ) : null}
          </div>
        </CardContent>
      </Card>

      {bookingsQuery.isPending ? (
        <BookingsSkeleton />
      ) : bookingsQuery.isError ? (
        <Alert variant="destructive">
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
              className="h-11 rounded-md"
            >
              {bookingsQuery.isFetching ? (
                <Loader2 className="size-4 animate-spin" aria-hidden="true" />
              ) : null}
              <span>Coba lagi</span>
            </Button>
          </AlertDescription>
        </Alert>
      ) : items.length === 0 ? (
        <Card className="rounded-lg shadow-sm">
          <CardContent className="flex flex-col items-center gap-3 p-6 text-center">
            <CalendarIcon
              className="size-10 text-muted-foreground"
              aria-hidden="true"
            />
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
                className="h-11 rounded-md"
              >
                Tampilkan semua booking
              </Button>
            ) : null}
          </CardContent>
        </Card>
      ) : (
        <>
          <div className="hidden md:block">
            <Card className="overflow-hidden rounded-lg shadow-sm">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead className="pl-4">Kode</TableHead>
                    <TableHead>Jadwal</TableHead>
                    <TableHead>Pelanggan</TableHead>
                    <TableHead className="text-right">Total</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead className="pr-4 text-right">Aksi</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {items.map((item) => (
                    <TableRow
                      key={item.id}
                      onClick={() => setSelectedBookingId(item.id)}
                      className="cursor-pointer"
                    >
                      <TableCell className="pl-4 font-medium tabular-nums">
                        {item.code}
                      </TableCell>
                      <TableCell>
                        <div className="space-y-0.5">
                          <div className="font-medium text-foreground">
                            {formatDateSummaryWib(item.startAt)}
                          </div>
                          <div className="text-xs text-muted-foreground tabular-nums">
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
                          </div>
                        </div>
                      </TableCell>
                      <TableCell className="text-right font-medium tabular-nums">
                        {formatRupiah(item.totalAmount)}
                      </TableCell>
                      <TableCell>
                        <StatusBadge status={item.status} />
                      </TableCell>
                      <TableCell className="pr-4 text-right">
                        <Button
                          type="button"
                          variant="outline"
                          onClick={(event) => {
                            event.stopPropagation()
                            setSelectedBookingId(item.id)
                          }}
                          className="h-11 rounded-md"
                        >
                          Detail
                        </Button>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </Card>
          </div>

          <div className="space-y-3 md:hidden">
            {items.map((item) => (
              <Card key={item.id} className="rounded-lg shadow-sm">
                <CardContent className="space-y-3 p-4">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <StatusBadge status={item.status} />
                    <span className="text-xs font-medium text-muted-foreground tabular-nums">
                      {item.code}
                    </span>
                  </div>

                  <div className="space-y-1">
                    <p className="text-base font-medium text-foreground">
                      {item.customerName}
                    </p>
                    <p className="text-sm text-muted-foreground tabular-nums">
                      {formatPhone(item.customerPhone)}
                    </p>
                  </div>

                  <div className="flex flex-wrap items-baseline justify-between gap-2 rounded-md bg-secondary p-3 text-sm">
                    <div className="space-y-0.5">
                      <p className="font-medium text-foreground">
                        {formatDateSummaryWib(item.startAt)}
                      </p>
                      <p className="text-xs text-muted-foreground tabular-nums">
                        {formatTimeRangeWib(item.startAt, item.endAt)} (
                        {item.durationHours} jam)
                      </p>
                    </div>
                    <span className="font-semibold text-foreground tabular-nums">
                      {formatRupiah(item.totalAmount)}
                    </span>
                  </div>

                  <Button
                    type="button"
                    variant="outline"
                    onClick={() => setSelectedBookingId(item.id)}
                    className="h-11 w-full rounded-md"
                  >
                    Lihat detail
                  </Button>
                </CardContent>
              </Card>
            ))}
          </div>

          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <p className="text-sm text-muted-foreground tabular-nums">
              Halaman {currentPage} dari {totalPages} · {total} booking
            </p>
            <div className="flex items-center gap-2">
              <Button
                type="button"
                variant="outline"
                disabled={currentPage <= 1 || bookingsQuery.isFetching}
                onClick={() => setPage((prev) => Math.max(1, prev - 1))}
                className="h-11 flex-1 rounded-md sm:flex-none"
              >
                Sebelumnya
              </Button>
              <Button
                type="button"
                variant="outline"
                disabled={currentPage >= totalPages || bookingsQuery.isFetching}
                onClick={() => setPage((prev) => prev + 1)}
                className="h-11 flex-1 rounded-md sm:flex-none"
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
