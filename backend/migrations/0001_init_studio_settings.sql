-- Enable GiST support for exclusion constraints on time ranges.
CREATE EXTENSION IF NOT EXISTS btree_gist;

-- Core domain enums matching DATABASE.md.
CREATE TYPE booking_status AS ENUM ('pending_payment', 'confirmed', 'expired', 'cancelled');
CREATE TYPE payment_status AS ENUM ('pending', 'settlement', 'expire', 'cancel', 'deny');
CREATE TYPE notification_channel AS ENUM ('whatsapp', 'email');
CREATE TYPE notification_type AS ENUM ('booking_confirmed', 'reminder_h1', 'reminder_2h');
CREATE TYPE notification_status AS ENUM ('pending', 'sent', 'failed');

-- Single-row studio configuration table.
CREATE TABLE studio_settings (
    id smallint PRIMARY KEY CHECK (id = 1),
    name text NOT NULL,
    open_hour smallint NOT NULL DEFAULT 9 CHECK (open_hour >= 0 AND open_hour <= 23),
    close_hour smallint NOT NULL DEFAULT 21 CHECK (close_hour >= 1 AND close_hour <= 24),
    price_per_hour integer NOT NULL CHECK (price_per_hour > 0),
    max_hours_per_booking smallint NOT NULL DEFAULT 4,
    max_days_ahead smallint NOT NULL DEFAULT 30,
    min_lead_minutes smallint NOT NULL DEFAULT 60,
    payment_expiry_minutes smallint NOT NULL DEFAULT 15,
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (close_hour > open_hour)
);

INSERT INTO studio_settings (
    id,
    name,
    open_hour,
    close_hour,
    price_per_hour,
    max_hours_per_booking,
    max_days_ahead,
    min_lead_minutes,
    payment_expiry_minutes
)
VALUES (1, 'Studio Kami', 9, 21, 100000, 4, 30, 60, 15);
