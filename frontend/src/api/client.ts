import type { ApiErrorCode, ApiErrorDetails, ApiErrorEnvelope } from '@/types/api'

const FALLBACK_ERROR_MESSAGE = 'Terjadi kesalahan. Coba lagi sebentar lagi.'

export class ApiError extends Error {
  readonly status: number
  readonly code: ApiErrorCode
  readonly details?: ApiErrorDetails

  constructor(
    status: number,
    code: ApiErrorCode,
    message: string,
    details?: ApiErrorDetails,
  ) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.code = code
    this.details = details
  }
}

export interface ApiRequestOptions extends Omit<RequestInit, 'body' | 'headers'> {
  body?: unknown
  headers?: HeadersInit
  token?: string
}

function buildApiUrl(path: string): string {
  if (path.startsWith('/api/') || path === '/api') {
    return path
  }
  const normalized = path.startsWith('/') ? path : `/${path}`
  return `/api${normalized}`
}

function isApiErrorEnvelope(value: unknown): value is ApiErrorEnvelope {
  if (typeof value !== 'object' || value === null || !('error' in value)) {
    return false
  }
  const inner = (value as { error: unknown }).error
  return (
    typeof inner === 'object' &&
    inner !== null &&
    'code' in inner &&
    typeof (inner as { code: unknown }).code === 'string' &&
    'message' in inner &&
    typeof (inner as { message: unknown }).message === 'string'
  )
}

export function isApiError(error: unknown): error is ApiError {
  return error instanceof ApiError
}

export async function apiRequest<T>(
  path: string,
  options: ApiRequestOptions = {},
): Promise<T> {
  const { body, headers: customHeaders, token, ...rest } = options
  const headers = new Headers(customHeaders)
  headers.set('Accept', 'application/json')

  if (token) {
    headers.set('Authorization', `Bearer ${token}`)
  }

  let serializedBody: BodyInit | undefined
  if (body !== undefined) {
    headers.set('Content-Type', 'application/json')
    serializedBody = JSON.stringify(body)
  }

  let response: Response
  try {
    response = await fetch(buildApiUrl(path), {
      ...rest,
      headers,
      body: serializedBody,
    })
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') {
      throw error
    }
    throw new ApiError(0, 'NETWORK_ERROR', FALLBACK_ERROR_MESSAGE)
  }

  if (!response.ok) {
    const payload: unknown = await response.json().catch(() => null)
    if (isApiErrorEnvelope(payload)) {
      const { code, message, details } = payload.error
      throw new ApiError(response.status, code, message, details)
    }
    throw new ApiError(response.status, 'INTERNAL_ERROR', FALLBACK_ERROR_MESSAGE)
  }

  if (response.status === 204) {
    return undefined as T
  }

  return (await response.json()) as T
}
