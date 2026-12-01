import { Link } from 'react-router-dom'
import { AlertCircle } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '@/components/ui/card'

export default function NotFoundPage() {
  return (
    <main className="mx-auto max-w-lg px-4 py-8 md:px-6">
      <Card className="shadow-sm">
        <CardHeader>
          <div className="flex items-center gap-2 text-muted-foreground">
            <AlertCircle className="size-5" />
            <span className="text-sm font-medium">404</span>
          </div>
          <CardTitle className="text-2xl font-semibold tracking-tight md:text-3xl">
            Halaman Tidak Ditemukan
          </CardTitle>
          <CardDescription>
            Tautan yang kamu buka tidak tersedia atau sudah dipindahkan.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Button asChild className="h-11 w-full md:w-auto">
            <Link to="/">Kembali ke Beranda</Link>
          </Button>
        </CardContent>
      </Card>
    </main>
  )
}
