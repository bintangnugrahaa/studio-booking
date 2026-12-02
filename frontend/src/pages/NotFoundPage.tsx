import LimePillButton from '@/components/LimePillButton'

export default function NotFoundPage() {
  return (
    <div className="mx-auto max-w-lg px-2 py-8 sm:py-14">
      <section className="space-y-6 rounded-[24px] bg-secondary p-6 sm:p-8">
        <span className="inline-flex items-center gap-2 rounded-full bg-carbon px-3 py-1 font-mono text-[11px] font-medium uppercase tracking-[0.12em] text-lime">
          Error 404
        </span>

        <div className="space-y-2">
          <h1 className="text-3xl font-medium tracking-[-0.03em] text-foreground sm:text-4xl">
            Halaman tidak ditemukan
          </h1>
          <p className="text-sm leading-relaxed text-muted-foreground sm:text-base">
            Tautan atau kode booking yang kamu buka tidak tersedia atau sudah
            dipindahkan.
          </p>
        </div>

        <LimePillButton to="/" size="md">
          Kembali ke Beranda
        </LimePillButton>
      </section>
    </div>
  )
}
