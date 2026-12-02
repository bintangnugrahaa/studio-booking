import { useCallback, useSyncExternalStore } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { validateAdminToken } from '@/api/admin'
import {
  clearAdminToken,
  getAdminToken,
  setAdminToken,
  subscribeAdminToken,
} from '@/lib/adminAuth'

/** Subscribe reactively to the admin token stored in `sessionStorage`. */
export function useAdminToken(): string | null {
  return useSyncExternalStore(subscribeAdminToken, getAdminToken, () => null)
}

/** Validate an admin token against `GET /api/admin/bookings` and store it in `sessionStorage`. */
export function useAdminLogin() {
  const queryClient = useQueryClient()

  return useMutation<void, unknown, string>({
    mutationFn: async (rawToken) => {
      const token = rawToken.trim()
      await validateAdminToken(token)
      setAdminToken(token)
      queryClient.removeQueries({ queryKey: ['admin'] })
    },
  })
}

/** Return a logout handler that clears `sessionStorage` and removes cached admin queries. */
export function useAdminLogout() {
  const queryClient = useQueryClient()

  return useCallback(() => {
    clearAdminToken()
    queryClient.removeQueries({ queryKey: ['admin'] })
  }, [queryClient])
}
