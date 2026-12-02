import type { ComponentType } from 'react'
import { CheckCircle2, Clock, TimerOff, XCircle } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { cn } from '@/lib/utils'
import type { BookingStatus } from '@/types/api'

interface StatusBadgeConfig {
  label: string
  className: string
  icon: ComponentType<{ className?: string }>
}

const STATUS_BADGE_MAP: Record<BookingStatus, StatusBadgeConfig> = {
  pending_payment: {
    label: 'Menunggu pembayaran',
    className: 'border-amber-300/70 bg-amber-50 text-amber-800',
    icon: Clock,
  },
  confirmed: {
    label: 'Terkonfirmasi',
    className: 'border-lime bg-lime text-carbon',
    icon: CheckCircle2,
  },
  expired: {
    label: 'Kedaluwarsa',
    className: 'border-border bg-secondary text-muted-foreground',
    icon: TimerOff,
  },
  cancelled: {
    label: 'Dibatalkan',
    className: 'border-destructive/25 bg-destructive/10 text-destructive',
    icon: XCircle,
  },
}

interface StatusBadgeProps {
  status: BookingStatus
  className?: string
}

export default function StatusBadge({ status, className }: StatusBadgeProps) {
  const config = STATUS_BADGE_MAP[status]
  const Icon = config.icon

  return (
    <Badge
      variant="outline"
      className={cn(
        'h-auto gap-1.5 rounded-full px-3 py-1 font-mono text-[11px] font-medium uppercase tracking-[0.06em] whitespace-nowrap',
        config.className,
        className,
      )}
    >
      <Icon className="size-3.5 shrink-0" aria-hidden="true" />
      <span>{config.label}</span>
    </Badge>
  )
}
