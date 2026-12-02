import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { createBooking, getBookingByCode } from '@/api/bookings'
import { isApiError } from '@/api/client'
import type { BookingDetailResponse, CreateBookingInput } from '@/types/api'

const BOOKING_POLL_INTERVAL_MS = 3000

export function bookingQueryKey(code: string) {
  return ['booking', code] as const
}

/** Create a new booking + QRIS payment and prime the booking status cache. */
export function useCreateBooking() {
  const queryClient = useQueryClient()

  return useMutation<BookingDetailResponse, unknown, CreateBookingInput>({
    mutationFn: (input) => createBooking(input),
    onSuccess: (data) => {
      queryClient.setQueryData(bookingQueryKey(data.booking.code), data)
      void queryClient.invalidateQueries({ queryKey: ['availability'] })
    },
  })
}

/** Fetch public booking status and poll every ~3 seconds while `pending_payment`. */
export function useBooking(code: string | undefined) {
  const normalizedCode = code?.trim() ?? ''

  return useQuery({
    queryKey: bookingQueryKey(normalizedCode),
    queryFn: ({ signal }) => getBookingByCode(normalizedCode, signal),
    enabled: normalizedCode.length > 0,
    retry: (failureCount, error) => {
      if (isApiError(error) && error.status === 404) {
        return false
      }
      return failureCount < 1
    },
    refetchInterval: (query) =>
      query.state.data?.booking.status === 'pending_payment'
        ? BOOKING_POLL_INTERVAL_MS
        : false,
    refetchOnWindowFocus: (query) =>
      query.state.data?.booking.status === 'pending_payment',
  })
}
