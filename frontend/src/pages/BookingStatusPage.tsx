import { Link, useParams } from 'react-router-dom'
import { Clock } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'

export default function BookingStatusPage() {
  const { code } = useParams<{ code: string }>()

  return (
    <main className="mx-auto max-w-lg px-4 py-8 md:px-6">
      <Card className="shadow-sm">
        <CardHeader>
          <div className="flex items-center gap-2 text-primary">
            <Clock className="size-5" />
            <span className="text-sm font-medium">Status Booking</span>
          </div>
          <CardTitle className="text-2xl font-semibold tracking-tight md:text-3xl">
            Kode Booking: {code ?? '-'}
          </CardTitle>
          <CardDescription>
            Halaman pembayaran QRIS dan status booking sedang disiapkan.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Button asChild variant="outline">
            <Link to="/">Kembali ke Beranda</Link>
          </Button>
        </CardContent>
      </Card>
    </main>
  )
}
