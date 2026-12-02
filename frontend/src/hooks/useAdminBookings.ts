import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import {
  cancelAdminBooking,
  getAdminBookingDetail,
  getAdminBookings,
} from '@/api/admin'
import { isApiError } from '@/api/client'
import type { AdminBookingsFilter, CancelBookingInput } from '@/types/api'

export function adminBookingsQueryKey(filter: AdminBookingsFilter) {
  return [
    'admin',
    'bookings',
    filter.date ?? null,
    filter.status ?? null,
    filter.page ?? 1,
    filter.perPage ?? 20,
  ] as const
}

export function adminBookingDetailQueryKey(id: string | null) {
  return ['admin', 'booking-detail', id] as const
}

function shouldRetryAdminQuery(failureCount: number, error: unknown): boolean {
  if (isApiError(error) && (error.status === 401 || error.status === 404)) {
    return false
  }
  return failureCount < 1
}

/** Fetch paginated bookings for the admin list view. */
export function useAdminBookings(filter: AdminBookingsFilter) {
  return useQuery({
    queryKey: adminBookingsQueryKey(filter),
    queryFn: ({ signal }) => getAdminBookings(filter, signal),
    retry: shouldRetryAdminQuery,
  })
}

/** Fetch full detail (customer, payment, notifications) for one booking. */
export function useAdminBookingDetail(id: string | null) {
  return useQuery({
    queryKey: adminBookingDetailQueryKey(id),
    queryFn: ({ signal }) => getAdminBookingDetail(id ?? '', signal),
    enabled: Boolean(id),
    retry: shouldRetryAdminQuery,
  })
}

interface CancelBookingMutationVars {
  id: string
  input: CancelBookingInput
}

/** Cancel a `pending_payment` or `confirmed` booking as admin. */
export function useCancelAdminBooking() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: ({ id, input }: CancelBookingMutationVars) =>
      cancelAdminBooking(id, input),
    onSuccess: (_data, variables) => {
      void queryClient.invalidateQueries({ queryKey: ['admin', 'bookings'] })
      void queryClient.invalidateQueries({
        queryKey: adminBookingDetailQueryKey(variables.id),
      })
      void queryClient.invalidateQueries({ queryKey: ['availability'] })
    },
  })
}
