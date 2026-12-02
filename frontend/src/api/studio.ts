import { apiRequest } from '@/api/client'
import type {
  AvailabilityResponse,
  AvailabilitySlot,
  StudioInfo,
} from '@/types/api'

interface StudioResponseDto {
  name: string
  open_hour: number
  close_hour: number
  price_per_hour: number
  max_hours_per_booking: number
  max_days_ahead: number
  payment_expiry_minutes: number
  timezone: string
}

interface AvailabilitySlotDto {
  start_at: string
  end_at: string
  available: boolean
}

interface AvailabilityResponseDto {
  date: string
  slots: AvailabilitySlotDto[]
}

function mapStudio(dto: StudioResponseDto): StudioInfo {
  return {
    name: dto.name,
    openHour: dto.open_hour,
    closeHour: dto.close_hour,
    pricePerHour: dto.price_per_hour,
    maxHoursPerBooking: dto.max_hours_per_booking,
    maxDaysAhead: dto.max_days_ahead,
    paymentExpiryMinutes: dto.payment_expiry_minutes,
    timezone: dto.timezone,
  }
}

function mapAvailabilitySlot(dto: AvailabilitySlotDto): AvailabilitySlot {
  return {
    startAt: dto.start_at,
    endAt: dto.end_at,
    available: dto.available,
  }
}

/** Fetch public studio settings and booking rules (`GET /api/studio`). */
export async function getStudio(signal?: AbortSignal): Promise<StudioInfo> {
  const dto = await apiRequest<StudioResponseDto>('/studio', { signal })
  return mapStudio(dto)
}

/** Fetch hourly slot availability for a WIB calendar date `YYYY-MM-DD` (`GET /api/availability`). */
export async function getAvailability(
  date: string,
  signal?: AbortSignal,
): Promise<AvailabilityResponse> {
  const params = new URLSearchParams({ date })
  const dto = await apiRequest<AvailabilityResponseDto>(
    `/availability?${params.toString()}`,
    { signal },
  )
  return {
    date: dto.date,
    slots: dto.slots.map(mapAvailabilitySlot),
  }
}
