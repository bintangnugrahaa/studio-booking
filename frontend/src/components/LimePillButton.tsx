import type { ButtonHTMLAttributes, ReactNode } from 'react'
import { ArrowUpRight } from 'lucide-react'
import { Link } from 'react-router-dom'
import { cn } from '@/lib/utils'

interface LimePillBaseProps {
  children: ReactNode
  showArrowBadge?: boolean
  size?: 'sm' | 'md' | 'lg'
  className?: string
}

interface LimePillLinkProps extends LimePillBaseProps {
  to: string
  href?: never
  onClick?: never
}

interface LimePillAnchorProps extends LimePillBaseProps {
  href: string
  to?: never
  onClick?: () => void
}

interface LimePillButtonElementProps
  extends LimePillBaseProps,
    Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children' | 'className'> {
  to?: never
  href?: never
}

type LimePillButtonProps =
  | LimePillLinkProps
  | LimePillAnchorProps
  | LimePillButtonElementProps

export default function LimePillButton(props: LimePillButtonProps) {
  const {
    children,
    showArrowBadge = true,
    size = 'md',
    className,
    ...rest
  } = props

  const sizeClasses = {
    sm: showArrowBadge ? 'h-9 pl-4 pr-1 text-[11px] gap-2.5' : 'h-9 px-4 text-[11px]',
    md: showArrowBadge ? 'h-11 pl-5 pr-1.5 text-[11px] gap-3' : 'h-11 px-5 text-[11px]',
    lg: showArrowBadge ? 'h-12 pl-6 pr-1.5 text-xs gap-3' : 'h-12 px-6 text-xs',
  }[size]

  const badgeSizeClasses = {
    sm: 'size-7',
    md: 'size-8',
    lg: 'size-9',
  }[size]

  const sharedClasses = cn(
    'group inline-flex shrink-0 items-center justify-center rounded-full bg-lime font-mono font-semibold uppercase tracking-[0.12em] text-carbon transition-all hover:bg-[#c8f03d] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-45 whitespace-nowrap cursor-pointer',
    sizeClasses,
    className,
  )

  const content = (
    <>
      <span>{children}</span>
      {showArrowBadge ? (
        <span
          aria-hidden="true"
          className={cn(
            'flex shrink-0 items-center justify-center rounded-full bg-carbon text-lime transition-transform group-hover:translate-x-0.5 group-hover:-translate-y-0.5',
            badgeSizeClasses,
          )}
        >
          <ArrowUpRight className="size-3.5" />
        </span>
      ) : null}
    </>
  )

  if ('to' in props && props.to !== undefined) {
    return (
      <Link to={props.to} className={sharedClasses}>
        {content}
      </Link>
    )
  }

  if ('href' in props && props.href !== undefined) {
    return (
      <a href={props.href} onClick={props.onClick} className={sharedClasses}>
        {content}
      </a>
    )
  }

  const buttonProps = rest as Omit<
    ButtonHTMLAttributes<HTMLButtonElement>,
    'children' | 'className'
  >

  return (
    <button
      type={buttonProps.type ?? 'button'}
      className={sharedClasses}
      {...buttonProps}
    >
      {content}
    </button>
  )
}
