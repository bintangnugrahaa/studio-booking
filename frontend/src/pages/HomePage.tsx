import { Link } from 'react-router-dom'
import { Calendar } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'

export default function HomePage() {
  return (
    <main className="mx-auto max-w-lg px-4 py-8 md:px-6">
      <Card className="shadow-sm">
        <CardHeader>
          <div className="flex items-center gap-2 text-primary">
            <Calendar className="size-5" />
            <span className="text-sm font-medium">Studio Booking</span>
          </div>
          <CardTitle className="text-2xl font-semibold tracking-tight md:text-3xl">
            Jadwal Studio
          </CardTitle>
          <CardDescription>
            Halaman utama pemesanan studio sedang disiapkan.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <p className="text-sm text-muted-foreground">
            Pilih tanggal dan jam booking akan tersedia pada tahap berikutnya.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button asChild variant="outline">
              <Link to="/admin">Halaman Admin</Link>
            </Button>
          </div>
        </CardContent>
      </Card>
    </main>
  )
}
