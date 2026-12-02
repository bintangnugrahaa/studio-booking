import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import { z } from 'zod'
import {
  AlertCircle,
  ArrowLeft,
  Eye,
  EyeOff,
  Loader2,
  ShieldCheck,
} from 'lucide-react'
import { Link, Navigate, useNavigate } from 'react-router-dom'
import skyHeroBackdrop from '@/assets/sky-hero.jpg'
import { isApiError } from '@/api/client'
import BrandMark from '@/components/BrandMark'
import LimePillButton from '@/components/LimePillButton'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { useAdminLogin, useAdminToken } from '@/hooks/useAdminAuth'
import { useStudio } from '@/hooks/useStudio'
import { consumeAdminAuthNotice } from '@/lib/adminAuth'

const adminLoginSchema = z.object({
  token: z.string().trim().min(1, 'Token admin wajib diisi.'),
})

type AdminLoginFormValues = z.infer<typeof adminLoginSchema>

export default function AdminLoginPage() {
  const navigate = useNavigate()
  const existingToken = useAdminToken()
  const loginMutation = useAdminLogin()
  const { data: studio } = useStudio()
  const [showToken, setShowToken] = useState(false)
  const [authError, setAuthError] = useState<string | null>(() =>
    consumeAdminAuthNotice(),
  )

  const {
    register,
    handleSubmit,
    formState: { errors },
  } = useForm<AdminLoginFormValues>({
    resolver: zodResolver(adminLoginSchema),
    defaultValues: {
      token: '',
    },
  })

  if (existingToken) {
    return <Navigate to="/admin/bookings" replace />
  }

  const studioName = studio?.name ?? 'Studio Booking'
  const isSubmitting = loginMutation.isPending

  const onSubmit = async (values: AdminLoginFormValues) => {
    setAuthError(null)
    try {
      await loginMutation.mutateAsync(values.token)
      void navigate('/admin/bookings', { replace: true })
    } catch (error) {
      if (
        isApiError(error) &&
        (error.status === 401 || error.code === 'UNAUTHORIZED')
      ) {
        setAuthError('Token admin salah. Periksa kembali token kamu.')
        return
      }
      setAuthError('Terjadi kesalahan. Coba lagi sebentar lagi.')
    }
  }

  return (
    <div className="flex min-h-screen flex-col bg-background text-foreground">
      <div className="mx-auto w-full max-w-[1380px] px-2 pt-2 sm:px-4 sm:pt-4">
        <header className="sky-hero-gradient overflow-hidden rounded-[20px] shadow-xs sm:rounded-[24px]">
          <div className="flex h-16 items-center justify-between gap-3 px-4 sm:px-8 lg:px-10">
            <Link
              to="/"
              className="inline-flex min-h-11 min-w-0 items-center gap-2.5 rounded-full pr-2 text-white transition-opacity hover:opacity-90"
            >
              <BrandMark className="size-6 text-white" />
              <span className="truncate text-base font-medium tracking-[-0.02em] sm:text-lg">
                {studioName}
              </span>
              <span className="rounded-full bg-white/18 px-2.5 py-0.5 font-mono text-[10px] font-medium uppercase tracking-[0.12em] text-white">
                Admin
              </span>
            </Link>

            <Link
              to="/"
              className="inline-flex h-9 items-center gap-1.5 rounded-full border border-white/25 bg-white/12 px-4 font-mono text-[11px] font-medium uppercase tracking-[0.1em] text-white transition-colors hover:bg-white/20"
            >
              <ArrowLeft className="size-3.5" aria-hidden="true" />
              <span>Halaman Booking</span>
            </Link>
          </div>
        </header>
      </div>

      <main className="mx-auto flex w-full max-w-4xl flex-1 items-center px-4 py-8 sm:px-6">
        <div className="grid w-full grid-cols-1 overflow-hidden rounded-[28px] border border-border bg-secondary/60 shadow-sm md:grid-cols-[0.9fr_1.1fr]">
          {/* Sky-Blue Visual Panel matching reference bento */}
          <div className="sky-hero-gradient relative flex flex-col justify-between overflow-hidden p-6 text-white sm:p-8">
            <img
              src={skyHeroBackdrop}
              alt=""
              aria-hidden="true"
              className="pointer-events-none absolute inset-0 h-full w-full object-cover object-bottom opacity-85"
            />
            <div
              aria-hidden="true"
              className="pointer-events-none absolute inset-0 bg-gradient-to-b from-[#0356A6]/60 via-[#076EC5]/30 to-transparent"
            />

            <div className="relative z-10 flex items-center justify-between">
              <div className="inline-flex items-center gap-2">
                <BrandMark className="size-6 text-white" />
                <span className="font-medium tracking-tight">{studioName}</span>
              </div>
              <span className="flex size-9 items-center justify-center rounded-full bg-lime text-carbon">
                <ShieldCheck className="size-4" aria-hidden="true" />
              </span>
            </div>

            <div className="relative z-10 mt-10 rounded-[20px] bg-white p-5 text-foreground shadow-sm">
              <p className="font-mono text-[10px] uppercase tracking-[0.14em] text-skybrand">
                Control Plane
              </p>
              <p className="mt-1.5 text-lg font-medium leading-snug tracking-[-0.02em]">
                Pantau booking masuk &amp; kelola blokir jadwal studio.
              </p>
              <p className="mt-2 text-xs text-muted-foreground">
                Akses dilindungi oleh Bearer ADMIN_TOKEN per sesi tab browser.
              </p>
            </div>
          </div>

          {/* Login Form Panel */}
          <div className="flex flex-col justify-center p-6 sm:p-8">
            <div className="mb-6 space-y-1.5">
              <div className="inline-flex items-center gap-2 font-mono text-[11px] font-medium uppercase tracking-[0.14em] text-foreground">
                <span className="size-1.5 rounded-full bg-skybrand" />
                <span>Autentikasi Admin</span>
              </div>
              <h1 className="text-2xl font-medium tracking-[-0.03em] text-foreground sm:text-3xl">
                Masuk ke <span className="text-[#8B8F99]">Console</span>
              </h1>
              <p className="text-sm text-muted-foreground">
                Masukkan token admin untuk membuka daftar booking dan pengaturan
                blokir slot.
              </p>
            </div>

            <form
              onSubmit={(event) => void handleSubmit(onSubmit)(event)}
              noValidate
              className="space-y-5"
            >
              {authError ? (
                <Alert variant="destructive" className="rounded-2xl">
                  <AlertCircle aria-hidden="true" />
                  <AlertTitle>Gagal masuk</AlertTitle>
                  <AlertDescription>{authError}</AlertDescription>
                </Alert>
              ) : null}

              <div className="space-y-2">
                <Label htmlFor="admin-token">Token admin</Label>
                <div className="relative">
                  <Input
                    id="admin-token"
                    type={showToken ? 'text' : 'password'}
                    autoComplete="current-password"
                    placeholder="Masukkan ADMIN_TOKEN"
                    disabled={isSubmitting}
                    aria-invalid={Boolean(errors.token)}
                    aria-describedby={
                      errors.token ? 'admin-token-error' : 'admin-token-hint'
                    }
                    className="h-11 rounded-xl bg-white pr-11 font-mono text-sm"
                    {...register('token')}
                  />
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    aria-label={
                      showToken ? 'Sembunyikan token' : 'Tampilkan token'
                    }
                    onClick={() => setShowToken((prev) => !prev)}
                    className="absolute top-1/2 right-1 size-9 -translate-y-1/2 rounded-full text-muted-foreground hover:text-foreground"
                  >
                    {showToken ? (
                      <EyeOff className="size-4" aria-hidden="true" />
                    ) : (
                      <Eye className="size-4" aria-hidden="true" />
                    )}
                  </Button>
                </div>
                <p id="admin-token-hint" className="text-xs text-muted-foreground">
                  Token disimpan hanya selama sesi tab browser ini.
                </p>
                {errors.token ? (
                  <p
                    id="admin-token-error"
                    role="alert"
                    className="text-sm text-destructive"
                  >
                    {errors.token.message}
                  </p>
                ) : null}
              </div>

              <LimePillButton
                type="submit"
                size="md"
                disabled={isSubmitting}
                showArrowBadge={!isSubmitting}
                className="w-full justify-between"
              >
                {isSubmitting ? (
                  <span className="inline-flex items-center gap-2">
                    <Loader2
                      className="size-4 animate-spin"
                      aria-hidden="true"
                    />
                    <span>Memeriksa token...</span>
                  </span>
                ) : (
                  <span>Masuk Console</span>
                )}
              </LimePillButton>
            </form>
          </div>
        </div>
      </main>
    </div>
  )
}
