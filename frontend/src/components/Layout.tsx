import type { ReactNode } from 'react'
import { Link, Outlet, useMatch } from 'react-router-dom'
import BrandMark from '@/components/BrandMark'
import SkyNavbar from '@/components/SkyNavbar'
import { useStudio } from '@/hooks/useStudio'
import { formatOperatingHoursWib } from '@/lib/format'

interface LayoutProps {
  children?: ReactNode
}

export default function Layout({ children }: LayoutProps) {
  const isHomeRoute = Boolean(useMatch('/'))
  const { data: studio } = useStudio()
  const studioName = studio?.name ?? 'Studio Booking'

  return (
    <div className="flex min-h-screen flex-col bg-background text-foreground">
      {!isHomeRoute ? (
        <div className="mx-auto w-full max-w-[1380px] px-2 pt-2 sm:px-4 sm:pt-4">
          <header className="sky-hero-gradient overflow-hidden rounded-[20px] shadow-xs sm:rounded-[24px]">
            <SkyNavbar studioName={studioName} />
          </header>
        </div>
      ) : null}

      <main className="mx-auto w-full max-w-[1380px] flex-1 px-2 py-2 sm:px-4 sm:py-4">
        {children ?? <Outlet />}
      </main>

      <footer className="mx-auto mt-8 w-full max-w-[1380px] px-4 pb-8 pt-6 sm:px-6">
        <div className="flex flex-col gap-4 border-t border-border pt-6 text-xs text-muted-foreground sm:flex-row sm:items-center sm:justify-between">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <Link
              to="/"
              className="inline-flex items-center gap-2 font-medium text-foreground transition-colors hover:text-skybrand"
            >
              <BrandMark className="size-5 text-skybrand" />
              <span className="text-sm font-medium tracking-tight">
                {studioName}
              </span>
            </Link>
            {studio ? (
              <span className="rounded-full bg-secondary px-3 py-1 font-mono text-[11px] uppercase tracking-wider text-foreground tabular-nums">
                WIB {formatOperatingHoursWib(studio.openHour, studio.closeHour)}
              </span>
            ) : null}
          </div>

          <div className="flex flex-wrap items-center gap-4">
            <span>Seluruh jadwal dalam zona waktu Asia/Jakarta (WIB).</span>
            <Link
              to="/admin"
              className="font-mono text-[11px] font-medium uppercase tracking-[0.12em] text-foreground underline-offset-4 hover:text-skybrand hover:underline"
            >
              Portal Admin
            </Link>
          </div>
        </div>
      </footer>
    </div>
  )
}
