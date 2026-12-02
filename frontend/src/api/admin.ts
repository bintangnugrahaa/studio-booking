import { ApiError, apiRequest, isApiError, type ApiRequestOptions } from '@/api/client'
import { clearAdminToken, getAdminToken } from '@/lib/adminAuth'
import type {
  AdminBookingDetail,
  AdminBookingDetailResponse,
  AdminBookingListItem,
  AdminBookingListResponse,
  AdminBookingsFilter,
  AdminNotificationItem,
  AdminPaymentDetail,
  BlockedSlotItem,
  BlockedSlotListResponse,
  BookingStatus,
  CancelBookingInput,
  CancelBookingResponse,
  CreateBlockedSlotInput,
  NotificationChannel,
  NotificationStatus,
  NotificationType,
  PaymentStatus,
} from '@/types/api'

interface AdminBookingListItemDto {
  id: string
  code: string
  status: BookingStatus
  start_at: string
  end_at: string
  duration_hours: number
  total_amount: number
  customer_name: string
  customer_phone: string
  customer_email: string
  created_at: string
}

interface AdminBookingListResponseDto {
  items: AdminBookingListItemDto[]
  page: number
  per_page: number
  total: number
}

interface AdminBookingDetailDto {
  id: string
  code: string
  status: BookingStatus
  start_at: string
  end_at: string
  duration_hours: number
  total_amount: number
  customer_name: string
  customer_phone: string
  customer_email: string
  notes: string | null
  cancelled_at: string | null
  cancel_reason: string | null
  created_at: string
}

interface AdminPaymentDetailDto {
  status: PaymentStatus
  gross_amount: number
  midtrans_order_id: string
  paid_at: string | null
}

interface AdminNotificationItemDto {
  channel: NotificationChannel
  type: NotificationType
  status: NotificationStatus
  scheduled_at: string
  sent_at: string | null
  attempts: number
}

interface AdminBookingDetailResponseDto {
  booking: AdminBookingDetailDto
  payment: AdminPaymentDetailDto | null
  notifications: AdminNotificationItemDto[]
}

interface CancelBookingResponseDto {
  booking: {
    id: string
    status: BookingStatus
    cancelled_at: string
  }
}

interface BlockedSlotItemDto {
  id: string
  start_at: string
  end_at: string
  reason: string | null
}

interface BlockedSlotListResponseDto {
  items: BlockedSlotItemDto[]
}

function mapAdminBookingListItem(
  dto: AdminBookingListItemDto,
): AdminBookingListItem {
  return {
    id: dto.id,
    code: dto.code,
    status: dto.status,
    startAt: dto.start_at,
    endAt: dto.end_at,
    durationHours: dto.duration_hours,
    totalAmount: dto.total_amount,
    customerName: dto.customer_name,
    customerPhone: dto.customer_phone,
    customerEmail: dto.customer_email,
    createdAt: dto.created_at,
  }
}

function mapAdminBookingDetail(
  dto: AdminBookingDetailDto,
): AdminBookingDetail {
  return {
    id: dto.id,
    code: dto.code,
    status: dto.status,
    startAt: dto.start_at,
    endAt: dto.end_at,
    durationHours: dto.duration_hours,
    totalAmount: dto.total_amount,
    customerName: dto.customer_name,
    customerPhone: dto.customer_phone,
    customerEmail: dto.customer_email,
    notes: dto.notes,
    cancelledAt: dto.cancelled_at,
    cancelReason: dto.cancel_reason,
    createdAt: dto.created_at,
  }
}

function mapAdminPaymentDetail(
  dto: AdminPaymentDetailDto,
): AdminPaymentDetail {
  return {
    status: dto.status,
    grossAmount: dto.gross_amount,
    midtransOrderId: dto.midtrans_order_id,
    paidAt: dto.paid_at,
  }
}

function mapAdminNotificationItem(
  dto: AdminNotificationItemDto,
): AdminNotificationItem {
  return {
    channel: dto.channel,
    type: dto.type,
    status: dto.status,
    scheduledAt: dto.scheduled_at,
    sentAt: dto.sent_at,
    attempts: dto.attempts,
  }
}

function mapBlockedSlotItem(dto: BlockedSlotItemDto): BlockedSlotItem {
  return {
    id: dto.id,
    startAt: dto.start_at,
    endAt: dto.end_at,
    reason: dto.reason,
  }
}

async function adminRequest<T>(
  path: string,
  options: ApiRequestOptions = {},
): Promise<T> {
  const { token: tokenOverride, ...rest } = options
  const activeToken = tokenOverride?.trim() ?? getAdminToken()

  if (!activeToken) {
    if (!tokenOverride) {
      clearAdminToken()
    }
    throw new ApiError(
      401,
      'UNAUTHORIZED',
      'Sesi admin tidak ditemukan. Silakan masuk kembali.',
    )
  }

  try {
    return await apiRequest<T>(path, {
      ...rest,
      token: activeToken,
    })
  } catch (error) {
    if (
      !tokenOverride &&
      isApiError(error) &&
      (error.status === 401 || error.code === 'UNAUTHORIZED')
    ) {
      clearAdminToken(
        'Token admin tidak valid atau sesi berakhir. Silakan masuk kembali.',
      )
    }
    throw error
  }
}

/** Validate a candidate admin token by calling `GET /api/admin/bookings`. */
export async function validateAdminToken(token: string): Promise<void> {
  await adminRequest<AdminBookingListResponseDto>('/admin/bookings?per_page=1', {
    token,
  })
}

/** Fetch paginated admin booking list (`GET /api/admin/bookings`). */
export async function getAdminBookings(
  filter: AdminBookingsFilter = {},
  signal?: AbortSignal,
): Promise<AdminBookingListResponse> {
  const params = new URLSearchParams()
  if (filter.date) {
    params.set('date', filter.date)
  }
  if (filter.status) {
    params.set('status', filter.status)
  }
  if (filter.page) {
    params.set('page', String(filter.page))
  }
  if (filter.perPage) {
    params.set('per_page', String(filter.perPage))
  }

  const query = params.toString()
  const path = query ? `/admin/bookings?${query}` : '/admin/bookings'
  const dto = await adminRequest<AdminBookingListResponseDto>(path, { signal })

  return {
    items: dto.items.map(mapAdminBookingListItem),
    page: dto.page,
    perPage: dto.per_page,
    total: dto.total,
  }
}

/** Fetch full booking detail, payment, and notification logs (`GET /api/admin/bookings/{id}`). */
export async function getAdminBookingDetail(
  id: string,
  signal?: AbortSignal,
): Promise<AdminBookingDetailResponse> {
  const dto = await adminRequest<AdminBookingDetailResponseDto>(
    `/admin/bookings/${encodeURIComponent(id)}`,
    { signal },
  )

  return {
    booking: mapAdminBookingDetail(dto.booking),
    payment: dto.payment ? mapAdminPaymentDetail(dto.payment) : null,
    notifications: dto.notifications.map(mapAdminNotificationItem),
  }
}

/** Cancel an active booking manually as admin (`POST /api/admin/bookings/{id}/cancel`). */
export async function cancelAdminBooking(
  id: string,
  input: CancelBookingInput = {},
): Promise<CancelBookingResponse> {
  const trimmedReason = input.reason?.trim()
  const dto = await adminRequest<CancelBookingResponseDto>(
    `/admin/bookings/${encodeURIComponent(id)}/cancel`,
    {
      method: 'POST',
      body: trimmedReason ? { reason: trimmedReason } : {},
    },
  )

  return {
    booking: {
      id: dto.booking.id,
      status: dto.booking.status,
      cancelledAt: dto.booking.cancelled_at,
    },
  }
}

/** List blocked slots (`GET /api/admin/blocked-slots`). */
export async function getBlockedSlots(
  signal?: AbortSignal,
): Promise<BlockedSlotListResponse> {
  const dto = await adminRequest<BlockedSlotListResponseDto>(
    '/admin/blocked-slots',
    { signal },
  )

  return {
    items: dto.items.map(mapBlockedSlotItem),
  }
}

/** Create a new blocked slot (`POST /api/admin/blocked-slots`). */
export async function createBlockedSlot(
  input: CreateBlockedSlotInput,
): Promise<BlockedSlotItem> {
  const trimmedReason = input.reason?.trim()
  const dto = await adminRequest<BlockedSlotItemDto>('/admin/blocked-slots', {
    method: 'POST',
    body: {
      start_at: input.startAt,
      end_at: input.endAt,
      ...(trimmedReason ? { reason: trimmedReason } : {}),
    },
  })

  return mapBlockedSlotItem(dto)
}

/** Delete a blocked slot (`DELETE /api/admin/blocked-slots/{id}`). */
export async function deleteBlockedSlot(id: string): Promise<void> {
  await adminRequest<void>(`/admin/blocked-slots/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  })
}
