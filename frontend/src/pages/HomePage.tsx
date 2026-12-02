import { useMemo, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import {
  AlertCircle,
  BarChart2,
  Calendar as CalendarIcon,
  Clock,
  Lightbulb,
  Loader2,
  Mail,
  MessageCircle,
  Plus,
  QrCode,
  ShieldCheck,
  Sparkles,
  Star,
} from 'lucide-react'
import { id as idLocale } from 'react-day-picker/locale/id'
import skyHeroBackdrop from '@/assets/sky-hero.jpg'
import BookingForm, { type BookingFormValues } from '@/components/BookingForm'
import BrandMark from '@/components/BrandMark'
import LimePillButton from '@/components/LimePillButton'
import SkyNavbar from '@/components/SkyNavbar'
import SlotGrid from '@/components/SlotGrid'
import StepProgress from '@/components/StepProgress'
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
import { isApiError } from '@/api/client'
import { useAvailability } from '@/hooks/useAvailability'
import { useStudio } from '@/hooks/useStudio'
import {
  addDaysToDateString,
  calendarDateToDateString,
  dateStringToCalendarDate,
  formatDateSummaryWib,
  formatDateWib,
  formatOperatingHoursWib,
  formatRupiah,
  formatShortDateWib,
  formatTimeRangeWib,
  formatTimeWib,
  getTodayWibDateString,
} from '@/lib/format'
import { canStartSlotAt, getSelectedSlotRange } from '@/lib/slots'
import { cn } from '@/lib/utils'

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

const CAPABILITY_BADGES = [
  { label: 'Midtrans QRIS', icon: QrCode },
  { label: 'Fonnte WhatsApp', icon: MessageCircle },
  { label: 'Resend Email', icon: Mail },
  { label: 'Asia/Jakarta WIB', icon: Clock },
  { label: 'Anti Double-Booking', icon: ShieldCheck },
] as const

function SlotGridSkeleton() {
  return (
    <div className="space-y-4" aria-busy="true" aria-label="Memuat jadwal">
      <div className="flex items-center justify-between gap-2">
        <Skeleton className="h-5 w-40" />
        <Skeleton className="h-4 w-20" />
      </div>
      <div className="grid grid-cols-3 gap-2 sm:grid-cols-4">
        {Array.from({ length: SLOT_SKELETON_COUNT }, (_, index) => (
          <Skeleton key={index} className="h-12 w-full rounded-xl sm:h-14" />
        ))}
      </div>
    </div>
  )
}

function HomePageSkeleton() {
  return (
    <div className="space-y-8" aria-busy="true" aria-label="Memuat studio">
      <Skeleton className="h-[460px] w-full rounded-[28px]" />
      <div className="mx-auto max-w-5xl space-y-6 px-2">
        <Skeleton className="mx-auto h-10 w-80 max-w-full" />
        <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
          <Skeleton className="h-72 rounded-[24px]" />
          <Skeleton className="h-72 rounded-[24px]" />
          <Skeleton className="h-72 rounded-[24px]" />
        </div>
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

  const quickDates = useMemo(() => {
    const candidates = [
      { offset: 0, label: 'Hari Ini' },
      { offset: 1, label: 'Besok' },
      { offset: 2, label: 'Lusa' },
    ]
    return candidates
      .filter((item) => item.offset <= maxDaysAhead)
      .map((item) => {
        const dateStr = addDaysToDateString(todayWib, item.offset)
        return {
          dateStr,
          label: item.label,
          shortDate: formatShortDateWib(dateStr),
        }
      })
  }, [todayWib, maxDaysAhead])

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

  const applyDateSelection = (nextDate: string) => {
    if (nextDate < todayWib || nextDate > maxDateWib) {
      return
    }
    setSlotTakenMessage(null)
    setSelectedDate(nextDate)
    setSelectedStartAt(null)
  }

  const handleSelectStartAt = (startAt: string) => {
    setSlotTakenMessage(null)
    setSelectedStartAt((prev) => (prev === startAt ? null : startAt))
  }

  const handleDateSelect = (date: Date | undefined) => {
    if (!date) {
      return
    }
    applyDateSelection(calendarDateToDateString(date))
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
    return <HomePageSkeleton />
  }

  if (studioQuery.isError) {
    return (
      <div className="space-y-6">
        <header className="sky-hero-gradient overflow-hidden rounded-[20px] shadow-xs sm:rounded-[24px]">
          <SkyNavbar studioName="Studio Booking" isHome />
        </header>
        <div className="mx-auto max-w-xl px-2">
          <Alert variant="destructive" className="rounded-2xl">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Gagal memuat data studio</AlertTitle>
            <AlertDescription className="space-y-3">
              <p>{getErrorMessage(studioQuery.error)}</p>
              <Button
                type="button"
                variant="outline"
                disabled={studioQuery.isFetching}
                className="h-11 rounded-full"
                onClick={() => void studioQuery.refetch()}
              >
                {studioQuery.isFetching ? (
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                ) : null}
                <span>Coba lagi</span>
              </Button>
            </AlertDescription>
          </Alert>
        </div>
      </div>
    )
  }

  const studio = studioQuery.data
  const durationOptions = Array.from(
    { length: Math.max(1, studio.maxHoursPerBooking) },
    (_, index) => index + 1,
  )

  const summaryStartAt =
    step === 'details' && lockedSchedule
      ? lockedSchedule.startAt
      : selectedRange?.startSlot.startAt ?? null
  const summaryEndAt =
    step === 'details' && lockedSchedule
      ? lockedSchedule.endAt
      : selectedRange?.endSlot.endAt ?? null
  const summaryDuration =
    step === 'details' && lockedSchedule
      ? lockedSchedule.durationHours
      : effectiveDuration
  const summaryAmount =
    step === 'details' && lockedSchedule
      ? lockedSchedule.totalAmount
      : studio.pricePerHour * effectiveDuration

  if (step === 'details' && lockedSchedule) {
    return (
      <div className="space-y-6 sm:space-y-8">
        <header className="sky-hero-gradient overflow-hidden rounded-[20px] shadow-xs sm:rounded-[24px]">
          <SkyNavbar studioName={studio.name} isHome />
        </header>

        <div className="mx-auto max-w-5xl space-y-6 px-2 sm:px-4">
          <StepProgress activeStep={2} />

          <div className="grid grid-cols-1 gap-6 lg:grid-cols-[1fr_360px] lg:items-start">
            <section className="rounded-[24px] border border-border bg-secondary/55 p-5 sm:p-7">
              <div className="mb-6 space-y-1.5">
                <p className="font-mono text-[11px] uppercase tracking-[0.14em] text-skybrand">
                  • Langkah 02
                </p>
                <h1 className="text-2xl font-medium tracking-[-0.03em] text-foreground sm:text-3xl">
                  Data Pemesan
                </h1>
                <p className="text-sm text-muted-foreground">
                  Isi kontak untuk menerima konfirmasi WhatsApp, email, dan kode
                  pembayaran QRIS.
                </p>
              </div>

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
            </section>

            <aside className="hidden rounded-[24px] bg-carbon p-6 text-white lg:sticky lg:top-6 lg:block">
              <div className="space-y-1">
                <p className="font-mono text-[10px] uppercase tracking-[0.14em] text-lime">
                  Ringkasan Terkunci
                </p>
                <h2 className="text-xl font-medium tracking-[-0.02em]">
                  {studio.name}
                </h2>
              </div>

              <div className="my-5 space-y-3 border-y border-white/15 py-4 text-sm">
                <div className="flex items-baseline justify-between gap-3">
                  <span className="text-white/65">Tanggal</span>
                  <span className="text-right font-medium">
                    {formatDateSummaryWib(lockedSchedule.startAt)}
                  </span>
                </div>
                <div className="flex items-baseline justify-between gap-3">
                  <span className="text-white/65">Jam sesi</span>
                  <span className="font-mono text-xs font-medium text-lime tabular-nums">
                    {formatTimeRangeWib(
                      lockedSchedule.startAt,
                      lockedSchedule.endAt,
                    )}
                  </span>
                </div>
                <div className="flex items-baseline justify-between gap-3">
                  <span className="text-white/65">Durasi</span>
                  <span className="font-medium tabular-nums">
                    {lockedSchedule.durationHours} jam
                  </span>
                </div>
              </div>

              <div className="flex items-baseline justify-between gap-3">
                <span className="text-sm text-white/75">Total bayar</span>
                <span className="font-mono text-2xl font-semibold text-lime tabular-nums">
                  {formatRupiah(lockedSchedule.totalAmount)}
                </span>
              </div>

              <p className="mt-4 text-xs leading-relaxed text-white/65">
                Setelah submit, kode QRIS berlaku selama{' '}
                {studio.paymentExpiryMinutes} menit.
              </p>
            </aside>
          </div>
        </div>
      </div>
    )
  }

  return (
    <div className="space-y-10 sm:space-y-14">
      {/* 1. Sky-Blue Rounded Hero Container matching Aeline reference */}
      <section className="sky-hero-gradient relative overflow-hidden rounded-[24px] shadow-sm sm:rounded-[32px]">
        <img
          src={skyHeroBackdrop}
          alt=""
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 h-full w-full object-cover object-bottom select-none"
        />
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 bg-gradient-to-b from-[#0356A6]/65 via-[#076EC5]/25 to-transparent"
        />

        <div className="relative z-10 flex flex-col">
          <SkyNavbar studioName={studio.name} isHome />

          {/* Hero Copy & CTAs */}
          <div className="mx-auto max-w-3xl px-4 pt-8 pb-10 text-center sm:px-6 sm:pt-12 sm:pb-12">
            <h1 className="text-[2rem] font-medium leading-[1.08] tracking-[-0.03em] text-white sm:text-5xl lg:text-[3.4rem]">
              Atur jadwal studio dengan
              <br />
              presisi dan cepat
            </h1>

            <p className="mx-auto mt-4 max-w-xl text-sm leading-relaxed text-white/90 sm:text-base">
              Reservasi privat di {studio.name} dengan slot real-time{' '}
              {formatOperatingHoursWib(studio.openHour, studio.closeHour)},
              pembayaran QRIS instan, dan pengingat otomatis ke WhatsApp serta
              email.
            </p>

            <div className="mt-7 flex flex-wrap items-center justify-center gap-3">
              <a
                href="#tentang-studio"
                className="inline-flex h-11 items-center justify-center rounded-full border border-white/25 bg-white/14 px-6 font-mono text-[11px] font-medium uppercase tracking-[0.12em] text-white backdrop-blur-sm transition-colors hover:bg-white/24"
              >
                Lihat Aturan
              </a>

              <LimePillButton href="#booking-desk" size="md">
                Mulai Booking
              </LimePillButton>
            </div>
          </div>

          {/* Curved Panoramic Card Arc across the clouds */}
          <div className="px-4 pb-8 sm:px-6 lg:px-10">
            {/* Desktop / Tablet curved arc showcase */}
            <div className="hidden items-center justify-center gap-3 md:flex lg:gap-4">
              {/* Card 1: Tilted left */}
              <div className="w-36 shrink-0 translate-y-4 -rotate-6 rounded-2xl border border-white/60 bg-white/95 p-3.5 shadow-lg lg:w-44">
                <p className="font-mono text-[10px] uppercase tracking-wider text-muted-foreground">
                  Jam Buka
                </p>
                <p className="mt-1 font-mono text-sm font-semibold text-foreground tabular-nums">
                  {String(studio.openHour).padStart(2, '0')}:00–
                  {String(studio.closeHour).padStart(2, '0')}:00
                </p>
                <div className="mt-3 flex items-end gap-1">
                  {[40, 65, 85, 100, 70, 90].map((h, idx) => (
                    <span
                      key={idx}
                      style={{ height: `${Math.round(h * 0.28)}px` }}
                      className="flex-1 rounded-sm bg-skycyan/75"
                    />
                  ))}
                </div>
              </div>

              {/* Card 2: Slight tilt left */}
              <div className="w-40 shrink-0 translate-y-1.5 -rotate-3 rounded-2xl border border-white/60 bg-white/95 p-4 shadow-lg lg:w-48">
                <div className="flex items-center justify-between">
                  <span className="font-mono text-base font-semibold text-foreground tabular-nums">
                    {formatRupiah(studio.pricePerHour)}
                  </span>
                  <span className="rounded-full bg-accent px-2 py-0.5 font-mono text-[9px] font-medium text-skybrand">
                    / JAM
                  </span>
                </div>
                <div className="mt-3 space-y-1.5 text-[11px] text-muted-foreground">
                  <div className="flex items-center justify-between">
                    <span>Durasi Maks</span>
                    <span className="font-mono font-medium text-foreground">
                      {studio.maxHoursPerBooking} jam
                    </span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span>Booking Maju</span>
                    <span className="font-mono font-medium text-foreground">
                      {studio.maxDaysAhead} hari
                    </span>
                  </div>
                </div>
              </div>

              {/* Card 3: Center white chart card */}
              <div className="w-44 shrink-0 rounded-2xl border border-white/70 bg-white p-4 shadow-xl lg:w-52">
                <p className="text-xs font-medium leading-snug text-foreground">
                  Jadwal Real-Time
                  <br />
                  <span className="text-muted-foreground">
                    Terintegrasi Penuh
                  </span>
                </p>
                <svg
                  viewBox="0 0 120 44"
                  className="mt-3 h-11 w-full"
                  aria-hidden="true"
                >
                  <defs>
                    <linearGradient id="skyArea" x1="0" y1="0" x2="0" y2="1">
                      <stop offset="0%" stopColor="#4CBDF5" stopOpacity="0.45" />
                      <stop offset="100%" stopColor="#4CBDF5" stopOpacity="0" />
                    </linearGradient>
                  </defs>
                  <path
                    d="M0 36 C 25 32, 35 22, 60 20 C 85 18, 95 8, 120 4 L 120 44 L 0 44 Z"
                    fill="url(#skyArea)"
                  />
                  <path
                    d="M0 36 C 25 32, 35 22, 60 20 C 85 18, 95 8, 120 4"
                    fill="none"
                    stroke="#0564B8"
                    strokeWidth="2.5"
                    strokeLinecap="round"
                  />
                </svg>
              </div>

              {/* Card 4: Carbon black contrast card */}
              <div className="w-44 shrink-0 translate-y-1.5 rotate-3 rounded-2xl border border-white/15 bg-carbon p-4 text-white shadow-xl lg:w-52">
                <div className="flex items-center justify-between">
                  <span className="font-mono text-[10px] uppercase tracking-wider text-white/60">
                    Proteksi
                  </span>
                  <span className="flex size-5 items-center justify-center rounded-full bg-lime text-carbon">
                    <ShieldCheck className="size-3" aria-hidden="true" />
                  </span>
                </div>
                <p className="mt-2.5 text-sm font-medium leading-snug">
                  Proteksi 3 lapis cegah bentrok jadwal &amp; pembayaran aman.
                </p>
              </div>

              {/* Card 5: Translucent cyan glass card */}
              <div className="hidden w-40 shrink-0 translate-y-4 rotate-6 rounded-2xl border border-white/40 bg-white/20 p-4 text-center text-white shadow-lg backdrop-blur-md xl:block">
                <span className="mx-auto flex size-9 items-center justify-center rounded-full bg-white text-skybrand shadow-xs">
                  <Plus className="size-4" aria-hidden="true" />
                </span>
                <p className="mt-2.5 text-xs font-medium">Pembayaran QRIS</p>
                <p className="mt-0.5 font-mono text-[10px] text-white/85">
                  Batas {studio.paymentExpiryMinutes} menit
                </p>
              </div>
            </div>

            {/* Mobile horizontal compact showcase */}
            <div className="grid grid-cols-3 gap-2 md:hidden">
              <div className="rounded-xl bg-white/95 p-3 shadow-md">
                <p className="font-mono text-[10px] uppercase text-muted-foreground">
                  Tarif
                </p>
                <p className="mt-1 font-mono text-xs font-semibold text-foreground tabular-nums">
                  {formatRupiah(studio.pricePerHour)}
                </p>
              </div>
              <div className="rounded-xl bg-carbon p-3 text-white shadow-md">
                <p className="font-mono text-[10px] uppercase text-lime">
                  QRIS
                </p>
                <p className="mt-1 font-mono text-xs font-semibold tabular-nums">
                  {studio.paymentExpiryMinutes} menit
                </p>
              </div>
              <div className="rounded-xl bg-white/95 p-3 shadow-md">
                <p className="font-mono text-[10px] uppercase text-muted-foreground">
                  Durasi
                </p>
                <p className="mt-1 font-mono text-xs font-semibold text-foreground tabular-nums">
                  1–{studio.maxHoursPerBooking} jam
                </p>
              </div>
            </div>

            {/* Bottom trust line over clouds */}
            <div className="mt-6 flex flex-col items-center gap-1.5 text-center">
              <p className="text-xs font-medium text-white drop-shadow-xs">
                {studio.name} · Operasional{' '}
                {formatOperatingHoursWib(studio.openHour, studio.closeHour)}
              </p>
              <div
                className="flex items-center gap-1 text-lime"
                aria-hidden="true"
              >
                {Array.from({ length: 5 }, (_, index) => (
                  <Star key={index} className="size-3.5 fill-current" />
                ))}
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* 2. Clean Monochrome Capability Strip */}
      <section aria-label="Teknologi & integrasi">
        <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-center gap-x-8 gap-y-4 px-4 py-2 text-muted-foreground/75 sm:gap-x-12">
          {CAPABILITY_BADGES.map((item) => {
            const Icon = item.icon
            return (
              <div
                key={item.label}
                className="inline-flex items-center gap-2 text-xs font-medium tracking-tight sm:text-sm"
              >
                <Icon className="size-4 shrink-0" aria-hidden="true" />
                <span>{item.label}</span>
              </div>
            )
          })}
        </div>
      </section>

      {/* 3. About & Asymmetric Bento Grid matching Aeline reference */}
      <section
        id="tentang-studio"
        className="mx-auto max-w-5xl scroll-mt-6 space-y-8 px-2 sm:px-4"
      >
        <div className="space-y-4 text-center">
          <div className="inline-flex items-center gap-2 font-mono text-[11px] font-medium uppercase tracking-[0.14em] text-foreground">
            <span className="size-1.5 rounded-full bg-foreground" />
            <span>Tentang Studio</span>
          </div>

          <h2 className="mx-auto max-w-2xl text-2xl font-medium leading-[1.15] tracking-[-0.03em] text-foreground sm:text-4xl lg:text-[2.65rem]">
            Studio privat dengan sistem
            <br className="hidden sm:inline" /> jadwal{' '}
            <span
              aria-hidden="true"
              className="mx-0.5 inline-flex size-7 items-center justify-center rounded-full bg-skycyan text-white align-middle sm:size-9"
            >
              <Clock className="size-4 sm:size-5" />
            </span>{' '}
            real-time{' '}
            <span className="text-[#8B8F99]">
              dan{' '}
              <span
                aria-hidden="true"
                className="mx-0.5 inline-flex size-7 items-center justify-center rounded-full bg-lime text-carbon align-middle sm:size-9"
              >
                <Lightbulb className="size-4 sm:size-5" />
              </span>{' '}
              konfirmasi otomatis
            </span>
          </h2>
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
          {/* Bento Card 1: Sky Blue Backdrop + Floating White Card */}
          <div className="sky-hero-gradient relative flex min-h-[300px] flex-col justify-between overflow-hidden rounded-[24px] p-4 shadow-xs">
            <img
              src={skyHeroBackdrop}
              alt=""
              aria-hidden="true"
              className="pointer-events-none absolute inset-0 h-full w-full object-cover object-center opacity-85"
            />
            <div className="relative z-10 flex items-center justify-between p-1">
              <div className="inline-flex items-center gap-2 text-white">
                <BrandMark className="size-5 text-white" />
                <span className="text-sm font-medium tracking-tight">
                  {studio.name}
                </span>
              </div>
              <span className="flex size-9 items-center justify-center rounded-full bg-white text-carbon shadow-xs">
                <BarChart2 className="size-4" aria-hidden="true" />
              </span>
            </div>

            <div className="relative z-10 rounded-[18px] bg-white p-5 shadow-sm">
              <p className="font-mono text-2xl font-medium tracking-tight text-foreground tabular-nums sm:text-3xl">
                {String(studio.openHour).padStart(2, '0')}:00–
                {String(studio.closeHour).padStart(2, '0')}:00
              </p>
              <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
                Jam operasional setiap hari dalam zona waktu Asia/Jakarta (WIB)
                hingga {studio.maxDaysAhead} hari ke depan.
              </p>
            </div>
          </div>

          {/* Bento Card 2: Light Gray Soft Card */}
          <div className="flex min-h-[300px] flex-col justify-between rounded-[24px] bg-secondary p-6">
            <div>
              <p className="text-xs font-medium text-muted-foreground">
                Jaminan bebas double-booking
              </p>
              <p className="mt-2 text-4xl font-medium tracking-[-0.03em] text-foreground tabular-nums">
                100%
              </p>
            </div>

            <div className="space-y-4 pt-6">
              <div className="flex items-center -space-x-2" aria-hidden="true">
                <span className="flex size-9 items-center justify-center rounded-full border-2 border-secondary bg-skybrand font-mono text-[10px] font-semibold text-white">
                  DB
                </span>
                <span className="flex size-9 items-center justify-center rounded-full border-2 border-secondary bg-carbon font-mono text-[10px] font-semibold text-lime">
                  QR
                </span>
                <span className="flex size-9 items-center justify-center rounded-full border-2 border-secondary bg-lime font-mono text-[10px] font-semibold text-carbon">
                  WA
                </span>
                <span className="flex size-9 items-center justify-center rounded-full border-2 border-secondary bg-white font-mono text-[10px] font-semibold text-foreground">
                  EM
                </span>
              </div>

              <p className="text-xs leading-relaxed text-muted-foreground sm:text-sm">
                &ldquo;Pilih tanggal, kunci slot, lalu bayar via QRIS. Notifikasi
                konfirmasi dan pengingat H-1 serta 2 jam terkirim otomatis.&rdquo;
              </p>
            </div>
          </div>

          {/* Bento Card 3: Stacked Acid-Lime + Pitch-Black Card */}
          <div className="flex min-h-[300px] flex-col gap-4">
            <div className="flex flex-1 flex-col justify-between rounded-[24px] bg-lime p-6 text-carbon">
              <div>
                <p className="text-xs font-medium text-carbon/75">
                  Tarif flat per jam
                </p>
                <p className="mt-2 font-mono text-3xl font-semibold tracking-tight tabular-nums sm:text-4xl">
                  {formatRupiah(studio.pricePerHour)}
                </p>
              </div>
              <p className="mt-4 text-xs leading-relaxed text-carbon/85">
                Bayar penuh tanpa biaya tersembunyi untuk durasi 1–
                {studio.maxHoursPerBooking} jam berurutan.
              </p>
            </div>

            <div className="flex items-center justify-between rounded-[20px] bg-carbon px-6 py-5 text-white">
              <span className="text-xs font-medium text-white/75">
                Batas bayar QRIS
              </span>
              <span className="font-mono text-2xl font-medium tracking-tight text-white tabular-nums">
                {studio.paymentExpiryMinutes} mnt
              </span>
            </div>
          </div>
        </div>
      </section>

      {/* 4. Interactive Booking Desk */}
      <section
        id="booking-desk"
        className="mx-auto max-w-6xl scroll-mt-6 space-y-6 px-2 sm:px-4"
      >
        <div className="space-y-3 text-center">
          <div className="inline-flex items-center gap-2 font-mono text-[11px] font-medium uppercase tracking-[0.14em] text-foreground">
            <span className="size-1.5 rounded-full bg-skybrand" />
            <span>Reservasi Online</span>
          </div>

          <h2 className="text-2xl font-medium tracking-[-0.03em] text-foreground sm:text-4xl">
            Pilih tanggal &amp;{' '}
            <span className="text-[#8B8F99]">jam sesi studio</span>
          </h2>
        </div>

        <div className="flex justify-center">
          <StepProgress activeStep={1} className="w-auto" />
        </div>

        {slotTakenMessage ? (
          <Alert variant="destructive" className="rounded-2xl">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Jam tidak lagi tersedia</AlertTitle>
            <AlertDescription>{slotTakenMessage}</AlertDescription>
          </Alert>
        ) : null}

        <div className="grid grid-cols-1 gap-6 lg:grid-cols-[1fr_360px] lg:items-start xl:grid-cols-[1fr_390px]">
          {/* Left Panel: Date, Duration & Hourly Grid */}
          <div className="min-w-0 overflow-hidden rounded-[24px] border border-border bg-secondary/55">
            <div className="grid grid-cols-1 lg:grid-cols-[310px_1fr] lg:divide-x lg:divide-border">
              {/* Date column */}
              <div className="space-y-4 p-4 sm:p-6">
                <div className="space-y-1">
                  <Label htmlFor="booking-date-trigger">Tanggal booking</Label>
                  <p className="text-xs text-muted-foreground">
                    {formatDateWib(selectedDate)}
                  </p>
                </div>

                {quickDates.length > 0 ? (
                  <div className="grid grid-cols-3 gap-1.5">
                    {quickDates.map((item) => {
                      const isCurrent = selectedDate === item.dateStr
                      return (
                        <Button
                          key={item.dateStr}
                          type="button"
                          variant={isCurrent ? 'default' : 'outline'}
                          aria-pressed={isCurrent}
                          onClick={() => applyDateSelection(item.dateStr)}
                          className={cn(
                            'h-auto min-h-11 flex-col gap-0.5 rounded-xl px-1.5 py-2 text-center',
                            isCurrent
                              ? 'border-carbon bg-carbon text-white hover:bg-carbon/90'
                              : 'bg-white hover:border-skybrand hover:bg-accent/55',
                          )}
                        >
                          <span className="text-xs font-medium">
                            {item.label}
                          </span>
                          <span
                            className={cn(
                              'font-mono text-[10px] tabular-nums',
                              isCurrent ? 'text-lime' : 'text-muted-foreground',
                            )}
                          >
                            {item.shortDate}
                          </span>
                        </Button>
                      )
                    })}
                  </div>
                ) : null}

                <div className="lg:hidden">
                  <Popover
                    open={isCalendarOpen}
                    onOpenChange={setIsCalendarOpen}
                  >
                    <PopoverTrigger asChild>
                      <Button
                        id="booking-date-trigger"
                        type="button"
                        variant="outline"
                        className="h-11 w-full justify-between gap-2 rounded-xl bg-white px-3.5 text-left font-normal"
                      >
                        <span className="inline-flex min-w-0 items-center gap-2">
                          <CalendarIcon
                            className="size-4 shrink-0 text-skybrand"
                            aria-hidden="true"
                          />
                          <span className="truncate font-medium text-foreground">
                            {formatDateWib(selectedDate)}
                          </span>
                        </span>
                        <span className="shrink-0 font-mono text-[11px] font-medium uppercase tracking-wider text-skybrand">
                          Kalender
                        </span>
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

                <div className="hidden rounded-2xl border border-border bg-white p-3 lg:block">
                  <Calendar
                    mode="single"
                    selected={selectedCalendarDate}
                    onSelect={handleDateSelect}
                    disabled={disabledDays}
                    startMonth={minCalendarDate}
                    endMonth={maxCalendarDate}
                    locale={idLocale}
                    className="w-full p-0 [--cell-size:--spacing(9)]"
                  />
                </div>
              </div>

              {/* Duration & Slots column */}
              <div className="divide-y divide-border border-t border-border lg:border-t-0">
                <div className="space-y-3 p-4 sm:p-6">
                  <div className="flex items-baseline justify-between gap-2">
                    <Label>Durasi sewa</Label>
                    <span className="font-mono text-xs text-muted-foreground tabular-nums">
                      {formatRupiah(studio.pricePerHour)}/jam
                    </span>
                  </div>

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
                          className={cn(
                            'h-auto min-h-12 flex-col gap-0.5 rounded-xl px-2.5 py-2 tabular-nums',
                            isActive
                              ? 'border-carbon bg-carbon text-white hover:bg-carbon/90'
                              : 'bg-white hover:border-skybrand hover:bg-accent/55',
                          )}
                        >
                          <span className="text-sm font-medium">
                            {hours} jam
                          </span>
                          <span
                            className={cn(
                              'font-mono text-[11px]',
                              isActive ? 'text-lime' : 'text-muted-foreground',
                            )}
                          >
                            {formatRupiah(studio.pricePerHour * hours)}
                          </span>
                        </Button>
                      )
                    })}
                  </div>
                </div>

                <div className="p-4 sm:p-6">
                  {availabilityQuery.isPending ? (
                    <SlotGridSkeleton />
                  ) : availabilityQuery.isError ? (
                    <Alert variant="destructive" className="rounded-2xl">
                      <AlertCircle aria-hidden="true" />
                      <AlertTitle>Gagal memuat jadwal</AlertTitle>
                      <AlertDescription className="space-y-3">
                        <p>{getErrorMessage(availabilityQuery.error)}</p>
                        <Button
                          type="button"
                          variant="outline"
                          disabled={availabilityQuery.isFetching}
                          className="h-11 rounded-full"
                          onClick={() => void availabilityQuery.refetch()}
                        >
                          {availabilityQuery.isFetching ? (
                            <Loader2
                              className="size-4 animate-spin"
                              aria-hidden="true"
                            />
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
                </div>
              </div>
            </div>
          </div>

          {/* Right Panel: Carbon Black Checkout Summary Card */}
          <aside className="lg:sticky lg:top-6">
            <div className="rounded-[24px] bg-carbon p-6 text-white shadow-lg">
              <div className="flex items-start justify-between gap-3">
                <div className="space-y-1">
                  <p className="font-mono text-[10px] uppercase tracking-[0.14em] text-lime">
                    Ringkasan Sesi
                  </p>
                  <h3 className="text-xl font-medium tracking-[-0.02em]">
                    {studio.name}
                  </h3>
                </div>
                <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-white/10 text-lime">
                  <Sparkles className="size-4" aria-hidden="true" />
                </span>
              </div>

              <div className="my-5 space-y-3 border-y border-white/15 py-4 text-sm">
                <div className="flex items-baseline justify-between gap-3">
                  <span className="text-white/65">Tanggal</span>
                  <span className="text-right font-medium">
                    {formatDateSummaryWib(summaryStartAt ?? selectedDate)}
                  </span>
                </div>

                <div className="flex items-baseline justify-between gap-3">
                  <span className="text-white/65">Jam sesi</span>
                  <span className="text-right font-mono text-xs font-medium text-lime tabular-nums sm:text-sm">
                    {summaryStartAt && summaryEndAt ? (
                      formatTimeRangeWib(summaryStartAt, summaryEndAt)
                    ) : (
                      <span className="font-sans font-normal text-white/50">
                        Belum dipilih
                      </span>
                    )}
                  </span>
                </div>

                <div className="flex items-baseline justify-between gap-3">
                  <span className="text-white/65">Durasi</span>
                  <span className="font-medium tabular-nums">
                    {summaryDuration} jam
                  </span>
                </div>

                <div className="flex items-baseline justify-between gap-3">
                  <span className="text-white/65">Tarif</span>
                  <span className="font-mono text-xs font-medium text-white/85 tabular-nums sm:text-sm">
                    {formatRupiah(studio.pricePerHour)} × {summaryDuration}
                  </span>
                </div>
              </div>

              <div className="flex items-baseline justify-between gap-3">
                <span className="text-sm text-white/75">Total bayar</span>
                <span className="font-mono text-2xl font-semibold text-lime tabular-nums">
                  {summaryStartAt ? formatRupiah(summaryAmount) : '—'}
                </span>
              </div>

              <p className="mt-4 text-xs leading-relaxed text-white/65">
                Slot ditahan {studio.paymentExpiryMinutes} menit saat QRIS
                dibuat. Konfirmasi &amp; pengingat otomatis ke WhatsApp dan email.
              </p>

              <div className="mt-6 space-y-2.5">
                <LimePillButton
                  type="button"
                  size="lg"
                  disabled={
                    !selectedRange ||
                    availabilityQuery.isPending ||
                    availabilityQuery.isError
                  }
                  onClick={handleProceedToDetails}
                  className="w-full justify-between"
                >
                  <span>
                    {selectedRange
                      ? `Lanjut (${formatTimeWib(selectedRange.startSlot.startAt)}–${formatTimeWib(selectedRange.endSlot.endAt)})`
                      : 'Lanjut Isi Data'}
                  </span>
                </LimePillButton>

                {!selectedRange ? (
                  <p className="text-center text-xs text-white/55">
                    Pilih jam mulai yang tersedia untuk melanjutkan.
                  </p>
                ) : null}
              </div>
            </div>
          </aside>
        </div>
      </section>
    </div>
  )
}
