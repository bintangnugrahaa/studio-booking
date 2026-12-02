const JAKARTA_TIMEZONE = 'Asia/Jakarta'

const rupiahFormatter = new Intl.NumberFormat('id-ID', {
  style: 'currency',
  currency: 'IDR',
  maximumFractionDigits: 0,
})

const dateFormatterWib = new Intl.DateTimeFormat('id-ID', {
  weekday: 'long',
  day: 'numeric',
  month: 'long',
  year: 'numeric',
  timeZone: JAKARTA_TIMEZONE,
})

const dateSummaryFormatterWib = new Intl.DateTimeFormat('id-ID', {
  weekday: 'long',
  day: 'numeric',
  month: 'short',
  year: 'numeric',
  timeZone: JAKARTA_TIMEZONE,
})

const wibDatePartsFormatter = new Intl.DateTimeFormat('en-US', {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  timeZone: JAKARTA_TIMEZONE,
})

const timeFormatterWib = new Intl.DateTimeFormat('id-ID', {
  hour: '2-digit',
  minute: '2-digit',
  hourCycle: 'h23',
  timeZone: JAKARTA_TIMEZONE,
})

const shortDayMonthFormatterWib = new Intl.DateTimeFormat('id-ID', {
  day: 'numeric',
  month: 'short',
  timeZone: JAKARTA_TIMEZONE,
})

function toDate(value: Date | string): Date {
  if (value instanceof Date) {
    return value
  }
  // Treat bare YYYY-MM-DD strings as midnight in Asia/Jakarta to prevent UTC date shifts.
  if (/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    return new Date(`${value}T00:00:00+07:00`)
  }
  return new Date(value)
}

/** Format integer Rupiah amount, e.g. `Rp200.000`. */
export function formatRupiah(amount: number): string {
  return rupiahFormatter.format(amount)
}

/** Format date in WIB long Indonesian format, e.g. `Kamis, 10 Desember 2026`. */
export function formatDateWib(value: Date | string): string {
  const date = toDate(value)
  if (Number.isNaN(date.getTime())) {
    return '-'
  }
  return dateFormatterWib.format(date)
}

/** Format date in WIB compact Indonesian format, e.g. `Kamis, 10 Des 2026`. */
export function formatDateSummaryWib(value: Date | string): string {
  const date = toDate(value)
  if (Number.isNaN(date.getTime())) {
    return '-'
  }
  return dateSummaryFormatterWib.format(date)
}

/** Format day and short month in WIB, e.g. `10 Des`. */
export function formatShortDateWib(value: Date | string): string {
  const date = toDate(value)
  if (Number.isNaN(date.getTime())) {
    return '-'
  }
  return shortDayMonthFormatterWib.format(date)
}

/** Format date and time in WIB, e.g. `Kamis, 10 Des 2026 · 09:00 WIB`. */
export function formatDateTimeWib(value: Date | string): string {
  const date = toDate(value)
  if (Number.isNaN(date.getTime())) {
    return '-'
  }
  return `${dateSummaryFormatterWib.format(date)} · ${formatTimeWib(date)} WIB`
}

/** Return today's `YYYY-MM-DD` calendar date in Asia/Jakarta (WIB). */
export function getTodayWibDateString(now: Date = new Date()): string {
  const parts = wibDatePartsFormatter.formatToParts(now)
  const year = parts.find((part) => part.type === 'year')?.value ?? '1970'
  const month = parts.find((part) => part.type === 'month')?.value ?? '01'
  const day = parts.find((part) => part.type === 'day')?.value ?? '01'
  return `${year}-${month}-${day}`
}

/** Return the `YYYY-MM-DD` WIB calendar date for any `Date` or ISO timestamp. */
export function getWibDateString(value: Date | string): string {
  if (typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(value)) {
    return value
  }
  const date = toDate(value)
  if (Number.isNaN(date.getTime())) {
    return ''
  }
  return getTodayWibDateString(date)
}

/** Build a whole-hour WIB ISO 8601 timestamp (`hour` 0..24; `24` maps to `00:00` next day). */
export function buildWibHourIso(dateStr: string, hour: number): string {
  if (hour === 24) {
    return `${addDaysToDateString(dateStr, 1)}T00:00:00+07:00`
  }
  return `${dateStr}T${String(hour).padStart(2, '0')}:00:00+07:00`
}

/** Shift a `YYYY-MM-DD` calendar date by `days` without timezone drift. */
export function addDaysToDateString(dateStr: string, days: number): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr)
  if (!match) {
    return dateStr
  }
  const year = Number(match[1])
  const month = Number(match[2])
  const day = Number(match[3])
  const shifted = new Date(Date.UTC(year, month - 1, day + days))
  const nextYear = shifted.getUTCFullYear()
  const nextMonth = String(shifted.getUTCMonth() + 1).padStart(2, '0')
  const nextDay = String(shifted.getUTCDate()).padStart(2, '0')
  return `${nextYear}-${nextMonth}-${nextDay}`
}

/** Convert a `YYYY-MM-DD` date string to a local-noon `Date` for calendar pickers. */
export function dateStringToCalendarDate(dateStr: string): Date | undefined {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr)
  if (!match) {
    return undefined
  }
  const year = Number(match[1])
  const month = Number(match[2])
  const day = Number(match[3])
  return new Date(year, month - 1, day, 12, 0, 0)
}

/** Convert a calendar picker `Date` back to a `YYYY-MM-DD` string using its displayed local Y/M/D. */
export function calendarDateToDateString(date: Date): string {
  const year = date.getFullYear()
  const month = String(date.getMonth() + 1).padStart(2, '0')
  const day = String(date.getDate()).padStart(2, '0')
  return `${year}-${month}-${day}`
}

/** Format whole-hour WIB operating range, e.g. `09:00–21:00 WIB`. */
export function formatOperatingHoursWib(
  openHour: number,
  closeHour: number,
): string {
  const start = `${String(openHour).padStart(2, '0')}:00`
  const end = `${String(closeHour).padStart(2, '0')}:00`
  return `${start}–${end} WIB`
}

/** Format 24-hour time in WIB with colon separator, e.g. `09:00`. */
export function formatTimeWib(value: Date | string): string {
  const date = toDate(value)
  if (Number.isNaN(date.getTime())) {
    return '--:--'
  }
  const parts = timeFormatterWib.formatToParts(date)
  const hour = parts.find((part) => part.type === 'hour')?.value ?? '00'
  const minute = parts.find((part) => part.type === 'minute')?.value ?? '00'
  return `${hour}:${minute}`
}

/** Format time range in WIB, e.g. `09:00–11:00 WIB`. */
export function formatTimeRangeWib(
  start: Date | string,
  end: Date | string,
): string {
  return `${formatTimeWib(start)}–${formatTimeWib(end)} WIB`
}

/** Format WhatsApp phone number (`62...` or `08...`) for display, e.g. `0812-3456-7890`. */
export function formatPhone(phone: string): string {
  const digits = phone.replace(/\D/g, '')
  if (!digits) {
    return phone
  }
  const local = digits.startsWith('62') ? `0${digits.slice(2)}` : digits
  if (local.length <= 4) {
    return local
  }
  if (local.length <= 8) {
    return `${local.slice(0, 4)}-${local.slice(4)}`
  }
  return `${local.slice(0, 4)}-${local.slice(4, 8)}-${local.slice(8)}`
}

/** Format countdown seconds as `mm:ss`, e.g. `14:32`. */
export function formatCountdown(totalSeconds: number): string {
  const clamped = Math.max(0, Math.floor(totalSeconds))
  const minutes = Math.floor(clamped / 60)
  const seconds = clamped % 60
  return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`
}
