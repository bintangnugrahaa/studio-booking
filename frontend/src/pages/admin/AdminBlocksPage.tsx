import { useMemo, useState } from 'react'
import { Controller, useForm, useWatch } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import { z } from 'zod'
import { id as idLocale } from 'react-day-picker/locale/id'
import {
  AlertCircle,
  Ban,
  Calendar as CalendarIcon,
  Loader2,
  Trash2,
} from 'lucide-react'
import { toast } from 'sonner'
import { isApiError } from '@/api/client'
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
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'
import { Input } from '@/components/ui/input'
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
import {
  useAdminBlockedSlots,
  useCreateBlockedSlot,
  useDeleteBlockedSlot,
} from '@/hooks/useAdminBlocks'
import { useStudio } from '@/hooks/useStudio'
import {
  addDaysToDateString,
  buildWibHourIso,
  calendarDateToDateString,
  dateStringToCalendarDate,
  formatDateSummaryWib,
  formatDateTimeWib,
  formatDateWib,
  formatOperatingHoursWib,
  formatTimeRangeWib,
  formatTimeWib,
  getTodayWibDateString,
  getWibDateString,
} from '@/lib/format'
import type { BlockedSlotItem } from '@/types/api'

const MAX_REASON_LEN = 200

const START_HOURS = Array.from({ length: 24 }, (_, hour) => hour)
const END_HOURS = Array.from({ length: 24 }, (_, index) => index + 1)

function formatHourLabel(hour: number): string {
  return `${String(hour).padStart(2, '0')}:00`
}

const createBlockedSlotSchema = z
  .object({
    date: z
      .string()
      .regex(/^\d{4}-\d{2}-\d{2}$/, 'Tanggal wajib dipilih.'),
    startHour: z.coerce
      .number()
      .int()
      .min(0, 'Jam mulai tidak valid.')
      .max(23, 'Jam mulai maksimal 23:00.'),
    endHour: z.coerce
      .number()
      .int()
      .min(1, 'Jam selesai minimal 01:00.')
      .max(24, 'Jam selesai maksimal 24:00.'),
    reason: z
      .string()
      .trim()
      .max(MAX_REASON_LEN, `Alasan maksimal ${MAX_REASON_LEN} karakter.`),
  })
  .refine((values) => values.endHour > values.startHour, {
    message: 'Jam selesai harus lebih lambat dari jam mulai.',
    path: ['endHour'],
  })

type CreateBlockedSlotFormInput = z.input<typeof createBlockedSlotSchema>
type CreateBlockedSlotFormValues = z.output<typeof createBlockedSlotSchema>

function formatBlockedSlotParts(item: BlockedSlotItem): {
  dateLabel: string
  timeLabel: string
  summaryLabel: string
} {
  const startDate = getWibDateString(item.startAt)
  const endDate = getWibDateString(item.endAt)

  if (startDate && startDate === endDate) {
    const dateLabel = formatDateSummaryWib(item.startAt)
    const timeLabel = formatTimeRangeWib(item.startAt, item.endAt)
    return {
      dateLabel,
      timeLabel,
      summaryLabel: `${dateLabel} · ${timeLabel}`,
    }
  }

  if (
    startDate &&
    endDate === addDaysToDateString(startDate, 1) &&
    formatTimeWib(item.endAt) === '00:00'
  ) {
    const dateLabel = formatDateSummaryWib(item.startAt)
    const timeLabel = `${formatTimeWib(item.startAt)}–24:00 WIB`
    return {
      dateLabel,
      timeLabel,
      summaryLabel: `${dateLabel} · ${timeLabel}`,
    }
  }

  const startFull = formatDateTimeWib(item.startAt)
  const endFull = formatDateTimeWib(item.endAt)
  return {
    dateLabel: `${formatDateSummaryWib(item.startAt)} – ${formatDateSummaryWib(item.endAt)}`,
    timeLabel: `${formatTimeWib(item.startAt)}–${formatTimeWib(item.endAt)} WIB`,
    summaryLabel: `${startFull} – ${endFull}`,
  }
}

function BlocksSkeleton() {
  return (
    <div
      className="space-y-3"
      aria-busy="true"
      aria-label="Memuat daftar blokir jadwal"
    >
      {Array.from({ length: 4 }, (_, index) => (
        <Skeleton key={index} className="h-16 w-full rounded-lg" />
      ))}
    </div>
  )
}

export default function AdminBlocksPage() {
  const { data: studio } = useStudio()
  const blocksQuery = useAdminBlockedSlots()
  const createMutation = useCreateBlockedSlot()
  const deleteMutation = useDeleteBlockedSlot()

  const [isCalendarOpen, setIsCalendarOpen] = useState(false)
  const [formAlert, setFormAlert] = useState<{
    title: string
    message: string
  } | null>(null)
  const [slotToDelete, setSlotToDelete] = useState<BlockedSlotItem | null>(
    null,
  )

  const todayWib = getTodayWibDateString()
  const minCalendarDate = useMemo(
    () => dateStringToCalendarDate(todayWib),
    [todayWib],
  )

  const {
    control,
    register,
    handleSubmit,
    setValue,
    setError,
    resetField,
    formState: { errors },
  } = useForm<
    CreateBlockedSlotFormInput,
    unknown,
    CreateBlockedSlotFormValues
  >({
    resolver: zodResolver(createBlockedSlotSchema),
    defaultValues: {
      date: todayWib,
      startHour: String(studio?.openHour ?? 9),
      endHour: String(studio?.closeHour ?? 21),
      reason: '',
    },
  })

  const watchedDate = useWatch({ control, name: 'date' })
  const watchedStartHour = Number(
    useWatch({ control, name: 'startHour' }) ?? 9,
  )
  const watchedEndHour = Number(useWatch({ control, name: 'endHour' }) ?? 21)
  const watchedReason = useWatch({ control, name: 'reason' }) ?? ''

  const selectedCalendarDate = useMemo(
    () => dateStringToCalendarDate(watchedDate),
    [watchedDate],
  )

  const isSubmitting = createMutation.isPending
  const items = blocksQuery.data?.items ?? []

  const onSubmit = async (values: CreateBlockedSlotFormValues) => {
    setFormAlert(null)

    const startAt = buildWibHourIso(values.date, values.startHour)
    const endAt = buildWibHourIso(values.date, values.endHour)

    try {
      await createMutation.mutateAsync({
        startAt,
        endAt,
        reason: values.reason ? values.reason : undefined,
      })
      resetField('reason', { defaultValue: '' })
      toast.success('Blokir jadwal berhasil ditambahkan.')
    } catch (error) {
      if (!isApiError(error)) {
        setFormAlert({
          title: 'Gagal menambah blokir',
          message: 'Terjadi kesalahan. Coba lagi sebentar lagi.',
        })
        return
      }

      if (error.status === 401 || error.code === 'UNAUTHORIZED') {
        return
      }

      if (error.code === 'SLOT_TAKEN') {
        const message =
          error.message ||
          'Rentang waktu ini bertabrakan dengan booking aktif atau blokir jadwal lain.'
        setFormAlert({
          title: 'Jadwal bertabrakan (SLOT_TAKEN)',
          message,
        })
        toast.error(message)
        return
      }

      if (error.code === 'VALIDATION_ERROR') {
        const fields = error.details?.fields
        if (fields && typeof fields === 'object') {
          const reasonMsg = (fields as Record<string, unknown>).reason
          if (typeof reasonMsg === 'string') {
            setError('reason', { type: 'server', message: reasonMsg })
          }
          const endMsg = (fields as Record<string, unknown>).end_at
          if (typeof endMsg === 'string') {
            setError('endHour', { type: 'server', message: endMsg })
          }
          const startMsg = (fields as Record<string, unknown>).start_at
          if (typeof startMsg === 'string') {
            setError('startHour', { type: 'server', message: startMsg })
          }
        }
        setFormAlert({
          title: 'Data blokir belum valid',
          message: error.message || 'Periksa kembali tanggal dan jam yang dipilih.',
        })
        return
      }

      setFormAlert({
        title: 'Gagal menambah blokir',
        message: 'Terjadi kesalahan. Coba lagi sebentar lagi.',
      })
    }
  }

  const handleConfirmDelete = async () => {
    if (!slotToDelete) {
      return
    }
    try {
      await deleteMutation.mutateAsync(slotToDelete.id)
      setSlotToDelete(null)
      toast.success('Blokir jadwal berhasil dihapus.')
    } catch (error) {
      if (isApiError(error)) {
        if (error.status === 401 || error.code === 'UNAUTHORIZED') {
          setSlotToDelete(null)
          return
        }
        if (error.status === 404) {
          setSlotToDelete(null)
          void blocksQuery.refetch()
          toast.error('Blokir jadwal tidak ditemukan atau sudah dihapus.')
          return
        }
        toast.error(error.message)
        return
      }
      toast.error('Terjadi kesalahan. Coba lagi sebentar lagi.')
    }
  }

  const deleteSlotSummary = slotToDelete
    ? formatBlockedSlotParts(slotToDelete).summaryLabel
    : ''

  return (
    <div className="space-y-6">
      <div className="space-y-1">
        <h1 className="text-2xl font-semibold tracking-tight md:text-3xl">
          Blokir Jadwal
        </h1>
        <p className="text-sm text-muted-foreground">
          Tutup rentang jam tertentu agar tidak bisa dipesan pelanggan (libur,
          maintenance, atau acara internal).
        </p>
      </div>

      <Card className="rounded-lg shadow-sm">
        <CardHeader className="space-y-1 p-4 md:p-6">
          <CardTitle className="text-lg font-semibold">
            Tambah Blokir Jadwal
          </CardTitle>
          <CardDescription className="text-sm text-muted-foreground tabular-nums">
            {studio
              ? `Jam operasional studio: ${formatOperatingHoursWib(studio.openHour, studio.closeHour)}.`
              : 'Pilih tanggal dan jam bulat WIB untuk menutup jadwal.'}
          </CardDescription>
        </CardHeader>

        <CardContent className="p-4 pt-0 md:p-6 md:pt-0">
          <form
            onSubmit={(event) => void handleSubmit(onSubmit)(event)}
            noValidate
            className="space-y-4"
          >
            {formAlert ? (
              <Alert variant="destructive">
                <AlertCircle aria-hidden="true" />
                <AlertTitle>{formAlert.title}</AlertTitle>
                <AlertDescription>{formAlert.message}</AlertDescription>
              </Alert>
            ) : null}

            <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
              <div className="space-y-2">
                <Label htmlFor="block-date-trigger">Tanggal</Label>
                <Controller
                  control={control}
                  name="date"
                  render={({ field }) => (
                    <Popover
                      open={isCalendarOpen}
                      onOpenChange={setIsCalendarOpen}
                    >
                      <PopoverTrigger asChild>
                        <Button
                          id="block-date-trigger"
                          type="button"
                          variant="outline"
                          disabled={isSubmitting}
                          aria-invalid={Boolean(errors.date)}
                          aria-describedby={
                            errors.date ? 'block-date-error' : undefined
                          }
                          className="h-11 w-full justify-start gap-2 rounded-md text-left font-normal"
                        >
                          <CalendarIcon
                            className="size-4 text-muted-foreground"
                            aria-hidden="true"
                          />
                          <span className="truncate">
                            {formatDateWib(field.value)}
                          </span>
                        </Button>
                      </PopoverTrigger>
                      <PopoverContent className="w-auto p-0" align="start">
                        <Calendar
                          mode="single"
                          selected={selectedCalendarDate}
                          onSelect={(date) => {
                            if (!date) {
                              return
                            }
                            const nextDate = calendarDateToDateString(date)
                            if (nextDate < todayWib) {
                              return
                            }
                            field.onChange(nextDate)
                            setFormAlert(null)
                            setIsCalendarOpen(false)
                          }}
                          disabled={
                            minCalendarDate ? { before: minCalendarDate } : undefined
                          }
                          startMonth={minCalendarDate}
                          locale={idLocale}
                          autoFocus
                        />
                      </PopoverContent>
                    </Popover>
                  )}
                />
                {errors.date ? (
                  <p
                    id="block-date-error"
                    role="alert"
                    className="text-sm text-destructive"
                  >
                    {errors.date.message}
                  </p>
                ) : null}
              </div>

              <div className="space-y-2">
                <Label htmlFor="block-start-hour">Jam mulai (WIB)</Label>
                <Controller
                  control={control}
                  name="startHour"
                  render={({ field }) => (
                    <Select
                      value={String(field.value)}
                      disabled={isSubmitting}
                      onValueChange={(value) => {
                        field.onChange(value)
                        setFormAlert(null)
                        const nextStart = Number(value)
                        if (watchedEndHour <= nextStart) {
                          setValue(
                            'endHour',
                            String(Math.min(24, nextStart + 1)),
                            { shouldValidate: true },
                          )
                        }
                      }}
                    >
                      <SelectTrigger
                        id="block-start-hour"
                        aria-invalid={Boolean(errors.startHour)}
                        aria-describedby={
                          errors.startHour ? 'block-start-error' : undefined
                        }
                        className="h-11 w-full rounded-lg tabular-nums data-[size=default]:h-11"
                      >
                        <SelectValue placeholder="Pilih jam mulai" />
                      </SelectTrigger>
                      <SelectContent>
                        {START_HOURS.map((hour) => (
                          <SelectItem
                            key={hour}
                            value={String(hour)}
                            className="tabular-nums"
                          >
                            {formatHourLabel(hour)}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  )}
                />
                {errors.startHour ? (
                  <p
                    id="block-start-error"
                    role="alert"
                    className="text-sm text-destructive"
                  >
                    {errors.startHour.message}
                  </p>
                ) : null}
              </div>

              <div className="space-y-2">
                <Label htmlFor="block-end-hour">Jam selesai (WIB)</Label>
                <Controller
                  control={control}
                  name="endHour"
                  render={({ field }) => (
                    <Select
                      value={String(field.value)}
                      disabled={isSubmitting}
                      onValueChange={(value) => {
                        field.onChange(value)
                        setFormAlert(null)
                      }}
                    >
                      <SelectTrigger
                        id="block-end-hour"
                        aria-invalid={Boolean(errors.endHour)}
                        aria-describedby={
                          errors.endHour ? 'block-end-error' : undefined
                        }
                        className="h-11 w-full rounded-lg tabular-nums data-[size=default]:h-11"
                      >
                        <SelectValue placeholder="Pilih jam selesai" />
                      </SelectTrigger>
                      <SelectContent>
                        {END_HOURS.filter((hour) => hour > watchedStartHour).map(
                          (hour) => (
                            <SelectItem
                              key={hour}
                              value={String(hour)}
                              className="tabular-nums"
                            >
                              {formatHourLabel(hour)}
                            </SelectItem>
                          ),
                        )}
                      </SelectContent>
                    </Select>
                  )}
                />
                {errors.endHour ? (
                  <p
                    id="block-end-error"
                    role="alert"
                    className="text-sm text-destructive"
                  >
                    {errors.endHour.message}
                  </p>
                ) : null}
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <Label htmlFor="block-reason">Alasan (opsional)</Label>
                <span className="text-xs text-muted-foreground tabular-nums">
                  {watchedReason.length}/{MAX_REASON_LEN}
                </span>
              </div>
              <Input
                id="block-reason"
                type="text"
                placeholder="Contoh: Libur Natal atau perawatan peralatan"
                disabled={isSubmitting}
                aria-invalid={Boolean(errors.reason)}
                aria-describedby={
                  errors.reason ? 'block-reason-error' : undefined
                }
                className="h-11"
                {...register('reason')}
              />
              {errors.reason ? (
                <p
                  id="block-reason-error"
                  role="alert"
                  className="text-sm text-destructive"
                >
                  {errors.reason.message}
                </p>
              ) : null}
            </div>

            <div className="flex justify-end">
              <Button
                type="submit"
                disabled={isSubmitting}
                className="h-11 w-full rounded-md md:w-auto"
              >
                {isSubmitting ? (
                  <>
                    <Loader2
                      className="size-4 animate-spin"
                      aria-hidden="true"
                    />
                    <span>Menyimpan blokir...</span>
                  </>
                ) : (
                  <>
                    <Ban className="size-4" aria-hidden="true" />
                    <span>Blokir Jadwal</span>
                  </>
                )}
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>

      <div className="space-y-3">
        <div className="space-y-1">
          <h2 className="text-lg font-semibold text-foreground">
            Daftar Blokir Aktif
          </h2>
          <p className="text-sm text-muted-foreground">
            Menampilkan blokir mulai hari ini hingga 60 hari ke depan.
          </p>
        </div>

        {blocksQuery.isPending ? (
          <BlocksSkeleton />
        ) : blocksQuery.isError ? (
          <Alert variant="destructive">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Gagal memuat daftar blokir</AlertTitle>
            <AlertDescription className="space-y-3">
              <p>
                {isApiError(blocksQuery.error)
                  ? blocksQuery.error.message
                  : 'Terjadi kesalahan. Coba lagi sebentar lagi.'}
              </p>
              <Button
                type="button"
                variant="outline"
                disabled={blocksQuery.isFetching}
                onClick={() => void blocksQuery.refetch()}
                className="h-11 rounded-md"
              >
                {blocksQuery.isFetching ? (
                  <Loader2
                    className="size-4 animate-spin"
                    aria-hidden="true"
                  />
                ) : null}
                <span>Coba lagi</span>
              </Button>
            </AlertDescription>
          </Alert>
        ) : items.length === 0 ? (
          <Card className="rounded-lg shadow-sm">
            <CardContent className="flex flex-col items-center gap-3 p-6 text-center">
              <Ban
                className="size-10 text-muted-foreground"
                aria-hidden="true"
              />
              <div className="space-y-1">
                <p className="text-base font-medium text-foreground">
                  Belum ada jadwal yang diblokir
                </p>
                <p className="text-sm text-muted-foreground">
                  Gunakan formulir di atas jika ingin menutup jam tertentu.
                </p>
              </div>
            </CardContent>
          </Card>
        ) : (
          <>
            <div className="hidden md:block">
              <Card className="overflow-hidden rounded-lg shadow-sm">
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead className="pl-4">Tanggal</TableHead>
                      <TableHead>Jam (WIB)</TableHead>
                      <TableHead>Alasan</TableHead>
                      <TableHead className="pr-4 text-right">Aksi</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {items.map((item) => {
                      const formatted = formatBlockedSlotParts(item)
                      return (
                        <TableRow key={item.id}>
                          <TableCell className="pl-4 font-medium text-foreground">
                            {formatted.dateLabel}
                          </TableCell>
                          <TableCell className="tabular-nums text-foreground">
                            {formatted.timeLabel}
                          </TableCell>
                          <TableCell className="max-w-sm whitespace-normal text-muted-foreground">
                            {item.reason?.trim() ? item.reason : '-'}
                          </TableCell>
                          <TableCell className="pr-4 text-right">
                            <Button
                              type="button"
                              variant="outline"
                              onClick={() => setSlotToDelete(item)}
                              className="h-11 rounded-md text-destructive hover:bg-destructive/10 hover:text-destructive"
                            >
                              <Trash2 className="size-4" aria-hidden="true" />
                              <span>Hapus</span>
                            </Button>
                          </TableCell>
                        </TableRow>
                      )
                    })}
                  </TableBody>
                </Table>
              </Card>
            </div>

            <div className="space-y-3 md:hidden">
              {items.map((item) => {
                const formatted = formatBlockedSlotParts(item)
                return (
                  <Card key={item.id} className="rounded-lg shadow-sm">
                    <CardContent className="space-y-3 p-4">
                      <div className="space-y-1">
                        <p className="text-base font-medium text-foreground">
                          {formatted.dateLabel}
                        </p>
                        <p className="text-sm text-foreground tabular-nums">
                          {formatted.timeLabel}
                        </p>
                      </div>

                      <p className="text-sm text-muted-foreground">
                        Alasan: {item.reason?.trim() ? item.reason : '-'}
                      </p>

                      <Button
                        type="button"
                        variant="outline"
                        onClick={() => setSlotToDelete(item)}
                        className="h-11 w-full rounded-md text-destructive hover:bg-destructive/10 hover:text-destructive"
                      >
                        <Trash2 className="size-4" aria-hidden="true" />
                        <span>Hapus blokir</span>
                      </Button>
                    </CardContent>
                  </Card>
                )
              })}
            </div>
          </>
        )}
      </div>

      <AlertDialog
        open={Boolean(slotToDelete)}
        onOpenChange={(open) => {
          if (!open && !deleteMutation.isPending) {
            setSlotToDelete(null)
          }
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Hapus blokir jadwal?</AlertDialogTitle>
            <AlertDialogDescription>
              Blokir untuk{' '}
              <span className="font-medium text-foreground">
                {deleteSlotSummary}
              </span>
              {slotToDelete?.reason?.trim()
                ? ` (${slotToDelete.reason.trim()})`
                : ''}{' '}
              akan dihapus dan jam tersebut akan tersedia lagi bagi pelanggan.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel
              disabled={deleteMutation.isPending}
              className="h-11 rounded-md"
            >
              Batal
            </AlertDialogCancel>
            <Button
              type="button"
              variant="destructive"
              disabled={deleteMutation.isPending}
              onClick={() => void handleConfirmDelete()}
              className="h-11 rounded-md"
            >
              {deleteMutation.isPending ? (
                <>
                  <Loader2
                    className="size-4 animate-spin"
                    aria-hidden="true"
                  />
                  <span>Menghapus...</span>
                </>
              ) : (
                <span>Ya, Hapus</span>
              )}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
