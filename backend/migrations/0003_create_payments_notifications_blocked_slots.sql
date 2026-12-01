CREATE TABLE payments (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    booking_id uuid NOT NULL REFERENCES bookings(id) ON DELETE RESTRICT,
    midtrans_order_id text NOT NULL UNIQUE,
    midtrans_transaction_id text,
    gross_amount integer NOT NULL,
    status payment_status NOT NULL DEFAULT 'pending',
    qr_string text,
    qr_url text,
    expires_at timestamptz NOT NULL,
    paid_at timestamptz,
    raw_notification jsonb,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_payments_booking_id ON payments (booking_id);

CREATE TABLE notifications (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    booking_id uuid NOT NULL REFERENCES bookings(id) ON DELETE CASCADE,
    channel notification_channel NOT NULL,
    type notification_type NOT NULL,
    recipient text NOT NULL,
    scheduled_at timestamptz NOT NULL,
    status notification_status NOT NULL DEFAULT 'pending',
    attempts smallint NOT NULL DEFAULT 0,
    last_error text,
    sent_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

-- Prevent duplicate notifications for the same booking, channel, and type.
ALTER TABLE notifications
    ADD CONSTRAINT notifications_unique UNIQUE (booking_id, channel, type);

CREATE INDEX idx_notifications_due ON notifications (status, scheduled_at)
    WHERE status = 'pending';

CREATE TABLE blocked_slots (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    start_at timestamptz NOT NULL,
    end_at timestamptz NOT NULL,
    reason text,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (end_at > start_at)
);

-- Blocked slots must not overlap with each other.
ALTER TABLE blocked_slots ADD CONSTRAINT blocked_slots_no_overlap
    EXCLUDE USING gist (tstzrange(start_at, end_at, '[)') WITH &&);
