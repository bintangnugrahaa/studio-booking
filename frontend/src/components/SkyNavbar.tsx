import { Link } from 'react-router-dom'
import BrandMark from '@/components/BrandMark'
import LimePillButton from '@/components/LimePillButton'

interface SkyNavbarProps {
  studioName: string
  isHome?: boolean
}

export default function SkyNavbar({ studioName, isHome = false }: SkyNavbarProps) {
  return (
    <nav
      aria-label="Navigasi utama"
      className="flex h-16 items-center justify-between gap-3 px-4 sm:px-8 lg:px-10"
    >
      <Link
        to="/"
        className="inline-flex min-h-11 min-w-0 items-center gap-2.5 rounded-full pr-2 text-white transition-opacity hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80"
      >
        <BrandMark className="size-6 text-white" />
        <span className="truncate text-base font-medium tracking-[-0.02em] sm:text-lg">
          {studioName}
        </span>
      </Link>

      <div className="hidden items-center gap-7 font-mono text-[11px] font-medium uppercase tracking-[0.14em] text-white/85 md:flex">
        {isHome ? (
          <>
            <a
              href="#tentang-studio"
              className="transition-colors hover:text-white"
            >
              Tentang
            </a>
            <a
              href="#booking-desk"
              className="transition-colors hover:text-white"
            >
              Jadwal
            </a>
          </>
        ) : (
          <Link to="/" className="transition-colors hover:text-white">
            Beranda
          </Link>
        )}
        <Link to="/admin" className="transition-colors hover:text-white">
          Admin
        </Link>
      </div>

      <div className="flex items-center gap-2">
        <Link
          to="/admin"
          className="inline-flex h-9 items-center rounded-full border border-white/25 bg-white/10 px-3 font-mono text-[10px] font-medium uppercase tracking-[0.12em] text-white transition-colors hover:bg-white/20 md:hidden"
        >
          Admin
        </Link>

        {isHome ? (
          <LimePillButton
            href="#booking-desk"
            size="sm"
            showArrowBadge={false}
          >
            Pesan Slot
          </LimePillButton>
        ) : (
          <LimePillButton to="/" size="sm" showArrowBadge={false}>
            Booking Baru
          </LimePillButton>
        )}
      </div>
    </nav>
  )
}
