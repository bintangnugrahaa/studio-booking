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
    className: 'bg-warning/10 text-warning',
    icon: Clock,
  },
  confirmed: {
    label: 'Terkonfirmasi',
    className: 'bg-success/10 text-success',
    icon: CheckCircle2,
  },
  expired: {
    label: 'Kedaluwarsa',
    className: 'bg-muted text-muted-foreground',
    icon: TimerOff,
  },
  cancelled: {
    label: 'Dibatalkan',
    className: 'bg-destructive/10 text-destructive',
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
        'h-auto gap-1.5 rounded-full border-transparent px-2.5 py-1 text-xs font-medium',
        config.className,
        className,
      )}
    >
      <Icon className="size-3.5" aria-hidden="true" />
      <span>{config.label}</span>
    </Badge>
  )
}
