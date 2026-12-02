import { useEffect } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { Calendar, LogOut } from 'lucide-react'
import { Link, NavLink, Navigate, Outlet, useNavigate } from 'react-router-dom'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { useAdminLogout, useAdminToken } from '@/hooks/useAdminAuth'
import { useStudio } from '@/hooks/useStudio'
import { cn } from '@/lib/utils'

const NAV_ITEMS = [
  { to: '/admin/bookings', label: 'Booking' },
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
      <header className="border-b border-border bg-card">
        <div className="mx-auto flex w-full max-w-5xl flex-col gap-2 px-4 py-3 md:h-16 md:flex-row md:items-center md:justify-between md:px-6 md:py-0">
          <div className="flex items-center justify-between gap-2">
            <Link
              to="/admin/bookings"
              className="inline-flex min-h-11 items-center gap-2 rounded-md text-base font-semibold tracking-tight text-foreground transition-colors hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <Calendar className="size-5 text-primary" aria-hidden="true" />
              <span>Admin · {studioName}</span>
            </Link>

            <Button
              type="button"
              variant="outline"
              onClick={handleLogout}
              className="h-11 rounded-md md:hidden"
            >
              <LogOut className="size-4" aria-hidden="true" />
              <span>Keluar</span>
            </Button>
          </div>

          <nav
            aria-label="Navigasi admin"
            className="flex items-center gap-2"
          >
            {NAV_ITEMS.map((item) => (
              <NavLink
                key={item.to}
                to={item.to}
                className={({ isActive }) =>
                  cn(
                    'inline-flex h-11 flex-1 items-center justify-center rounded-md px-4 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring md:flex-none',
                    isActive
                      ? 'bg-accent text-accent-foreground'
                      : 'text-muted-foreground hover:bg-secondary hover:text-foreground',
                  )
                }
              >
                {item.label}
              </NavLink>
            ))}

            <Button
              type="button"
              variant="outline"
              onClick={handleLogout}
              className="hidden h-11 rounded-md md:inline-flex"
            >
              <LogOut className="size-4" aria-hidden="true" />
              <span>Keluar</span>
            </Button>
          </nav>
        </div>
      </header>

      <main className="mx-auto w-full max-w-5xl flex-1 px-4 py-6 md:px-6 md:py-8">
        <Outlet />
      </main>
    </div>
  )
}
