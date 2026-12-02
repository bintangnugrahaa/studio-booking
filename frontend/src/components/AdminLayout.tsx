import { useEffect } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { ArrowUpRight, LogOut } from 'lucide-react'
import { Link, NavLink, Navigate, Outlet, useNavigate } from 'react-router-dom'
import { toast } from 'sonner'
import BrandMark from '@/components/BrandMark'
import { Button } from '@/components/ui/button'
import { useAdminLogout, useAdminToken } from '@/hooks/useAdminAuth'
import { useStudio } from '@/hooks/useStudio'
import { cn } from '@/lib/utils'

const NAV_ITEMS = [
  { to: '/admin/bookings', label: 'Daftar Booking' },
  { to: '/admin/blocks', label: 'Blokir Jadwal' },
] as const

export default function AdminLayout() {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const token = useAdminToken()
  const logout = useAdminLogout()
  const { data: studio } = useStudio()

  useEffect(() => {
    if (!token) {
      queryClient.removeQueries({ queryKey: ['admin'] })
    }
  }, [token, queryClient])

  if (!token) {
    return <Navigate to="/admin" replace />
  }

  const studioName = studio?.name ?? 'Studio Booking'

  const handleLogout = () => {
    logout()
    toast.success('Kamu telah keluar dari halaman admin.')
    void navigate('/admin', { replace: true })
  }

  return (
    <div className="flex min-h-screen flex-col bg-background text-foreground">
      <div className="mx-auto w-full max-w-[1380px] px-2 pt-2 sm:px-4 sm:pt-4">
        <header className="sky-hero-gradient overflow-hidden rounded-[20px] shadow-xs sm:rounded-[24px]">
          <div className="flex flex-col gap-3 px-4 py-3 sm:px-8 md:h-16 md:flex-row md:items-center md:justify-between md:py-0 lg:px-10">
            <div className="flex items-center justify-between gap-3">
              <Link
                to="/admin/bookings"
                className="inline-flex min-h-11 min-w-0 items-center gap-2.5 rounded-full pr-2 text-white transition-opacity hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80"
              >
                <BrandMark className="size-6 text-white" />
                <span className="truncate text-base font-medium tracking-[-0.02em] sm:text-lg">
                  {studioName}
                </span>
                <span className="rounded-full bg-white/18 px-2.5 py-0.5 font-mono text-[10px] font-medium uppercase tracking-[0.12em] text-white">
                  Admin
                </span>
              </Link>

              <div className="flex items-center gap-1.5 md:hidden">
                <Button
                  asChild
                  variant="ghost"
                  size="icon"
                  className="size-10 rounded-full border border-white/25 bg-white/10 text-white hover:bg-white/20 hover:text-white"
                >
                  <Link to="/" aria-label="Buka halaman booking">
                    <ArrowUpRight className="size-4" aria-hidden="true" />
                  </Link>
                </Button>
                <Button
                  type="button"
                  onClick={handleLogout}
                  className="h-10 rounded-full bg-lime px-3.5 font-mono text-[11px] font-semibold uppercase tracking-[0.1em] text-carbon hover:bg-[#c8f03d]"
                >
                  <LogOut className="size-3.5" aria-hidden="true" />
                  <span>Keluar</span>
                </Button>
              </div>
            </div>

            <div className="flex items-center justify-between gap-4">
              <nav
                aria-label="Navigasi admin"
                className="flex flex-1 items-center gap-1.5 rounded-full bg-white/14 p-1 md:flex-none"
              >
                {NAV_ITEMS.map((item) => (
                  <NavLink
                    key={item.to}
                    to={item.to}
                    className={({ isActive }) =>
                      cn(
                        'inline-flex h-9 flex-1 items-center justify-center rounded-full px-4 font-mono text-[11px] font-medium uppercase tracking-[0.1em] transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/80 md:flex-none',
                        isActive
                          ? 'bg-lime font-semibold text-carbon shadow-xs'
                          : 'text-white/90 hover:bg-white/15 hover:text-white',
                      )
                    }
                  >
                    {item.label}
                  </NavLink>
                ))}
              </nav>

              <div className="hidden items-center gap-2.5 md:flex">
                <Link
                  to="/"
                  className="inline-flex h-9 items-center gap-1.5 rounded-full border border-white/25 bg-white/10 px-4 font-mono text-[11px] font-medium uppercase tracking-[0.1em] text-white transition-colors hover:bg-white/20"
                >
                  <span>Situs</span>
                  <ArrowUpRight className="size-3.5" aria-hidden="true" />
                </Link>

                <Button
                  type="button"
                  onClick={handleLogout}
                  className="h-9 rounded-full bg-carbon px-4 font-mono text-[11px] font-semibold uppercase tracking-[0.1em] text-lime hover:bg-carbon/90"
                >
                  <LogOut className="size-3.5" aria-hidden="true" />
                  <span>Keluar</span>
                </Button>
              </div>
            </div>
          </div>
        </header>
      </div>

      <main className="mx-auto w-full max-w-[1380px] flex-1 px-4 py-6 sm:px-6 sm:py-8">
        <Outlet />
      </main>

      <footer className="mx-auto w-full max-w-[1380px] px-4 pb-8 pt-4 sm:px-6">
        <div className="flex flex-col gap-2 border-t border-border pt-5 text-xs text-muted-foreground sm:flex-row sm:items-center sm:justify-between">
          <span>Admin Console · {studioName}</span>
          <span className="font-mono text-[11px] uppercase tracking-wider">
            Asia/Jakarta (WIB)
          </span>
        </div>
      </footer>
    </div>
  )
}
