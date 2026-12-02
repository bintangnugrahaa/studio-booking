import { apiRequest } from '@/api/client'
import type {
  BookingDetailResponse,
  BookingStatus,
  CreateBookingInput,
  PaymentStatus,
  PublicBooking,
  PublicPayment,
} from '@/types/api'

interface CreateBookingRequestDto {
  start_at: string
  duration_hours: number
  customer_name: string
  customer_phone: string
  customer_email: string
  notes?: string
}

interface PublicBookingDto {
  code: string
  status: BookingStatus
  start_at: string
  end_at: string
  duration_hours: number
  total_amount: number
  customer_name: string
  expires_at: string
}

interface PublicPaymentDto {
  status: PaymentStatus
  gross_amount: number
  qr_url: string | null
  qr_string: string | null
  expires_at: string
  paid_at: string | null
}

interface BookingDetailResponseDto {
  booking: PublicBookingDto
  payment: PublicPaymentDto | null
}

function mapPublicBooking(dto: PublicBookingDto): PublicBooking {
  return {
    code: dto.code,
    status: dto.status,
    startAt: dto.start_at,
    endAt: dto.end_at,
    durationHours: dto.duration_hours,
    totalAmount: dto.total_amount,
    customerName: dto.customer_name,
    expiresAt: dto.expires_at,
  }
}

function mapPublicPayment(dto: PublicPaymentDto): PublicPayment {
  return {
    status: dto.status,
    grossAmount: dto.gross_amount,
    qrUrl: dto.qr_url,
    qrString: dto.qr_string,
    expiresAt: dto.expires_at,
    paidAt: dto.paid_at,
  }
}

function mapBookingDetail(
  dto: BookingDetailResponseDto,
): BookingDetailResponse {
  return {
    booking: mapPublicBooking(dto.booking),
    payment: dto.payment ? mapPublicPayment(dto.payment) : null,
  }
}

/** Create a new booking and QRIS payment (`POST /api/bookings`). */
export async function createBooking(
  input: CreateBookingInput,
): Promise<BookingDetailResponse> {
  const trimmedNotes = input.notes?.trim()
  const payload: CreateBookingRequestDto = {
    start_at: input.startAt,
    duration_hours: input.durationHours,
    customer_name: input.customerName.trim(),
    customer_phone: input.customerPhone.trim(),
    customer_email: input.customerEmail.trim(),
    ...(trimmedNotes ? { notes: trimmedNotes } : {}),
  }

  const dto = await apiRequest<BookingDetailResponseDto>('/bookings', {
    method: 'POST',
    body: payload,
  })
  return mapBookingDetail(dto)
}

/** Fetch public booking status and payment info by code (`GET /api/bookings/{code}`). */
export async function getBookingByCode(
  code: string,
  signal?: AbortSignal,
): Promise<BookingDetailResponse> {
  const dto = await apiRequest<BookingDetailResponseDto>(
    `/bookings/${encodeURIComponent(code)}`,
    { signal },
  )
  return mapBookingDetail(dto)
}
