# Studio Booking

[![CI](https://github.com/bintangnugrahaa/studio-booking/actions/workflows/ci.yml/badge.svg)](https://github.com/bintangnugrahaa/studio-booking/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-Edition_2024-000000?logo=rust&logoColor=white)
![Axum](https://img.shields.io/badge/Axum-0.8-2563EB)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-17-336791?logo=postgresql&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=000000)
![TypeScript](https://img.shields.io/badge/TypeScript-5.9-3178C6?logo=typescript&logoColor=white)
![Docker](https://img.shields.io/badge/Docker-Compose_v2-2496ED?logo=docker&logoColor=white)

A production-ready, single-studio reservation, instant QRIS checkout, and automated multi-channel notification platform. Engineered as a modular monolith with **Rust (Axum + SQLx)**, **PostgreSQL 17**, and **React 19 (TypeScript + Vite + Tailwind CSS 4)**, designed around strict double-booking invariants, deadlock-free idempotent webhooks, and zero external queue overhead.

[Overview](#overview) · [Architecture](#architecture--concurrency-guarantees) · [Tech Stack](#technology-stack) · [Quickstart](#getting-started) · [Configuration](#environment-configuration) · [Data Model](#data-model--migrations) · [API Reference](#rest-api-reference) · [Security](#security--data-protection) · [CI & Testing](#testing-code-quality--ci) · [Deployment](#deployment--operations)

---

## Overview

Studio Booking enables end-to-end self-service studio reservations without requiring customer accounts or manual admin chat coordination.

### Core Capabilities

| Surface | Capabilities |
|---|---|
| **Customer Flow** (`/`, `/booking/:code`) | Zero-auth booking flow; real-time hourly slot grid in `Asia/Jakarta` (WIB); 1–4 consecutive hour selection; Indonesian WhatsApp (`62...`) & email validation; 15-minute **Midtrans Core API QRIS** checkout with live countdown and 3-second status polling (`pending_payment` → `confirmed` / `expired` / `cancelled`). |
| **Payment & Lifecycle Engine** | Server-to-server Midtrans HTTP webhook verification (`SHA-512`), automatic per-minute expiration of overdue `pending_payment` holds, and compensating slot release if payment initiation fails. |
| **Notification Pipeline** | Transactional scheduling of **WhatsApp (Fonnte)** and **HTML/plain-text Email (Resend)** notifications (`booking_confirmed`, `reminder_h1` at `T-24h`, `reminder_2h` at `T-2h`) with `SKIP LOCKED` batch dispatch and bounded retries (`3×`, 5-minute backoff). |
| **Admin Console** (`/admin`, `/admin/bookings`, `/admin/blocks`) | Token-authenticated control plane (`Bearer ADMIN_TOKEN`) with date/status filtering, full booking/payment/notification inspection, manual cancellations (halting pending reminders), and conflict-checked slot blocking. |

### Default Studio Policy (`studio_settings`)

Seeded automatically on first startup by `0001_init_studio_settings.sql` (`id = 1`):

| Parameter | Default Value | Notes |
|---|---|---|
| Operating Hours | `09:00–21:00 WIB` | Hourly round-hour slots (`09:00` to `20:00` start) |
| Booking Duration | `1–4 hours` | Consecutive hourly blocks within operating hours |
| Rate | `Rp 100.000 / hour` | Stored as integer IDR; total computed exclusively server-side |
| Booking Horizon | `30 days` ahead | Minimum `60 minutes` lead time prior to `start_at` |
| Payment TTL | `15 minutes` | Enforced via `expires_at` and Midtrans `custom_expiry` |
| Timezone | `Asia/Jakarta` (WIB) | Persisted in UTC (`timestamptz`), rendered in WIB (`+07:00`) |

---

## Architecture & Concurrency Guarantees

### System Topology

```mermaid
flowchart LR
    Client["Web Client (React 19 + TypeScript)"] -->|HTTPS / REST JSON| Proxy["Nginx Reverse Proxy (SPA + /api/*)"]
    Proxy -->|/api/*| API["Backend Monolith (Rust + Axum 0.8 + Tokio)"]
    API -->|Compile-Time SQLx| DB[("PostgreSQL 17 — btree_gist + Advisory Locks")]
    Scheduler["In-Process Cron (tokio-cron-scheduler, 1m)"] -->|Pools & Clients| API
    API -->|POST /v2/charge QRIS| Midtrans["Midtrans Core API"]
    Midtrans -->|POST /api/payments/midtrans/notification| Proxy
    API -->|POST /send| Fonnte["Fonnte WhatsApp API"]
    API -->|POST /emails| Resend["Resend Email API"]
```

### Layered Backend Boundaries

The backend enforces strict unidirectional dependencies inside `backend/src/`:

```text
routes (HTTP extraction & status mapping) ──► services (domain rules & transactions) ──► db (SQLx queries)
   │                                            │                                          │
   │                                            └──► integrations (Midtrans, Fonnte, Resend)
   └──► middleware (admin bearer auth)          jobs (1m cron ticks) ──► services
```

- **`routes/`** contains zero SQL or business logic; it parses HTTP inputs and delegates to `services/`.
- **`services/`** owns validation, business rules, transaction boundaries, and external API orchestration.
- **`db/`** encapsulates compile-time checked `sqlx::query!` / `query_as!` queries per table.
- **`integrations/`** wraps raw REST calls over `reqwest` (`rustls-tls`) with no heavy third-party SDKs.

### Correctness & Reliability Invariants

1. **Three-Layer Anti-Double-Booking**:
   - **Availability Projection**: `services::availability` excludes `pending_payment` bookings, `confirmed` bookings, `blocked_slots`, past slots, and slots violating `min_lead_minutes`.
   - **Transaction-Scoped Advisory Lock**: Both `POST /api/bookings` and `POST /api/admin/blocked-slots` acquire `pg_advisory_xact_lock(0x5354_5544_494F_0001)` (`STUDIO_SLOT_LOCK_KEY`) at the start of their database transaction, serializing cross-table overlap checks between `bookings` and `blocked_slots`.
   - **Database GiST Exclusion Constraints**: `bookings_no_overlap` (`EXCLUDE USING gist (tstzrange(start_at, end_at, '[)') WITH &&) WHERE (status IN ('pending_payment', 'confirmed'))`) and `blocked_slots_no_overlap` enforce hard non-overlap invariants at the storage layer; SQLSTATE `23P01` deterministically maps to HTTP `409 SLOT_TAKEN`.

2. **Compensating Rollback on Payment Gateway Failure**:
   - The booking transaction commits before calling Midtrans `POST /v2/charge` so external HTTP latency never holds PostgreSQL row or advisory locks. If Midtrans rejects or fails (or payment row persistence fails), the backend immediately cancels the booking (`cancel_reason = "payment provider error"`) to release the slot and returns `502 PAYMENT_PROVIDER_ERROR`.

3. **Idempotent Webhook Processing & Deadlock-Free Lock Ordering**:
   - Midtrans webhook handlers verify the `SHA-512` `signature_key` in constant time, validate `gross_amount` equality on `settlement`, and lock `bookings` *before* `payments` via `SELECT ... FOR UPDATE` (matching the exact lock order of the `expire_overdue_bookings` job to prevent deadlocks). Duplicate or already-finalized notifications return `200 OK` idempotently.

   ```mermaid
   stateDiagram-v2
       [*] --> pending_payment : POST /api/bookings + QRIS charge
       pending_payment --> confirmed : Webhook settlement — schedules WA & email
       pending_payment --> expired : 1m expiry job or webhook expire
       pending_payment --> cancelled : Admin cancel, webhook cancel/deny, or provider failure
       confirmed --> cancelled : Admin manual cancel — halts pending reminders
   ```

4. **Queue-Free Transactional Notifications**:
   - Confirming a booking atomically inserts up to 6 rows (`booking_confirmed` immediately, `reminder_h1` if `start_at - 24h > now`, and `reminder_2h` if `start_at - 2h > now`) across `whatsapp` and `email` under `UNIQUE (booking_id, channel, type)`.
   - The minute-level `send_notifications` job runs behind an in-process non-blocking mutex (`try_lock`), polls batches of `20` due rows with `FOR UPDATE OF n SKIP LOCKED`, skips rows whose booking is no longer `confirmed`, and retries transient failures after `5 minutes` up to `3` attempts.

---

## Technology Stack

| Layer | Technology | Purpose |
|---|---|---|
| **Backend** | Rust (Edition 2024), Axum `0.8`, Tokio `1.x` | Async HTTP API server and lifecycle runtime |
| **Database Access** | SQLx `0.8` (compile-time checked + `.sqlx/` offline cache) | Type-safe PostgreSQL queries & embedded startup migrations |
| **Middleware & Jobs** | Tower HTTP `0.6`, `tokio-cron-scheduler` `0.15`, `tracing` | CORS, timeouts, gzip compression, structured logs, 1m cron jobs |
| **HTTP & Crypto** | `reqwest` `0.12` (`rustls-tls`), `sha2` `0.11`, `hex`, `chrono-tz` | External REST clients, constant-time SHA-256/SHA-512, WIB timezone |
| **Frontend** | React `19.3`, TypeScript `~5.9` (`strict: true`), Vite `7.3` | Customer & admin single-page application |
| **UI & State** | Tailwind CSS `4`, shadcn/ui (Radix UI), Lucide, TanStack Query `5`, React Hook Form + Zod `4` | Mobile-first UI (360px+), polling, schema-validated forms |
| **Database** | PostgreSQL `17` + `btree_gist` | ACID storage, exclusion constraints, advisory locks |
| **Containers & CI** | Docker multi-stage builds, Nginx (`alpine`), GitHub Actions | Reproducible builds, `/api/*` reverse proxy, automated verification |
| **External APIs** | Midtrans Core API (QRIS), Fonnte, Resend | Payment processing, WhatsApp messaging, transactional email |

---

## Repository Layout

```text
studio-booking/
├── .github/workflows/ci.yml        # CI pipeline: fmt, clippy, sqlx tests, lint, build
├── .env.example                    # Environment variable template
├── docker-compose.yml              # Full stack: db (Postgres 17) + backend + frontend (Nginx)
├── docs/
│   ├── DEPLOY.md                   # Single-VPS HTTPS deployment guide & go-live checklist
│   └── E2E_CHECKLIST.md            # Guided Midtrans Sandbox E2E verification scenarios
├── backend/
│   ├── Cargo.toml                  # Rust crate manifest & locked dependencies
│   ├── Dockerfile                  # Multi-stage rust:1-bookworm -> debian:bookworm-slim (non-root)
│   ├── .sqlx/                      # Offline compile-time query metadata for SQLX_OFFLINE=true
│   ├── migrations/                 # Sequential PostgreSQL migrations (0001..0003)
│   ├── tests/db_constraints.rs     # PostgreSQL exclusion constraint integration tests
│   └── src/
│       ├── main.rs                 # Startup: env config, PgPool, sqlx::migrate!(), scheduler, Axum
│       ├── config.rs               # Environment loading & production validation
│       ├── state.rs                # Shared AppState (PgPool, Config, HTTP & provider clients)
│       ├── error.rs                # AppError -> standardized JSON error envelope
│       ├── middleware/             # Constant-time Bearer ADMIN_TOKEN auth guard
│       ├── routes/                 # HTTP handlers & Axum router composition
│       ├── services/               # Domain rules, transactions, webhook & notification orchestration
│       ├── db/                     # Parameterized SQLx repository modules per table
│       ├── models/                 # Domain enums & snake_case request/response DTOs
│       ├── integrations/           # Midtrans Core API, Fonnte, and Resend HTTP clients
│       ├── jobs/                   # expire_bookings & send_notifications cron workers
│       └── util/                   # WIB time helpers, 62... phone normalizer, booking code generator
└── frontend/
    ├── package.json                # React 19, Vite 7, Tailwind 4, TanStack Query, Zod
    ├── Dockerfile                  # Multi-stage node:22-alpine -> nginx:alpine
    ├── nginx.conf                  # SPA history fallback + dynamic Docker DNS /api/ proxy
    ├── vite.config.ts              # Dev server proxy (/api -> http://localhost:8080)
    └── src/
        ├── api/                    # Typed fetch client & endpoint modules
        ├── components/             # Domain components + shadcn/ui primitives (src/components/ui/)
        ├── hooks/                  # React Query hooks (availability, 3s booking polling, admin CRUD)
        ├── lib/                    # WIB date/IDR formatters, slot range validation, session auth
        ├── pages/                  # HomePage, BookingStatusPage, AdminLogin/Bookings/Blocks
        └── types/                  # TypeScript API contract definitions
```

---

## Getting Started

### Prerequisites

- **Docker Stack (fastest start)**: Docker Engine + Docker Compose v2
- **Local Development (hot-reload)**:
  - Rust stable toolchain (`edition = 2024`, via `rustup`)
  - Node.js LTS (`>= 22`) + `npm`
  - `sqlx-cli` (optional; backend automatically runs embedded `sqlx::migrate!()` on startup)
- **External Provider Credentials** *(required in `APP_ENV=production`; optional at startup in `APP_ENV=development`)*:
  - **Midtrans** Server Key (Sandbox or Production)
  - **Fonnte** WhatsApp device token
  - **Resend** API key

### Option A — Full Stack via Docker Compose

1. Create `.env` from the template and align URLs with the Docker Nginx port (`8081`):
   ```bash
   cp .env.example .env
   ```
   Update `.env`:
   ```env
   FRONTEND_ORIGIN=http://localhost:8081
   PUBLIC_BASE_URL=http://localhost:8081
   ```
   *(Note: `docker-compose.yml` automatically overrides `DATABASE_URL` inside the `backend` container to target `db:5432`, so keeping `localhost:5432` in `.env` remains compatible with local tooling.)*

2. Build and start PostgreSQL, the Rust backend, and the Nginx frontend:
   ```bash
   docker compose up --build
   ```
   *(Use `-d` for detached mode, or `docker compose down -v && docker compose up --build` for a clean database volume.)*

3. Access the services:
   - **Customer App & API Proxy**: `http://localhost:8081`
   - **Admin Console**: `http://localhost:8081/admin` (authenticate using `ADMIN_TOKEN` from `.env`)
   - **Health Check**: `http://localhost:8081/api/health`
   - **PostgreSQL**: `localhost:5432`

### Option B — Local Development (Hot-Reload)

1. Start only PostgreSQL:
   ```bash
   docker compose up -d db
   ```
2. Keep local Vite origins in `.env`:
   ```env
   FRONTEND_ORIGIN=http://localhost:5173
   PUBLIC_BASE_URL=http://localhost:5173
   DATABASE_URL=postgres://studio:studio@localhost:5432/studio_booking
   ```
3. Run migrations and start the backend (`http://localhost:8080`):
   ```bash
   cd backend
   cargo sqlx migrate run
   cargo run
   ```
   *(If compiling without `sqlx-cli` or before running migrations manually, compile against the committed `.sqlx/` offline cache with `SQLX_OFFLINE=true cargo run`—the server runs `sqlx::migrate!()` on boot.)*
4. Start the Vite dev server in another terminal (`http://localhost:5173`, automatically proxying `/api` to `http://localhost:8080`):
   ```bash
   cd frontend
   npm ci
   npm run dev
   ```

### Testing Midtrans Webhooks Locally

Midtrans Sandbox requires a public HTTPS callback URL for `POST /api/payments/midtrans/notification`. Expose your local port via `ngrok` or `cloudflared`:

```bash
ngrok http 8080   # when running backend locally
ngrok http 8081   # when running full stack via Docker Compose
```

Set **Payment Notification URL** in the Midtrans Sandbox Dashboard to:
`https://<your-tunnel-domain>/api/payments/midtrans/notification`

### Customizing Studio Settings

Studio metadata (`name`, `open_hour`, `close_hour`, `price_per_hour`, `max_hours_per_booking`, `max_days_ahead`, `min_lead_minutes`, `payment_expiry_minutes`) is stored in row `id = 1` of `studio_settings`:

```bash
docker compose exec db psql -U studio -d studio_booking -c \
  "UPDATE studio_settings SET name = 'Studio Kami', open_hour = 9, close_hour = 21, price_per_hour = 100000, updated_at = now() WHERE id = 1;"
```

---

## Environment Configuration

Configuration is validated fail-fast at startup by `Config::from_env()` in `backend/src/config.rs` (see [.env.example](.env.example)):

| Variable | Required | Default / Example | Description |
|---|---|---|---|
| `APP_ENV` | No | `development` | `development` or `production`. In `production`, startup fails if Midtrans, Fonnte, or Resend credentials are empty. |
| `BACKEND_PORT` | No | `8080` | Backend HTTP listening port (`1–65535`). |
| `FRONTEND_ORIGIN` | **Yes** | `http://localhost:5173` | Exact allowed CORS origin (no trailing slash). |
| `PUBLIC_BASE_URL` | **Yes** | `http://localhost:5173` | Base URL used to build `/booking/{code}` links inside WhatsApp and email messages. |
| `ADMIN_TOKEN` | **Yes** | `ganti-dengan-string-acak-panjang` | Secret Bearer token for `/api/admin/*` routes and `/admin` login. |
| `DATABASE_URL` | **Yes** | `postgres://studio:studio@localhost:5432/studio_booking` | PostgreSQL connection string (overridden to `@db:5432` in Compose). |
| `POSTGRES_USER` | Docker | `studio` | PostgreSQL container username. |
| `POSTGRES_PASSWORD` | Docker | `studio` | PostgreSQL container password. |
| `POSTGRES_DB` | Docker | `studio_booking` | PostgreSQL container database name. |
| `MIDTRANS_SERVER_KEY` | In `production` | — | Midtrans Server Key used for HTTP Basic auth on `POST /v2/charge` (and webhook fallback). |
| `MIDTRANS_SIGNATURE_KEY` | No | — | Optional dedicated Midtrans Signature Secret Key for webhook `SHA-512` verification (falls back to `MIDTRANS_SERVER_KEY`). |
| `MIDTRANS_IS_PRODUCTION` | No | `false` | `false` (`api.sandbox.midtrans.com`) or `true` (`api.midtrans.com`). |
| `FONNTE_TOKEN` | In `production` | — | Fonnte WhatsApp device authorization token. |
| `RESEND_API_KEY` | In `production` | — | Resend transactional email API key. |
| `EMAIL_FROM` | **Yes** | `"Studio <no-reply@domainkamu.com>"` | Sender address (use `onboarding@resend.dev` in Resend sandbox before domain verification). |
| `RUST_LOG` | No | `info,tower_http=info` | Standard `tracing_subscriber::EnvFilter` directive. |

---

## Data Model & Migrations

Schema evolution lives in `backend/migrations/` (`0001_init_studio_settings.sql`, `0002_create_bookings.sql`, `0003_create_payments_notifications_blocked_slots.sql`) using the `btree_gist` extension, UUID primary keys (`gen_random_uuid()`), integer IDR amounts, and UTC `timestamptz` timestamps.

| Table | Purpose & Key Constraints |
|---|---|
| `studio_settings` | Singleton configuration row (`CHECK (id = 1)`, `CHECK (close_hour > open_hour)`, `CHECK (price_per_hour > 0)`). |
| `bookings` | Customer reservations with 10-char unambiguous `code` (`UNIQUE`), normalized `62...` WhatsApp number, `booking_status` enum (`pending_payment`, `confirmed`, `expired`, `cancelled`), and GiST exclusion constraint `bookings_no_overlap` on active bookings. |
| `payments` | Midtrans QRIS transactions (`1..n` per booking) keyed by `midtrans_order_id` (`BK-<code>`), `payment_status` enum (`pending`, `settlement`, `expire`, `cancel`, `deny`), QR payload, `paid_at`, and `raw_notification` JSONB audit payload. |
| `notifications` | Outbound delivery ledger (`whatsapp` / `email`) across `booking_confirmed`, `reminder_h1`, `reminder_2h`, deduplicated by `UNIQUE (booking_id, channel, type)` with partial due index `idx_notifications_due`. |
| `blocked_slots` | Admin blackout windows protected against self-overlap by GiST exclusion constraint `blocked_slots_no_overlap`. |

---

## REST API Reference

- **Base Path & Serialization**: `/api`, `application/json`, `snake_case` fields, ISO 8601 timestamps with `+07:00` WIB offset, integer IDR amounts.
- **Error Envelope**: All non-2xx responses conform to:
  ```json
  {
    "error": {
      "code": "SLOT_TAKEN",
      "message": "Slot yang dipilih sudah tidak tersedia.",
      "details": { "field": "start_at" }
    }
  }
  ```

### Endpoints

| Method | Path | Auth | Description |
|---|---|---|---|
| `GET` | `/api/health` | Public | Liveness probe returning `{"status":"ok"}`. |
| `GET` | `/api/studio` | Public | Studio metadata, operating hours, rate, and booking limits. |
| `GET` | `/api/availability?date=YYYY-MM-DD` | Public | Hourly WIB slot availability for a date within `[today, today + max_days_ahead]`. |
| `POST` | `/api/bookings` | Public | Atomically reserves slot(s) (`pending_payment`) and creates a Midtrans QRIS charge (`201 Created`). |
| `GET` | `/api/bookings/{code}` | Public | Public booking & payment status (hides PII; returns `qr_url`/`qr_string` only while `pending`). |
| `POST` | `/api/payments/midtrans/notification` | Signature | Verified, idempotent Midtrans webhook receiver. |
| `GET` | `/api/admin/bookings` | Bearer | Paginated bookings filtered by optional `date`, `status`, `page`, `per_page`. |
| `GET` | `/api/admin/bookings/{id}` | Bearer | Full booking record including customer contacts, `notes`, `payment`, and `notifications`. |
| `POST` | `/api/admin/bookings/{id}/cancel` | Bearer | Manually cancels `pending_payment` or `confirmed` bookings (`409 INVALID_STATE` otherwise) and cancels pending reminders. *(Refunds are handled outside the system via Midtrans Dashboard.)* |
| `GET` | `/api/admin/blocked-slots` | Bearer | Lists blocked time ranges (optional `from`/`to`, defaulting to today through +60 days). |
| `POST` | `/api/admin/blocked-slots` | Bearer | Creates a round-hour blocked interval (`409 SLOT_TAKEN` on overlap with active bookings or existing blocks). |
| `DELETE` | `/api/admin/blocked-slots/{id}` | Bearer | Removes a blocked slot (`204 No Content`). |

### Standardized Error Codes

| HTTP | `error.code` | Trigger |
|---|---|---|
| `400` | `VALIDATION_ERROR` | Malformed JSON, invalid query params, or field validation errors (`details.fields`) |
| `401` | `UNAUTHORIZED` | Missing/invalid `ADMIN_TOKEN` or invalid Midtrans webhook `signature_key` |
| `404` | `NOT_FOUND` | Unknown booking code, booking ID, or blocked slot ID |
| `409` | `SLOT_TAKEN` | Slot overlap with active booking or blocked range (`bookings_no_overlap`, `blocked_slots_no_overlap`, or transaction check) |
| `409` | `INVALID_STATE` | Illegal state transition (e.g., cancelling an already `expired` or `cancelled` booking) |
| `422` | `OUTSIDE_RULES` | Violation of operating hours, duration cap, `max_days_ahead`, or `min_lead_minutes` |
| `502` | `PAYMENT_PROVIDER_ERROR` | Midtrans Core API charge failure (upstream details redacted; reservation released) |
| `500` | `INTERNAL_ERROR` | Unexpected server error (internal details never exposed in response body) |

---

## Security & Data Protection

- **Constant-Time Authentication & Signatures**: Admin authentication (`middleware/admin_auth.rs`) hashes both expected and provided Bearer tokens with SHA-256 and compares digests + lengths without early-exit short-circuiting. Webhook verification (`integrations/midtrans.rs`) compares decoded `SHA-512` bytes via constant-time XOR accumulation.
- **Trust Boundary**: Payment settlement status is accepted exclusively from verified server-to-server Midtrans notifications—never from client redirects or polling responses—and settlement `gross_amount` is cross-checked against the persisted payment record.
- **PII Minimization & Log Redaction**: Public endpoints (`POST /api/bookings`, `GET /api/bookings/{code}`) omit `id`, `customer_phone`, `customer_email`, and `notes`, and mask `qr_url`/`qr_string` to `null` once payment leaves `pending`. `Config` and API clients redact all secrets in `Debug`, and notification delivery errors scrub recipient addresses before persisting `last_error`.
- **SQL Injection Immunity & Runtime Hardening**: All queries use parameterized SQLx macros; `CorsLayer` restricts origins strictly to `FRONTEND_ORIGIN`; the production backend container runs as unprivileged user `app` (UID `10001`).

---

## Testing, Code Quality & CI

### Running Local Checks

> Note: Backend `#[sqlx::test]` integration tests require an active PostgreSQL instance reachable at `DATABASE_URL` (e.g. `docker compose up -d db`).

```bash
# Backend checks (run from backend/)
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
SQLX_OFFLINE=true cargo test

# Frontend checks (run from frontend/)
cd frontend
npm run lint
npm run build
```

If you modify any SQL queries in `backend/`, regenerate the offline query cache before committing:

```bash
cd backend
cargo sqlx prepare -- --all-targets
```

### Continuous Integration (`.github/workflows/ci.yml`)

Every push and pull request targeting `main` runs two parallel jobs:
- **`backend`**: Boots a `postgres:17` service container and executes `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (`SQLX_OFFLINE=true`), and `cargo test` (unit, mock HTTP server, Axum route, and PostgreSQL constraint integration tests).
- **`frontend`**: Installs locked packages via `npm ci` on Node.js LTS and enforces zero ESLint issues (`npm run lint`) plus strict TypeScript compilation and Vite bundling (`npm run build`).

---

## Deployment & Operations

- **Production VPS Guide & Go-Live Checklist**: See [docs/DEPLOY.md](docs/DEPLOY.md) for firewall hardening, HTTPS reverse proxy setup (Caddy / Nginx + Certbot), Midtrans Production & Resend domain verification, Fonnte device linking, automated `pg_dump` cron backups, log inspection, and pre-launch smoke tests.
- **End-to-End Sandbox Verification**: See [docs/E2E_CHECKLIST.md](docs/E2E_CHECKLIST.md) for the 9-scenario acceptance checklist (QRIS settlement, 15-minute expiration, concurrent double-booking race condition, invalid webhook signature rejection, H-1/2h reminders, admin cancellation/blocking, and 360px mobile layout verification).

### Container Runtime Summary

| Service | Image Base | Key Behavior |
|---|---|---|
| `db` | `postgres:17` | Persisted volume `postgres_data`, `pg_isready` healthcheck |
| `backend` | `debian:bookworm-slim` | Static release binary compiled with `SQLX_OFFLINE=true`; runs as non-root `app` (`10001`); runs `sqlx::migrate!()` on boot |
| `frontend` | `nginx:alpine` | Serves Vite bundle with `try_files ... /index.html` SPA fallback and dynamic `127.0.0.11` DNS `/api/` proxy to `backend:8080` |
