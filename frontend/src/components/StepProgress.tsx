import { Check } from 'lucide-react'
import { cn } from '@/lib/utils'

interface StepProgressProps {
  activeStep: 1 | 2 | 3
  isStepThreeComplete?: boolean
  className?: string
}

const STEPS = [
  { id: 1 as const, num: '01', label: 'Pilih Jadwal', shortLabel: 'Jadwal' },
  { id: 2 as const, num: '02', label: 'Data Pemesan', shortLabel: 'Data' },
  { id: 3 as const, num: '03', label: 'Pembayaran QRIS', shortLabel: 'QRIS' },
]

export default function StepProgress({
  activeStep,
  isStepThreeComplete = false,
  className,
}: StepProgressProps) {
  return (
    <nav aria-label="Tahapan pemesanan" className={cn('w-full', className)}>
      <ol className="flex items-center gap-2 overflow-x-auto sm:gap-3">
        {STEPS.map((step) => {
          const isCompleted =
            step.id < activeStep || (step.id === 3 && isStepThreeComplete)
          const isCurrent = step.id === activeStep && !isCompleted

          return (
            <li
              key={step.id}
              aria-current={isCurrent ? 'step' : undefined}
              className={cn(
                'inline-flex shrink-0 items-center gap-2 rounded-full border px-3 py-1.5 text-xs transition-colors sm:px-4 sm:py-2',
                isCurrent &&
                  'border-carbon bg-carbon font-medium text-white',
                isCompleted &&
                  'border-lime bg-lime font-medium text-carbon',
                !isCompleted &&
                  !isCurrent &&
                  'border-border bg-secondary text-muted-foreground',
              )}
            >
              <span
                className={cn(
                  'inline-flex size-5 shrink-0 items-center justify-center rounded-full font-mono text-[10px] font-semibold',
                  isCurrent && 'bg-lime text-carbon',
                  isCompleted && 'bg-carbon text-lime',
                  !isCompleted && !isCurrent && 'bg-white text-muted-foreground',
                )}
              >
                {isCompleted ? (
                  <Check className="size-3" aria-hidden="true" />
                ) : (
                  step.num
                )}
              </span>
              <span className="font-mono text-[11px] uppercase tracking-[0.08em]">
                <span className="sm:hidden">{step.shortLabel}</span>
                <span className="hidden sm:inline">{step.label}</span>
              </span>
            </li>
          )
        })}
      </ol>
    </nav>
  )
}
