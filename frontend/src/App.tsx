import { Route, Routes } from 'react-router-dom'
import AdminLayout from '@/components/AdminLayout'
import Layout from '@/components/Layout'
import HomePage from '@/pages/HomePage'
import BookingStatusPage from '@/pages/BookingStatusPage'
import NotFoundPage from '@/pages/NotFoundPage'
import AdminLoginPage from '@/pages/admin/AdminLoginPage'
import AdminBookingsPage from '@/pages/admin/AdminBookingsPage'
import AdminBlocksPage from '@/pages/admin/AdminBlocksPage'

export default function App() {
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route path="/" element={<HomePage />} />
        <Route path="/booking/:code" element={<BookingStatusPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Route>
      <Route path="/admin" element={<AdminLoginPage />} />
      <Route element={<AdminLayout />}>
        <Route path="/admin/bookings" element={<AdminBookingsPage />} />
        <Route path="/admin/blocks" element={<AdminBlocksPage />} />
      </Route>
    </Routes>
  )
}
