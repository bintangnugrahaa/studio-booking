import { cn } from '@/lib/utils'

interface BrandMarkProps {
  className?: string
}

export default function BrandMark({ className }: BrandMarkProps) {
  return (
    <svg
      viewBox="0 0 28 28"
      fill="none"
      aria-hidden="true"
      className={cn('size-6 shrink-0', className)}
    >
      <path
        d="M5.5 18.5L11.2 6.5C11.7 5.5 13.1 5.5 13.6 6.5L16.2 12L19.1 7.6C19.6 6.8 20.8 6.9 21.2 7.8L25 16.8C25.4 17.7 24.7 18.7 23.7 18.7H20.2L17.4 12.6L14.2 18.7H9.6L12.1 13.6L9.1 19.6C8.8 20.2 8.2 20.5 7.5 20.5H6.7C5.7 20.5 5.1 19.4 5.5 18.5Z"
        fill="currentColor"
      />
    </svg>
  )
}
