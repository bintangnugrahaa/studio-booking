export type ApiErrorCode =
  | 'VALIDATION_ERROR'
  | 'UNAUTHORIZED'
  | 'NOT_FOUND'
  | 'SLOT_TAKEN'
  | 'INVALID_STATE'
  | 'OUTSIDE_RULES'
  | 'PAYMENT_PROVIDER_ERROR'
  | 'INTERNAL_ERROR'
  | 'NETWORK_ERROR'
  | (string & {})

export type ApiErrorDetails = Record<string, unknown>

export interface ApiErrorBody {
  code: ApiErrorCode
  message: string
  details?: ApiErrorDetails
}

export interface ApiErrorEnvelope {
  error: ApiErrorBody
}

export type BookingStatus =
  | 'pending_payment'
  | 'confirmed'
  | 'expired'
  | 'cancelled'

export type PaymentStatus =
  | 'pending'
  | 'settlement'
  | 'expire'
  | 'cancel'
  | 'deny'

export interface StudioInfo {
  name: string
  openHour: number
  closeHour: number
  pricePerHour: number
  maxHoursPerBooking: number
  maxDaysAhead: number
  paymentExpiryMinutes: number
  timezone: string
}

export interface AvailabilitySlot {
  startAt: string
  endAt: string
  available: boolean
}

export interface AvailabilityResponse {
  date: string
  slots: AvailabilitySlot[]
}

export interface CreateBookingInput {
  startAt: string
  durationHours: number
  customerName: string
  customerPhone: string
  customerEmail: string
  notes?: string
}

export interface PublicBooking {
  code: string
  status: BookingStatus
  startAt: string
  endAt: string
  durationHours: number
  totalAmount: number
  customerName: string
  expiresAt: string
}

export interface PublicPayment {
  status: PaymentStatus
  grossAmount: number
  qrUrl: string | null
  qrString: string | null
  expiresAt: string
  paidAt: string | null
}

export interface BookingDetailResponse {
  booking: PublicBooking
  payment: PublicPayment | null
}
