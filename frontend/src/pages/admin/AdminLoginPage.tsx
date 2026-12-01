import { Link } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'

export default function AdminLoginPage() {
  return (
    <main className="mx-auto max-w-lg px-4 py-8 md:px-6">
      <Card className="shadow-sm">
        <CardHeader>
          <CardTitle className="text-2xl font-semibold tracking-tight md:text-3xl">
            Masuk Admin
          </CardTitle>
          <CardDescription>
            Halaman autentikasi admin sedang disiapkan.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-wrap gap-2">
          <Button asChild variant="outline">
            <Link to="/admin/bookings">Daftar Booking</Link>
          </Button>
          <Button asChild variant="outline">
            <Link to="/admin/blocks">Blokir Jadwal</Link>
          </Button>
        </CardContent>
      </Card>
    </main>
  )
}
