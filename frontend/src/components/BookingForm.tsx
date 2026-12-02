import { useState } from 'react'
import { useForm, useWatch } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import { z } from 'zod'
import { AlertCircle, ArrowLeft, Loader2 } from 'lucide-react'
import LimePillButton from '@/components/LimePillButton'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { isApiError } from '@/api/client'
import { useCreateBooking } from '@/hooks/useBooking'
import {
  formatDateSummaryWib,
  formatRupiah,
  formatTimeRangeWib,
} from '@/lib/format'
import type { BookingDetailResponse } from '@/types/api'

function hasControlCharacters(value: string): boolean {
  for (let index = 0; index < value.length; index += 1) {
    const code = value.charCodeAt(index)
    if (code <= 0x1f || code === 0x7f) {
      return true
    }
  }
  return false
}

function validateIndonesianWhatsappPhone(raw: string): string | null {
  const trimmed = raw.trim()
  if (!trimmed) {
    return 'Nomor WhatsApp wajib diisi.'
  }

  const compact = trimmed.replace(/[ -]/g, '')
  let rest: string
  if (compact.startsWith('+62')) {
    rest = compact.slice(3)
  } else if (compact.startsWith('62')) {
    rest = compact.slice(2)
  } else if (compact.startsWith('08')) {
    rest = compact.slice(1)
  } else {
    return 'Nomor WhatsApp harus diawali 08, 62, atau +62.'
  }

  if (!/^\d+$/.test(rest)) {
    return 'Nomor WhatsApp hanya boleh berisi angka.'
  }

  if (!rest.startsWith('8')) {
    return 'Nomor WhatsApp tidak valid; pastikan setelah 62 diawali angka 8.'
  }

  if (rest.length < 9 || rest.length > 13) {
    return 'Panjang nomor WhatsApp harus 10–14 digit (format 08...).'
  }

  return null
}

const bookingFormSchema = z.object({
  customerName: z
    .string()
    .trim()
    .min(1, 'Nama wajib diisi.')
    .min(2, 'Nama minimal 2 karakter.')
    .max(100, 'Nama maksimal 100 karakter.')
    .refine((val) => !hasControlCharacters(val), {
      message: 'Nama tidak boleh mengandung karakter kontrol.',
    }),
  customerPhone: z
    .string()
    .trim()
    .superRefine((val, ctx) => {
      const error = validateIndonesianWhatsappPhone(val)
      if (error) {
        ctx.addIssue({
          code: 'custom',
          message: error,
        })
      }
    }),
  customerEmail: z
    .string()
    .trim()
    .min(1, 'Email wajib diisi.')
    .max(254, 'Email maksimal 254 karakter.')
    .pipe(z.email({ message: 'Format email tidak valid.' })),
  notes: z
    .string()
    .trim()
    .max(500, 'Catatan maksimal 500 karakter.')
    .refine((val) => !hasControlCharacters(val.replace(/[\r\n\t]/g, '')), {
      message: 'Catatan mengandung karakter tidak valid.',
    }),
})

export type BookingFormValues = z.infer<typeof bookingFormSchema>

interface ServerAlertState {
  title: string
  message: string
  suggestReschedule?: boolean
}

interface BookingFormProps {
  startAt: string
  endAt: string
  durationHours: number
  totalAmount: number
  initialValues?: Partial<BookingFormValues>
  onDraftChange?: (values: BookingFormValues) => void
  onBack: (currentValues: BookingFormValues) => void
  onSlotTaken: (currentValues: BookingFormValues) => void
  onSuccess: (response: BookingDetailResponse) => void
}

const SERVER_FIELD_MAP: Record<string, keyof BookingFormValues> = {
  customer_name: 'customerName',
  customer_phone: 'customerPhone',
  customer_email: 'customerEmail',
  notes: 'notes',
}

function extractFieldErrors(
  details: Record<string, unknown> | undefined,
): Record<string, string> {
  if (!details || typeof details.fields !== 'object' || details.fields === null) {
    return {}
  }

  const entries: Record<string, string> = {}
  for (const [key, value] of Object.entries(details.fields)) {
    if (typeof value === 'string' && value.trim().length > 0) {
      entries[key] = value
    }
  }
  return entries
}

export default function BookingForm({
  startAt,
  endAt,
  durationHours,
  totalAmount,
  initialValues,
  onDraftChange,
  onBack,
  onSlotTaken,
  onSuccess,
}: BookingFormProps) {
  const [serverAlert, setServerAlert] = useState<ServerAlertState | null>(null)
  const createBookingMutation = useCreateBooking()

  const {
    control,
    register,
    handleSubmit,
    getValues,
    setError,
    formState: { errors },
  } = useForm<BookingFormValues>({
    resolver: zodResolver(bookingFormSchema),
    defaultValues: {
      customerName: initialValues?.customerName ?? '',
      customerPhone: initialValues?.customerPhone ?? '',
      customerEmail: initialValues?.customerEmail ?? '',
      notes: initialValues?.notes ?? '',
    },
  })

  const notesValue = useWatch({ control, name: 'notes' }) ?? ''
  const notesLength = notesValue.length
  const isSubmitting = createBookingMutation.isPending

  const onSubmit = async (values: BookingFormValues) => {
    setServerAlert(null)
    onDraftChange?.(values)

    try {
      const response = await createBookingMutation.mutateAsync({
        startAt,
        durationHours,
        customerName: values.customerName,
        customerPhone: values.customerPhone,
        customerEmail: values.customerEmail,
        notes: values.notes ? values.notes : undefined,
      })
      onSuccess(response)
    } catch (error) {
      if (!isApiError(error)) {
        setServerAlert({
          title: 'Gagal membuat booking',
          message: 'Terjadi kesalahan. Coba lagi sebentar lagi.',
        })
        return
      }

      if (error.code === 'SLOT_TAKEN') {
        onSlotTaken(values)
        return
      }

      if (error.code === 'VALIDATION_ERROR') {
        const fieldErrors = extractFieldErrors(error.details)
        const unmappedMessages: string[] = []

        for (const [apiField, message] of Object.entries(fieldErrors)) {
          const formField = SERVER_FIELD_MAP[apiField]
          if (formField) {
            setError(formField, { type: 'server', message })
          } else {
            unmappedMessages.push(message)
          }
        }

        if (unmappedMessages.length > 0) {
          setServerAlert({
            title: 'Jadwal perlu diperiksa',
            message: unmappedMessages[0],
            suggestReschedule: true,
          })
        } else if (Object.keys(fieldErrors).length === 0) {
          setServerAlert({
            title: 'Data belum valid',
            message: error.message || 'Periksa kembali data yang kamu isi.',
          })
        }
        return
      }

      if (error.code === 'OUTSIDE_RULES') {
        const detailField =
          typeof error.details?.field === 'string' ? error.details.field : ''
        setServerAlert({
          title: 'Jadwal di luar ketentuan',
          message: error.message,
          suggestReschedule:
            detailField === 'start_at' || detailField === 'duration_hours',
        })
        return
      }

      if (error.code === 'PAYMENT_PROVIDER_ERROR') {
        setServerAlert({
          title: 'Pembayaran QRIS sedang bermasalah',
          message:
            error.message ||
            'Layanan pembayaran sedang bermasalah. Silakan coba lagi sebentar lagi.',
        })
        return
      }

      setServerAlert({
        title: 'Gagal membuat booking',
        message: 'Terjadi kesalahan. Coba lagi sebentar lagi.',
      })
    }
  }

  return (
    <form
      onSubmit={(event) => void handleSubmit(onSubmit)(event)}
      noValidate
      className="space-y-6"
    >
      <div className="rounded-2xl bg-carbon p-4 text-sm text-white lg:hidden">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="min-w-0 space-y-0.5">
            <p className="font-mono text-[10px] uppercase tracking-[0.12em] text-white/65">
              Jadwal dipilih
            </p>
            <p className="font-medium text-white">
              {formatDateSummaryWib(startAt)}
            </p>
            <p className="font-mono text-xs text-white/80 tabular-nums">
              {formatTimeRangeWib(startAt, endAt)} ({durationHours} jam)
            </p>
          </div>
          <span className="rounded-full bg-lime px-3.5 py-1 font-mono text-sm font-semibold text-carbon tabular-nums">
            {formatRupiah(totalAmount)}
          </span>
        </div>
      </div>

      {serverAlert ? (
        <Alert variant="destructive" className="rounded-2xl">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>{serverAlert.title}</AlertTitle>
          <AlertDescription className="space-y-3">
            <p>{serverAlert.message}</p>
            {serverAlert.suggestReschedule ? (
              <Button
                type="button"
                variant="outline"
                disabled={isSubmitting}
                onClick={() => onBack(getValues())}
                className="h-11 rounded-full"
              >
                Pilih ulang jadwal
              </Button>
            ) : null}
          </AlertDescription>
        </Alert>
      ) : null}

      <div className="space-y-4">
        <div className="space-y-2">
          <Label htmlFor="customerName">Nama lengkap</Label>
          <Input
            id="customerName"
            type="text"
            autoComplete="name"
            placeholder="Contoh: Budi Santoso"
            disabled={isSubmitting}
            aria-invalid={Boolean(errors.customerName)}
            aria-describedby={
              errors.customerName ? 'customerName-error' : undefined
            }
            className="h-11 rounded-xl bg-white"
            {...register('customerName')}
          />
          {errors.customerName ? (
            <p
              id="customerName-error"
              role="alert"
              className="text-sm text-destructive"
            >
              {errors.customerName.message}
            </p>
          ) : null}
        </div>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="space-y-2">
            <Label htmlFor="customerPhone">Nomor WhatsApp</Label>
            <Input
              id="customerPhone"
              type="tel"
              inputMode="tel"
              autoComplete="tel"
              placeholder="Contoh: 081234567890"
              disabled={isSubmitting}
              aria-invalid={Boolean(errors.customerPhone)}
              aria-describedby={
                errors.customerPhone
                  ? 'customerPhone-hint customerPhone-error'
                  : 'customerPhone-hint'
              }
              className="h-11 rounded-xl bg-white"
              {...register('customerPhone')}
            />
            <p id="customerPhone-hint" className="text-xs text-muted-foreground">
              Konfirmasi &amp; pengingat WA (awalan 08, 62, atau +62).
            </p>
            {errors.customerPhone ? (
              <p
                id="customerPhone-error"
                role="alert"
                className="text-sm text-destructive"
              >
                {errors.customerPhone.message}
              </p>
            ) : null}
          </div>

          <div className="space-y-2">
            <Label htmlFor="customerEmail">Email</Label>
            <Input
              id="customerEmail"
              type="email"
              inputMode="email"
              autoComplete="email"
              placeholder="Contoh: budi@example.com"
              disabled={isSubmitting}
              aria-invalid={Boolean(errors.customerEmail)}
              aria-describedby={
                errors.customerEmail
                  ? 'customerEmail-hint customerEmail-error'
                  : 'customerEmail-hint'
              }
              className="h-11 rounded-xl bg-white"
              {...register('customerEmail')}
            />
            <p id="customerEmail-hint" className="text-xs text-muted-foreground">
              Salinan detail booking &amp; pengingat dikirim ke email ini.
            </p>
            {errors.customerEmail ? (
              <p
                id="customerEmail-error"
                role="alert"
                className="text-sm text-destructive"
              >
                {errors.customerEmail.message}
              </p>
            ) : null}
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between gap-2">
            <Label htmlFor="notes">Catatan (opsional)</Label>
            <span className="font-mono text-xs text-muted-foreground tabular-nums">
              {notesLength}/500
            </span>
          </div>
          <Textarea
            id="notes"
            rows={3}
            placeholder="Misalnya: bawa 3 orang atau kebutuhan peralatan khusus"
            disabled={isSubmitting}
            aria-invalid={Boolean(errors.notes)}
            aria-describedby={errors.notes ? 'notes-error' : undefined}
            className="rounded-xl bg-white"
            {...register('notes')}
          />
          {errors.notes ? (
            <p
              id="notes-error"
              role="alert"
              className="text-sm text-destructive"
            >
              {errors.notes.message}
            </p>
          ) : null}
        </div>
      </div>

      <div className="flex flex-col-reverse gap-3 pt-2 sm:flex-row sm:items-center sm:justify-between">
        <Button
          type="button"
          variant="outline"
          disabled={isSubmitting}
          onClick={() => onBack(getValues())}
          className="h-11 w-full rounded-full bg-white px-5 sm:w-auto"
        >
          <ArrowLeft className="size-4" aria-hidden="true" />
          <span>Ubah jadwal</span>
        </Button>

        <LimePillButton
          type="submit"
          size="md"
          disabled={isSubmitting}
          showArrowBadge={!isSubmitting}
          className="w-full justify-between sm:w-auto sm:min-w-60"
        >
          {isSubmitting ? (
            <span className="inline-flex items-center gap-2">
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
              <span>Memproses booking...</span>
            </span>
          ) : (
            <span>Booking &amp; Bayar · {formatRupiah(totalAmount)}</span>
          )}
        </LimePillButton>
      </div>
    </form>
  )
}
