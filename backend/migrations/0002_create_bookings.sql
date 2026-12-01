CREATE TABLE bookings (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    code text NOT NULL UNIQUE,
    customer_name text NOT NULL,
    customer_phone text NOT NULL,
    customer_email text NOT NULL,
    notes text,
    start_at timestamptz NOT NULL,
    end_at timestamptz NOT NULL,
    duration_hours smallint NOT NULL,
    total_amount integer NOT NULL,
    status booking_status NOT NULL DEFAULT 'pending_payment',
    expires_at timestamptz NOT NULL,
    cancelled_at timestamptz,
    cancel_reason text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (end_at > start_at)
);

-- Anti double-booking: active bookings must not overlap.
ALTER TABLE bookings ADD CONSTRAINT bookings_no_overlap
    EXCLUDE USING gist (tstzrange(start_at, end_at, '[)') WITH &&)
    WHERE (status IN ('pending_payment', 'confirmed'));

CREATE INDEX idx_bookings_start_at ON bookings (start_at);
CREATE INDEX idx_bookings_status_expires ON bookings (status, expires_at);
