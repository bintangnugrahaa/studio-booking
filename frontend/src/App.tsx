import { Route, Routes } from 'react-router-dom'
import HomePage from '@/pages/HomePage'
import BookingStatusPage from '@/pages/BookingStatusPage'
import NotFoundPage from '@/pages/NotFoundPage'
import AdminLoginPage from '@/pages/admin/AdminLoginPage'
import AdminBookingsPage from '@/pages/admin/AdminBookingsPage'
import AdminBlocksPage from '@/pages/admin/AdminBlocksPage'

export default function App() {
  return (
    <Routes>
      <Route path="/" element={<HomePage />} />
      <Route path="/booking/:code" element={<BookingStatusPage />} />
      <Route path="/admin" element={<AdminLoginPage />} />
      <Route path="/admin/bookings" element={<AdminBookingsPage />} />
      <Route path="/admin/blocks" element={<AdminBlocksPage />} />
      <Route path="*" element={<NotFoundPage />} />
    </Routes>
  )
}
