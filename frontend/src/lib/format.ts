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

const timeFormatterWib = new Intl.DateTimeFormat('id-ID', {
  hour: '2-digit',
  minute: '2-digit',
  hourCycle: 'h23',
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

/** Format date in WIB long Indonesian format, e.g. `Rabu, 10 Desember 2026`. */
export function formatDateWib(value: Date | string): string {
  const date = toDate(value)
  if (Number.isNaN(date.getTime())) {
    return '-'
  }
  return dateFormatterWib.format(date)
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
