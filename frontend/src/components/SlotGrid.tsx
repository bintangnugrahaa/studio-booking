import { Clock } from 'lucide-react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { Separator } from '@/components/ui/separator'
import {
  formatDateSummaryWib,
  formatRupiah,
  formatTimeWib,
} from '@/lib/format'
import {
  canStartSlotAt,
  getSelectedSlotRange,
  hasAnyStartableSlot,
} from '@/lib/slots'
import type { AvailabilitySlot } from '@/types/api'

interface SlotGridProps {
  slots: AvailabilitySlot[]
  durationHours: number
  pricePerHour: number
  selectedStartAt: string | null
  onSelectStartAt: (startAt: string) => void
}

export default function SlotGrid({
  slots,
  durationHours,
  pricePerHour,
  selectedStartAt,
  onSelectStartAt,
}: SlotGridProps) {
  const hasAnyAvailableSlot = slots.some((slot) => slot.available)
  const hasStartableSlot = hasAnyStartableSlot(slots, durationHours)
  const selectedRange = getSelectedSlotRange(
    slots,
    selectedStartAt,
    durationHours,
  )

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between gap-2">
        <Label>Pilih jam mulai (WIB)</Label>
        {durationHours > 1 && hasAnyAvailableSlot ? (
          <span className="text-xs text-muted-foreground">
            {durationHours} jam berurutan
          </span>
        ) : null}
      </div>

      {!hasAnyAvailableSlot ? (
        <Alert>
          <Clock aria-hidden="true" />
          <AlertDescription>
            Tidak ada jam tersedia di tanggal ini.
          </AlertDescription>
        </Alert>
      ) : (
        <>
          {!hasStartableSlot ? (
            <Alert>
              <Clock aria-hidden="true" />
              <AlertDescription>
                Tidak ada {durationHours} jam berurutan tersedia di tanggal ini.
                Coba kurangi durasi atau pilih tanggal lain.
              </AlertDescription>
            </Alert>
          ) : null}

          <div
            role="group"
            aria-label="Pilihan jam mulai"
            className="grid grid-cols-3 gap-2 sm:grid-cols-4"
          >
            {slots.map((slot, index) => {
              const startTime = formatTimeWib(slot.startAt)
              const isSelected =
                selectedRange !== null &&
                index >= selectedRange.startIndex &&
                index <= selectedRange.endIndex
              const isStartable = canStartSlotAt(slots, index, durationHours)

              if (isSelected) {
                return (
                  <Button
                    key={slot.startAt}
                    type="button"
                    variant="default"
                    aria-pressed={true}
                    aria-label={`Jam ${startTime} WIB terpilih`}
                    onClick={() => {
                      if (isStartable) {
                        onSelectStartAt(slot.startAt)
                      }
                    }}
                    className="h-11 rounded-md bg-primary text-primary-foreground tabular-nums hover:bg-primary/90"
                  >
                    {startTime}
                  </Button>
                )
              }

              if (!slot.available) {
                return (
                  <Button
                    key={slot.startAt}
                    type="button"
                    variant="outline"
                    disabled
                    aria-label={`Jam ${startTime} WIB tidak tersedia`}
                    className="h-11 rounded-md border-transparent bg-muted text-muted-foreground line-through tabular-nums"
                  >
                    {startTime}
                  </Button>
                )
              }

              if (!isStartable) {
                return (
                  <Button
                    key={slot.startAt}
                    type="button"
                    variant="outline"
                    disabled
                    aria-label={`Jam ${startTime} WIB tidak cukup untuk ${durationHours} jam berurutan`}
                    className="h-11 rounded-md border-transparent bg-muted text-muted-foreground tabular-nums"
                  >
                    {startTime}
                  </Button>
                )
              }

              return (
                <Button
                  key={slot.startAt}
                  type="button"
                  variant="outline"
                  aria-pressed={false}
                  aria-label={`Pilih jam ${startTime} WIB`}
                  onClick={() => onSelectStartAt(slot.startAt)}
                  className="h-11 rounded-md tabular-nums hover:bg-accent hover:text-accent-foreground"
                >
                  {startTime}
                </Button>
              )
            })}
          </div>
        </>
      )}

      {selectedRange ? (
        <>
          <Separator />
          <div className="rounded-lg bg-secondary p-3 text-sm">
            <p className="text-xs text-muted-foreground">Ringkasan pilihan</p>
            <p className="mt-1 font-medium text-foreground tabular-nums">
              {formatDateSummaryWib(selectedRange.startSlot.startAt)} ·{' '}
              {formatTimeWib(selectedRange.startSlot.startAt)}–
              {formatTimeWib(selectedRange.endSlot.endAt)} WIB ({durationHours}{' '}
              jam) · {formatRupiah(pricePerHour * durationHours)}
            </p>
          </div>
        </>
      ) : null}
    </div>
  )
}
