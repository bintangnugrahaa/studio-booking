import { Link } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'

export default function AdminBookingsPage() {
  return (
    <main className="mx-auto max-w-5xl px-4 py-8 md:px-6">
      <Card className="shadow-sm">
        <CardHeader>
          <CardTitle className="text-2xl font-semibold tracking-tight md:text-3xl">
            Daftar Booking Admin
          </CardTitle>
          <CardDescription>
            Halaman pengelolaan booking admin sedang disiapkan.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Button asChild variant="outline">
            <Link to="/admin">Kembali ke Login Admin</Link>
          </Button>
        </CardContent>
      </Card>
    </main>
  )
}
