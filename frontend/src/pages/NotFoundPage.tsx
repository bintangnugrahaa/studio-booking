import { Link } from 'react-router-dom'
import { AlertCircle } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
} from '@/components/ui/card'

export default function NotFoundPage() {
  return (
    <Card className="rounded-lg shadow-sm">
      <CardHeader className="space-y-2 p-4 md:p-6">
        <div className="flex items-center gap-2 text-muted-foreground">
          <AlertCircle className="size-5" aria-hidden="true" />
          <span className="text-sm font-medium">404</span>
        </div>
        <h1
          data-slot="card-title"
          className="text-2xl font-semibold tracking-tight md:text-3xl"
        >
          Halaman tidak ditemukan
        </h1>
        <CardDescription className="text-sm text-muted-foreground">
          Tautan yang kamu buka tidak tersedia atau sudah dipindahkan.
        </CardDescription>
      </CardHeader>
      <CardContent className="p-4 pt-0 md:p-6 md:pt-0">
        <Button asChild className="h-11 w-full rounded-md md:w-auto">
          <Link to="/">Kembali ke Beranda</Link>
        </Button>
      </CardContent>
    </Card>
  )
}
