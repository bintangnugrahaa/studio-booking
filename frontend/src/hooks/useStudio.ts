import { useQuery } from '@tanstack/react-query'
import { getStudio } from '@/api/studio'

export const STUDIO_QUERY_KEY = ['studio'] as const

/** Load public studio settings and booking rules. */
export function useStudio() {
  return useQuery({
    queryKey: STUDIO_QUERY_KEY,
    queryFn: ({ signal }) => getStudio(signal),
    staleTime: 5 * 60 * 1000,
  })
}
