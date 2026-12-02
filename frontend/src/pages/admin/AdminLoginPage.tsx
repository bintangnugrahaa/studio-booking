import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import { z } from 'zod'
import { AlertCircle, ArrowLeft, Calendar, Loader2 } from 'lucide-react'
import { Link, Navigate, useNavigate } from 'react-router-dom'
import { isApiError } from '@/api/client'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
} from '@/components/ui/card'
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
      <header className="border-b border-border bg-card">
        <div className="mx-auto flex h-14 w-full max-w-5xl items-center justify-between px-4 md:px-6">
          <span className="inline-flex items-center gap-2 text-base font-semibold tracking-tight text-foreground">
            <Calendar className="size-5 text-primary" aria-hidden="true" />
            <span>Admin · {studioName}</span>
          </span>
          <Button asChild variant="ghost" className="h-11 rounded-md">
            <Link to="/">
              <ArrowLeft className="size-4" aria-hidden="true" />
              <span>Halaman Booking</span>
            </Link>
          </Button>
        </div>
      </header>

      <main className="mx-auto flex w-full max-w-lg flex-1 items-center px-4 py-8 md:px-6">
        <Card className="w-full rounded-lg shadow-sm">
          <CardHeader className="space-y-1 p-4 md:p-6">
            <h1
              data-slot="card-title"
              className="text-2xl font-semibold tracking-tight md:text-3xl"
            >
              Masuk Admin
            </h1>
            <CardDescription className="text-sm text-muted-foreground">
              Masukkan token admin untuk mengelola booking dan blokir jadwal
              studio.
            </CardDescription>
          </CardHeader>

          <CardContent className="p-4 pt-0 md:p-6 md:pt-0">
            <form
              onSubmit={(event) => void handleSubmit(onSubmit)(event)}
              noValidate
              className="space-y-6"
            >
              {authError ? (
                <Alert variant="destructive">
                  <AlertCircle aria-hidden="true" />
                  <AlertTitle>Gagal masuk</AlertTitle>
                  <AlertDescription>{authError}</AlertDescription>
                </Alert>
              ) : null}

              <div className="space-y-2">
                <Label htmlFor="admin-token">Token admin</Label>
                <Input
                  id="admin-token"
                  type="password"
                  autoComplete="current-password"
                  placeholder="Masukkan ADMIN_TOKEN"
                  disabled={isSubmitting}
                  aria-invalid={Boolean(errors.token)}
                  aria-describedby={
                    errors.token ? 'admin-token-error' : undefined
                  }
                  className="h-11"
                  {...register('token')}
                />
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

              <Button
                type="submit"
                disabled={isSubmitting}
                className="h-11 w-full rounded-md"
              >
                {isSubmitting ? (
                  <>
                    <Loader2
                      className="size-4 animate-spin"
                      aria-hidden="true"
                    />
                    <span>Memeriksa token...</span>
                  </>
                ) : (
                  <span>Masuk</span>
                )}
              </Button>
            </form>
          </CardContent>
        </Card>
      </main>
    </div>
  )
}
