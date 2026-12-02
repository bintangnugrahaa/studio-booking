import { Link, useParams } from 'react-router-dom'
import { Clock } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
} from '@/components/ui/card'

export default function BookingStatusPage() {
  const { code } = useParams<{ code: string }>()

  return (
    <Card className="rounded-lg shadow-sm">
      <CardHeader className="space-y-2 p-4 md:p-6">
        <div className="flex items-center gap-2 text-primary">
          <Clock className="size-5" aria-hidden="true" />
          <span className="text-sm font-medium">Status Booking</span>
        </div>
        <h1
          data-slot="card-title"
          className="text-2xl font-semibold tracking-tight md:text-3xl"
        >
          Kode Booking: {code ?? '-'}
        </h1>
        <CardDescription className="text-sm text-muted-foreground">
          Halaman pembayaran QRIS dan status booking sedang disiapkan.
        </CardDescription>
      </CardHeader>
      <CardContent className="p-4 pt-0 md:p-6 md:pt-0">
        <Button
          asChild
          variant="outline"
          className="h-11 w-full rounded-md md:w-auto"
        >
          <Link to="/">Kembali ke Beranda</Link>
        </Button>
      </CardContent>
    </Card>
  )
}
