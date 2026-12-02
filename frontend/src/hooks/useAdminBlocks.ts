import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import {
  createBlockedSlot,
  deleteBlockedSlot,
  getBlockedSlots,
} from '@/api/admin'
import { isApiError } from '@/api/client'
import type { CreateBlockedSlotInput } from '@/types/api'

export const adminBlockedSlotsQueryKey = ['admin', 'blocked-slots'] as const

function shouldRetryAdminQuery(failureCount: number, error: unknown): boolean {
  if (isApiError(error) && (error.status === 401 || error.status === 404)) {
    return false
  }
  return failureCount < 1
}

/** Fetch blocked slots for admin schedule management. */
export function useAdminBlockedSlots() {
  return useQuery({
    queryKey: adminBlockedSlotsQueryKey,
    queryFn: ({ signal }) => getBlockedSlots(signal),
    retry: shouldRetryAdminQuery,
  })
}

/** Create a new blocked slot and refresh blocked-slot & availability caches. */
export function useCreateBlockedSlot() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (input: CreateBlockedSlotInput) => createBlockedSlot(input),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: adminBlockedSlotsQueryKey,
      })
      void queryClient.invalidateQueries({ queryKey: ['availability'] })
    },
  })
}

/** Delete an existing blocked slot and refresh blocked-slot & availability caches. */
export function useDeleteBlockedSlot() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (id: string) => deleteBlockedSlot(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: adminBlockedSlotsQueryKey,
      })
      void queryClient.invalidateQueries({ queryKey: ['availability'] })
    },
  })
}
