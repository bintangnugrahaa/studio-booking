import { useQuery } from '@tanstack/react-query'
import { getAvailability } from '@/api/studio'

export function availabilityQueryKey(date: string) {
  return ['availability', date] as const
}

/** Load hourly slot availability for a WIB calendar date (`YYYY-MM-DD`). */
export function useAvailability(date: string | null | undefined) {
  return useQuery({
    queryKey: availabilityQueryKey(date ?? ''),
    queryFn: ({ signal }) => getAvailability(date as string, signal),
    enabled: Boolean(date),
    staleTime: 30 * 1000,
  })
}
