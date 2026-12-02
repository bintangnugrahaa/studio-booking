FROM rust:1-bookworm AS builder

WORKDIR /app

# Pre-build dependencies for faster incremental rebuilds.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && printf 'fn main() {}\n' > src/main.rs
RUN cargo build --release --locked \
    && rm -rf src target/release/studio-booking-backend target/release/deps/studio_booking_backend* target/release/.fingerprint/studio-booking-backend*

ENV SQLX_OFFLINE=true
COPY .sqlx ./.sqlx
COPY migrations ./migrations
COPY src ./src
RUN touch src/main.rs \
    && cargo build --release --locked \
    && strip target/release/studio-booking-backend

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 app \
    && useradd --system --uid 10001 --gid app --home-dir /nonexistent --no-create-home app

COPY --from=builder /app/target/release/studio-booking-backend /usr/local/bin/studio-booking-backend

USER app

EXPOSE 8080

CMD ["studio-booking-backend"]
