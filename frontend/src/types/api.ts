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

export type NotificationChannel = 'whatsapp' | 'email'

export type NotificationType =
  | 'booking_confirmed'
  | 'reminder_h1'
  | 'reminder_2h'

export type NotificationStatus = 'pending' | 'sent' | 'failed'

export interface AdminBookingsFilter {
  date?: string
  status?: BookingStatus
  page?: number
  perPage?: number
}

export interface AdminBookingListItem {
  id: string
  code: string
  status: BookingStatus
  startAt: string
  endAt: string
  durationHours: number
  totalAmount: number
  customerName: string
  customerPhone: string
  customerEmail: string
  createdAt: string
}

export interface AdminBookingListResponse {
  items: AdminBookingListItem[]
  page: number
  perPage: number
  total: number
}

export interface AdminBookingDetail {
  id: string
  code: string
  status: BookingStatus
  startAt: string
  endAt: string
  durationHours: number
  totalAmount: number
  customerName: string
  customerPhone: string
  customerEmail: string
  notes: string | null
  cancelledAt: string | null
  cancelReason: string | null
  createdAt: string
}

export interface AdminPaymentDetail {
  status: PaymentStatus
  grossAmount: number
  midtransOrderId: string
  paidAt: string | null
}

export interface AdminNotificationItem {
  channel: NotificationChannel
  type: NotificationType
  status: NotificationStatus
  scheduledAt: string
  sentAt: string | null
  attempts: number
}

export interface AdminBookingDetailResponse {
  booking: AdminBookingDetail
  payment: AdminPaymentDetail | null
  notifications: AdminNotificationItem[]
}

export interface CancelBookingInput {
  reason?: string
}

export interface CancelBookingResponse {
  booking: {
    id: string
    status: BookingStatus
    cancelledAt: string
  }
}

export interface BlockedSlotItem {
  id: string
  startAt: string
  endAt: string
  reason: string | null
}

export interface BlockedSlotListResponse {
  items: BlockedSlotItem[]
}

export interface CreateBlockedSlotInput {
  startAt: string
  endAt: string
  reason?: string
}
