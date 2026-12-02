import { useMemo, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { AlertCircle, Calendar as CalendarIcon, Loader2 } from 'lucide-react'
import { id as idLocale } from 'react-day-picker/locale/id'
import BookingForm, { type BookingFormValues } from '@/components/BookingForm'
import SlotGrid from '@/components/SlotGrid'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
} from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { Skeleton } from '@/components/ui/skeleton'
import { isApiError } from '@/api/client'
import { useAvailability } from '@/hooks/useAvailability'
import { useStudio } from '@/hooks/useStudio'
import {
  addDaysToDateString,
  calendarDateToDateString,
  dateStringToCalendarDate,
  formatDateWib,
  formatOperatingHoursWib,
  formatRupiah,
  getTodayWibDateString,
} from '@/lib/format'
import { canStartSlotAt, getSelectedSlotRange } from '@/lib/slots'

const SLOT_SKELETON_COUNT = 12
const SLOT_TAKEN_MESSAGE =
  'Maaf, jam itu baru saja dipesan orang lain. Silakan pilih jam lain.'

type BookingStep = 'schedule' | 'details'

interface LockedSchedule {
  startAt: string
  endAt: string
  durationHours: number
  totalAmount: number
}

const EMPTY_FORM_DRAFT: BookingFormValues = {
  customerName: '',
  customerPhone: '',
  customerEmail: '',
  notes: '',
}

function SlotGridSkeleton() {
  return (
    <div className="space-y-3" aria-busy="true" aria-label="Memuat jadwal">
      <Skeleton className="h-4 w-36" />
      <div className="grid grid-cols-3 gap-2 sm:grid-cols-4">
        {Array.from({ length: SLOT_SKELETON_COUNT }, (_, index) => (
          <Skeleton key={index} className="h-11 w-full rounded-md" />
        ))}
      </div>
    </div>
  )
}

function getErrorMessage(error: unknown): string {
  if (isApiError(error) && error.code === 'OUTSIDE_RULES') {
    return error.message
  }
  return 'Terjadi kesalahan. Coba lagi sebentar lagi.'
}

export default function HomePage() {
  const navigate = useNavigate()
  const [step, setStep] = useState<BookingStep>('schedule')
  const [selectedDate, setSelectedDate] = useState<string>(() =>
    getTodayWibDateString(),
  )
  const [isCalendarOpen, setIsCalendarOpen] = useState(false)
  const [durationHours, setDurationHours] = useState(1)
  const [selectedStartAt, setSelectedStartAt] = useState<string | null>(null)
  const [lockedSchedule, setLockedSchedule] = useState<LockedSchedule | null>(
    null,
  )
  const [slotTakenMessage, setSlotTakenMessage] = useState<string | null>(null)
  const [customerDraft, setCustomerDraft] =
    useState<BookingFormValues>(EMPTY_FORM_DRAFT)

  const studioQuery = useStudio()
  const availabilityQuery = useAvailability(selectedDate)

  const todayWib = getTodayWibDateString()
  const maxDaysAhead = studioQuery.data?.maxDaysAhead ?? 30
  const maxDateWib = addDaysToDateString(todayWib, maxDaysAhead)

  const minCalendarDate = useMemo(
    () => dateStringToCalendarDate(todayWib),
    [todayWib],
  )
  const maxCalendarDate = useMemo(
    () => dateStringToCalendarDate(maxDateWib),
    [maxDateWib],
  )
  const selectedCalendarDate = useMemo(
    () => dateStringToCalendarDate(selectedDate),
    [selectedDate],
  )
  const disabledDays = useMemo(() => {
    const matchers: Array<{ before: Date } | { after: Date }> = []
    if (minCalendarDate) {
      matchers.push({ before: minCalendarDate })
    }
    if (maxCalendarDate) {
      matchers.push({ after: maxCalendarDate })
    }
    return matchers
  }, [minCalendarDate, maxCalendarDate])

  const maxHoursPerBooking = studioQuery.data?.maxHoursPerBooking ?? 4
  const effectiveDuration = Math.min(durationHours, maxHoursPerBooking)
  const slots = useMemo(
    () => availabilityQuery.data?.slots ?? [],
    [availabilityQuery.data?.slots],
  )

  const selectedRange = useMemo(
    () => getSelectedSlotRange(slots, selectedStartAt, effectiveDuration),
    [slots, selectedStartAt, effectiveDuration],
  )
  const activeStartAt = selectedRange ? selectedRange.startSlot.startAt : null

  const handleSelectStartAt = (startAt: string) => {
    setSlotTakenMessage(null)
    setSelectedStartAt((prev) => (prev === startAt ? null : startAt))
  }

  const handleDateSelect = (date: Date | undefined) => {
    if (!date) {
      return
    }
    const nextDate = calendarDateToDateString(date)
    if (nextDate < todayWib || nextDate > maxDateWib) {
      return
    }
    setSlotTakenMessage(null)
    setSelectedDate(nextDate)
    setSelectedStartAt(null)
    setIsCalendarOpen(false)
  }

  const handleDurationChange = (nextDuration: number) => {
    setSlotTakenMessage(null)
    setDurationHours(nextDuration)
    if (selectedStartAt) {
      const currentIndex = slots.findIndex(
        (slot) => slot.startAt === selectedStartAt,
      )
      if (!canStartSlotAt(slots, currentIndex, nextDuration)) {
        setSelectedStartAt(null)
      }
    }
  }

  const handleProceedToDetails = () => {
    if (!selectedRange || !studioQuery.data) {
      return
    }
    setSlotTakenMessage(null)
    setLockedSchedule({
      startAt: selectedRange.startSlot.startAt,
      endAt: selectedRange.endSlot.endAt,
      durationHours: effectiveDuration,
      totalAmount: studioQuery.data.pricePerHour * effectiveDuration,
    })
    setStep('details')
  }

  const handleBackToSchedule = (currentValues: BookingFormValues) => {
    setCustomerDraft(currentValues)
    setStep('schedule')
    void availabilityQuery.refetch()
  }

  const handleSlotTaken = (currentValues: BookingFormValues) => {
    setCustomerDraft(currentValues)
    setSelectedStartAt(null)
    setLockedSchedule(null)
    setSlotTakenMessage(SLOT_TAKEN_MESSAGE)
    setStep('schedule')
    void availabilityQuery.refetch()
  }

  if (studioQuery.isPending) {
    return (
      <Card className="rounded-lg shadow-sm">
        <CardHeader className="space-y-2 p-4 md:p-6">
          <Skeleton className="h-8 w-48" />
          <Skeleton className="h-4 w-56" />
        </CardHeader>
        <CardContent className="space-y-6 p-4 pt-0 md:p-6 md:pt-0">
          <div className="space-y-2">
            <Skeleton className="h-4 w-28" />
            <Skeleton className="h-11 w-full rounded-md" />
          </div>
          <div className="space-y-2">
            <Skeleton className="h-4 w-24" />
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
              {Array.from({ length: 4 }, (_, index) => (
                <Skeleton key={index} className="h-11 w-full rounded-md" />
              ))}
            </div>
          </div>
          <SlotGridSkeleton />
          <Skeleton className="h-11 w-full rounded-md" />
        </CardContent>
      </Card>
    )
  }

  if (studioQuery.isError) {
    return (
      <Alert variant="destructive">
        <AlertCircle aria-hidden="true" />
        <AlertTitle>Gagal memuat data studio</AlertTitle>
        <AlertDescription className="space-y-3">
          <p>{getErrorMessage(studioQuery.error)}</p>
          <Button
            type="button"
            variant="outline"
            disabled={studioQuery.isFetching}
            className="h-11 rounded-md"
            onClick={() => void studioQuery.refetch()}
          >
            {studioQuery.isFetching ? (
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            ) : null}
            <span>Coba lagi</span>
          </Button>
        </AlertDescription>
      </Alert>
    )
  }

  const studio = studioQuery.data
  const durationOptions = Array.from(
    { length: Math.max(1, studio.maxHoursPerBooking) },
    (_, index) => index + 1,
  )

  if (step === 'details' && lockedSchedule) {
    return (
      <Card className="rounded-lg shadow-sm">
        <CardHeader className="space-y-1 p-4 md:p-6">
          <h1
            data-slot="card-title"
            className="text-2xl font-semibold tracking-tight md:text-3xl"
          >
            Data Pemesan
          </h1>
          <CardDescription className="text-sm text-muted-foreground">
            Isi kontak untuk menerima konfirmasi WhatsApp, email, dan QRIS.
          </CardDescription>
        </CardHeader>
        <CardContent className="p-4 pt-0 md:p-6 md:pt-0">
          <BookingForm
            startAt={lockedSchedule.startAt}
            endAt={lockedSchedule.endAt}
            durationHours={lockedSchedule.durationHours}
            totalAmount={lockedSchedule.totalAmount}
            initialValues={customerDraft}
            onDraftChange={setCustomerDraft}
            onBack={handleBackToSchedule}
            onSlotTaken={handleSlotTaken}
            onSuccess={(response) =>
              void navigate(`/booking/${response.booking.code}`)
            }
          />
        </CardContent>
      </Card>
    )
  }

  return (
    <Card className="rounded-lg shadow-sm">
      <CardHeader className="space-y-1 p-4 md:p-6">
        <h1
          data-slot="card-title"
          className="text-2xl font-semibold tracking-tight md:text-3xl"
        >
          Pesan Jadwal Studio
        </h1>
        <CardDescription className="text-sm text-muted-foreground tabular-nums">
          {formatRupiah(studio.pricePerHour)} / jam · Buka{' '}
          {formatOperatingHoursWib(studio.openHour, studio.closeHour)}
        </CardDescription>
      </CardHeader>

      <CardContent className="space-y-6 p-4 pt-0 md:p-6 md:pt-0">
        {slotTakenMessage ? (
          <Alert variant="destructive">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Jam tidak lagi tersedia</AlertTitle>
            <AlertDescription>{slotTakenMessage}</AlertDescription>
          </Alert>
        ) : null}

        <div className="space-y-2">
          <Label htmlFor="booking-date-trigger">Tanggal booking</Label>
          <Popover open={isCalendarOpen} onOpenChange={setIsCalendarOpen}>
            <PopoverTrigger asChild>
              <Button
                id="booking-date-trigger"
                type="button"
                variant="outline"
                className="h-11 w-full justify-start gap-2 rounded-md text-left font-normal"
              >
                <CalendarIcon
                  className="size-4 text-muted-foreground"
                  aria-hidden="true"
                />
                <span>{formatDateWib(selectedDate)}</span>
              </Button>
            </PopoverTrigger>
            <PopoverContent className="w-auto p-0" align="start">
              <Calendar
                mode="single"
                selected={selectedCalendarDate}
                onSelect={handleDateSelect}
                disabled={disabledDays}
                startMonth={minCalendarDate}
                endMonth={maxCalendarDate}
                locale={idLocale}
                autoFocus
              />
            </PopoverContent>
          </Popover>
        </div>

        <div className="space-y-2">
          <Label>Durasi sewa</Label>
          <div
            role="group"
            aria-label="Durasi sewa"
            className="grid grid-cols-2 gap-2 sm:grid-cols-4"
          >
            {durationOptions.map((hours) => {
              const isActive = hours === effectiveDuration
              return (
                <Button
                  key={hours}
                  type="button"
                  variant={isActive ? 'default' : 'outline'}
                  aria-pressed={isActive}
                  onClick={() => handleDurationChange(hours)}
                  className={
                    isActive
                      ? 'h-11 rounded-md tabular-nums'
                      : 'h-11 rounded-md tabular-nums hover:bg-accent hover:text-accent-foreground'
                  }
                >
                  {hours} jam
                </Button>
              )
            })}
          </div>
        </div>

        {availabilityQuery.isPending ? (
          <SlotGridSkeleton />
        ) : availabilityQuery.isError ? (
          <Alert variant="destructive">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Gagal memuat jadwal</AlertTitle>
            <AlertDescription className="space-y-3">
              <p>{getErrorMessage(availabilityQuery.error)}</p>
              <Button
                type="button"
                variant="outline"
                disabled={availabilityQuery.isFetching}
                className="h-11 rounded-md"
                onClick={() => void availabilityQuery.refetch()}
              >
                {availabilityQuery.isFetching ? (
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                ) : null}
                <span>Coba lagi</span>
              </Button>
            </AlertDescription>
          </Alert>
        ) : (
          <SlotGrid
            slots={slots}
            durationHours={effectiveDuration}
            pricePerHour={studio.pricePerHour}
            selectedStartAt={activeStartAt}
            onSelectStartAt={handleSelectStartAt}
          />
        )}

        <Button
          type="button"
          className="h-11 w-full rounded-md"
          disabled={
            !selectedRange ||
            availabilityQuery.isPending ||
            availabilityQuery.isError
          }
          onClick={handleProceedToDetails}
        >
          Lanjut
        </Button>
      </CardContent>
    </Card>
  )
}
