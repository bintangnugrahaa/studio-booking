import { useEffect, useState } from 'react'
import { Check, Copy } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'

interface CopyButtonProps {
  value: string
  label?: string
  successMessage?: string
  ariaLabel?: string
  variant?: 'outline' | 'ghost' | 'secondary'
  size?: 'default' | 'sm' | 'xs'
  className?: string
}

export default function CopyButton({
  value,
  label,
  successMessage = 'Disalin ke clipboard.',
  ariaLabel = 'Salin ke clipboard',
  variant = 'outline',
  size = 'sm',
  className,
}: CopyButtonProps) {
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    if (!copied) {
      return
    }
    const timer = window.setTimeout(() => setCopied(false), 1800)
    return () => window.clearTimeout(timer)
  }, [copied])

  const handleCopy = async () => {
    if (!value) {
      return
    }
    try {
      await navigator.clipboard.writeText(value)
      setCopied(true)
      toast.success(successMessage)
    } catch {
      toast.error('Tidak dapat menyalin teks secara otomatis.')
    }
  }

  return (
    <Button
      type="button"
      variant={variant}
      size={size}
      aria-label={ariaLabel}
      onClick={() => void handleCopy()}
      className={cn('rounded-full font-medium transition-colors', className)}
    >
      {copied ? (
        <Check className="size-3.5 text-success" aria-hidden="true" />
      ) : (
        <Copy className="size-3.5" aria-hidden="true" />
      )}
      {label ? <span>{copied ? 'Tersalin' : label}</span> : null}
    </Button>
  )
}
