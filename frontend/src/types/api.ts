export type ApiErrorCode =
  | 'VALIDATION_ERROR'
  | 'UNAUTHORIZED'
  | 'NOT_FOUND'
  | 'SLOT_TAKEN'
  | 'INVALID_STATE'
  | 'OUTSIDE_RULES'
  | 'PAYMENT_PROVIDER_ERROR'
  | 'INTERNAL_ERROR'
  | 'NETWORK_ERROR'
  | (string & {})

export type ApiErrorDetails = Record<string, unknown>

export interface ApiErrorBody {
  code: ApiErrorCode
  message: string
  details?: ApiErrorDetails
}

export interface ApiErrorEnvelope {
  error: ApiErrorBody
}
