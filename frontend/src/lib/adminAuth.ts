const ADMIN_TOKEN_STORAGE_KEY = 'studio_booking_admin_token'

const listeners = new Set<() => void>()
let authNotice: string | null = null

function emitChange(): void {
  for (const listener of listeners) {
    listener()
  }
}

/** Read the current admin token from `sessionStorage` (never `localStorage`). */
export function getAdminToken(): string | null {
  try {
    const raw = window.sessionStorage.getItem(ADMIN_TOKEN_STORAGE_KEY)
    const trimmed = raw?.trim()
    return trimmed ? trimmed : null
  } catch {
    return null
  }
}

/** Persist the validated admin token in `sessionStorage`. */
export function setAdminToken(token: string): void {
  const trimmed = token.trim()
  if (!trimmed) {
    clearAdminToken()
    return
  }
  authNotice = null
  window.sessionStorage.setItem(ADMIN_TOKEN_STORAGE_KEY, trimmed)
  emitChange()
}

/** Remove the admin token from `sessionStorage`, optionally recording a notice for `/admin`. */
export function clearAdminToken(notice?: string): void {
  authNotice = notice ?? null
  try {
    window.sessionStorage.removeItem(ADMIN_TOKEN_STORAGE_KEY)
  } finally {
    emitChange()
  }
}

/** Read and clear the pending admin auth notice (if any). */
export function consumeAdminAuthNotice(): string | null {
  const current = authNotice
  authNotice = null
  return current
}

/** Subscribe to admin token updates (including cross-call `401` clearing). */
export function subscribeAdminToken(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}
