import type { AvailabilitySlot } from '@/types/api'

export interface SelectedSlotRange {
  startIndex: number
  endIndex: number
  startSlot: AvailabilitySlot
  endSlot: AvailabilitySlot
}

/** Check whether `durationHours` consecutive available hourly slots can start at `startIndex`. */
export function canStartSlotAt(
  slots: AvailabilitySlot[],
  startIndex: number,
  durationHours: number,
): boolean {
  if (
    durationHours < 1 ||
    startIndex < 0 ||
    startIndex + durationHours > slots.length
  ) {
    return false
  }

  for (let offset = 0; offset < durationHours; offset += 1) {
    const current = slots[startIndex + offset]
    if (!current?.available) {
      return false
    }

    if (offset > 0) {
      const prev = slots[startIndex + offset - 1]
      if (Date.parse(prev.endAt) !== Date.parse(current.startAt)) {
        return false
      }
    }
  }

  return true
}

/** Resolve the currently selected consecutive slot range, or `null` if invalid/unselected. */
export function getSelectedSlotRange(
  slots: AvailabilitySlot[],
  selectedStartAt: string | null,
  durationHours: number,
): SelectedSlotRange | null {
  if (!selectedStartAt) {
    return null
  }

  const startIndex = slots.findIndex((slot) => slot.startAt === selectedStartAt)
  if (!canStartSlotAt(slots, startIndex, durationHours)) {
    return null
  }

  const endIndex = startIndex + durationHours - 1
  return {
    startIndex,
    endIndex,
    startSlot: slots[startIndex],
    endSlot: slots[endIndex],
  }
}

/** Return true if at least one valid consecutive booking range exists for `durationHours`. */
export function hasAnyStartableSlot(
  slots: AvailabilitySlot[],
  durationHours: number,
): boolean {
  for (let index = 0; index < slots.length; index += 1) {
    if (canStartSlotAt(slots, index, durationHours)) {
      return true
    }
  }
  return false
}
