import type { ReactNode } from 'react'
import { Link, Outlet } from 'react-router-dom'
import { Calendar, Clock } from 'lucide-react'
import { useStudio } from '@/hooks/useStudio'
import { formatOperatingHoursWib } from '@/lib/format'

interface LayoutProps {
  children?: ReactNode
}

export default function Layout({ children }: LayoutProps) {
  const { data: studio } = useStudio()
  const studioName = studio?.name ?? 'Studio Booking'

  return (
    <div className="flex min-h-screen flex-col bg-background text-foreground">
      <header className="border-b border-border bg-card">
        <div className="mx-auto flex h-14 w-full max-w-lg items-center px-4 md:px-6">
          <Link
            to="/"
            className="inline-flex min-h-11 items-center gap-2 rounded-md text-base font-semibold tracking-tight text-foreground transition-colors hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            <Calendar className="size-5 text-primary" aria-hidden="true" />
            <span>{studioName}</span>
          </Link>
        </div>
      </header>

      <main className="mx-auto w-full max-w-lg flex-1 px-4 py-6 md:px-6 md:py-8">
        {children ?? <Outlet />}
      </main>

      <footer className="border-t border-border bg-card">
        <div className="mx-auto flex w-full max-w-lg flex-col gap-1 px-4 py-4 text-xs text-muted-foreground md:px-6">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-medium text-foreground">{studioName}</span>
            {studio ? (
              <span className="inline-flex items-center gap-1 tabular-nums">
                <Clock className="size-3.5" aria-hidden="true" />
                <span>
                  Buka {formatOperatingHoursWib(studio.openHour, studio.closeHour)}
                </span>
              </span>
            ) : null}
          </div>
          <p>
            Butuh bantuan terkait jadwal? Hubungi pengelola studio melalui
            kontak resmi kami.
          </p>
        </div>
      </footer>
    </div>
  )
}
