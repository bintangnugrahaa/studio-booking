import { Clock } from 'lucide-react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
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
  const availableCount = slots.filter((slot) => slot.available).length
  const hasAnyAvailableSlot = availableCount > 0
  const hasStartableSlot = hasAnyStartableSlot(slots, durationHours)
  const selectedRange = getSelectedSlotRange(
    slots,
    selectedStartAt,
    durationHours,
  )

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <h3 className="text-sm font-semibold tracking-tight text-foreground sm:text-base">
            Pilih jam mulai (WIB)
          </h3>
          {durationHours > 1 && hasAnyAvailableSlot ? (
            <span className="rounded-full bg-lime px-2.5 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-[0.08em] text-carbon">
              {durationHours} jam berurutan
            </span>
          ) : null}
        </div>

        <span className="font-mono text-xs text-muted-foreground tabular-nums">
          {availableCount}/{slots.length} tersedia
        </span>
      </div>

      {!hasAnyAvailableSlot ? (
        <Alert className="rounded-2xl border-border bg-white">
          <Clock aria-hidden="true" />
          <AlertDescription>
            Tidak ada jam tersedia di tanggal ini. Silakan pilih tanggal lain.
          </AlertDescription>
        </Alert>
      ) : (
        <>
          {!hasStartableSlot ? (
            <Alert className="rounded-2xl border-amber-300 bg-amber-50 text-foreground">
              <Clock className="text-amber-700" aria-hidden="true" />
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
              const endTime = formatTimeWib(slot.endAt)
              const isSelected =
                selectedRange !== null &&
                index >= selectedRange.startIndex &&
                index <= selectedRange.endIndex
              const isRangeStart =
                selectedRange !== null && index === selectedRange.startIndex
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
                    className="relative h-12 flex-col gap-0.5 rounded-xl border border-carbon bg-carbon px-2 text-white tabular-nums hover:bg-carbon/90 sm:h-14"
                  >
                    {isRangeStart ? (
                      <span
                        aria-hidden="true"
                        className="absolute top-1.5 right-1.5 size-2 rounded-full bg-lime"
                      />
                    ) : null}
                    <span className="font-mono text-sm font-semibold text-lime">
                      {startTime}
                    </span>
                    <span className="hidden font-mono text-[10px] text-white/75 sm:block">
                      s/d {endTime}
                    </span>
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
                    className="h-12 flex-col gap-0.5 rounded-xl border-transparent bg-muted px-2 text-muted-foreground/70 line-through tabular-nums sm:h-14"
                  >
                    <span className="font-mono text-sm">{startTime}</span>
                    <span className="hidden text-[10px] no-underline sm:block">
                      Terisi
                    </span>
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
                    className="h-12 flex-col gap-0.5 rounded-xl border-dashed border-border bg-white/50 px-2 text-muted-foreground/75 tabular-nums sm:h-14"
                  >
                    <span className="font-mono text-sm">{startTime}</span>
                    <span className="hidden font-mono text-[10px] sm:block">
                      s/d {endTime}
                    </span>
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
                  className="h-12 flex-col gap-0.5 rounded-xl border-border bg-white px-2 text-foreground tabular-nums transition-all hover:border-skybrand hover:bg-accent/55 sm:h-14"
                >
                  <span className="font-mono text-sm font-semibold">
                    {startTime}
                  </span>
                  <span className="hidden font-mono text-[10px] text-muted-foreground sm:block">
                    s/d {endTime}
                  </span>
                </Button>
              )
            })}
          </div>

          <div
            className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-muted-foreground"
            aria-hidden="true"
          >
            <span className="inline-flex items-center gap-1.5">
              <span className="size-2.5 rounded-full border border-border bg-white" />
              <span>Tersedia</span>
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="size-2.5 rounded-full bg-carbon ring-2 ring-lime" />
              <span>Terpilih</span>
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="size-2.5 rounded-full bg-muted" />
              <span>Tidak tersedia</span>
            </span>
          </div>
        </>
      )}

      {selectedRange ? (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-skybrand/20 bg-white px-4 py-3 text-sm">
          <div className="space-y-0.5">
            <p className="font-mono text-[10px] uppercase tracking-[0.1em] text-skybrand">
              Jadwal terpilih
            </p>
            <p className="font-medium text-foreground tabular-nums">
              {formatDateSummaryWib(selectedRange.startSlot.startAt)} ·{' '}
              <span className="font-mono text-[13px]">
                {formatTimeWib(selectedRange.startSlot.startAt)}–
                {formatTimeWib(selectedRange.endSlot.endAt)}
              </span>{' '}
              WIB ({durationHours} jam)
            </p>
          </div>
          <span className="rounded-full bg-lime px-3 py-1 font-mono text-xs font-semibold text-carbon tabular-nums">
            {formatRupiah(pricePerHour * durationHours)}
          </span>
        </div>
      ) : null}
    </div>
  )
}
