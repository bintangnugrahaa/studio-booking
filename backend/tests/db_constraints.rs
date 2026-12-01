use sqlx::PgPool;
use sqlx::types::Uuid;
use sqlx::types::chrono::{DateTime, TimeZone, Utc};

fn utc_at(hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 15, hour, 0, 0)
        .single()
        .expect("valid UTC timestamp")
}

async fn insert_booking(
    pool: &PgPool,
    code: &str,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    status: &str,
) -> Result<Uuid, sqlx::Error> {
    let duration_hours = i16::try_from((end_at - start_at).num_hours()).expect("valid duration");
    let total_amount = i32::from(duration_hours) * 100_000;
    let expires_at = utc_at(0);

    sqlx::query_scalar!(
        r#"
        INSERT INTO bookings (
            code,
            customer_name,
            customer_phone,
            customer_email,
            start_at,
            end_at,
            duration_hours,
            total_amount,
            status,
            expires_at
        )
        VALUES (
            $1,
            'Budi Santoso',
            '6281234567890',
            'budi@example.com',
            $2,
            $3,
            $4,
            $5,
            $6::text::booking_status,
            $7
        )
        RETURNING id
        "#,
        code,
        start_at,
        end_at,
        duration_hours,
        total_amount,
        status,
        expires_at,
    )
    .fetch_one(pool)
    .await
}

async fn update_booking_status(pool: &PgPool, id: Uuid, status: &str) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE bookings
        SET status = $2::text::booking_status,
            updated_at = now()
        WHERE id = $1
        "#,
        id,
        status,
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn insert_blocked_slot(
    pool: &PgPool,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    reason: Option<&str>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        INSERT INTO blocked_slots (start_at, end_at, reason)
        VALUES ($1, $2, $3)
        RETURNING id
        "#,
        start_at,
        end_at,
        reason,
    )
    .fetch_one(pool)
    .await
}

fn assert_pg_constraint_error<T: std::fmt::Debug>(
    result: Result<T, sqlx::Error>,
    expected_sqlstate: &str,
    expected_constraint: &str,
) {
    let err = result.expect_err("expected PostgreSQL constraint violation");
    let db_err = err
        .as_database_error()
        .expect("expected DatabaseError from PostgreSQL");

    assert_eq!(db_err.code().as_deref(), Some(expected_sqlstate));
    assert_eq!(db_err.constraint(), Some(expected_constraint));
}

#[sqlx::test(migrations = "./migrations")]
async fn studio_settings_seed_and_singleton_constraint_work(pool: PgPool) {
    let settings = sqlx::query!(
        r#"
        SELECT
            id,
            name,
            open_hour,
            close_hour,
            price_per_hour,
            max_hours_per_booking,
            max_days_ahead,
            min_lead_minutes,
            payment_expiry_minutes
        FROM studio_settings
        "#
    )
    .fetch_one(&pool)
    .await
    .expect("seeded studio_settings row should exist");

    assert_eq!(settings.id, 1);
    assert_eq!(settings.name, "Studio Kami");
    assert_eq!(settings.open_hour, 9);
    assert_eq!(settings.close_hour, 21);
    assert_eq!(settings.price_per_hour, 100_000);
    assert_eq!(settings.max_hours_per_booking, 4);
    assert_eq!(settings.max_days_ahead, 30);
    assert_eq!(settings.min_lead_minutes, 60);
    assert_eq!(settings.payment_expiry_minutes, 15);

    let second_row = sqlx::query!(
        r#"
        INSERT INTO studio_settings (id, name, price_per_hour)
        VALUES (2, 'Studio Kedua', 120000)
        "#
    )
    .execute(&pool)
    .await;

    assert_pg_constraint_error(second_row, "23514", "studio_settings_id_check");
}

#[sqlx::test(migrations = "./migrations")]
async fn overlapping_active_bookings_are_rejected_and_adjacent_slots_allowed(pool: PgPool) {
    let base_id = insert_booking(&pool, "BKTEST0001", utc_at(3), utc_at(5), "pending_payment")
        .await
        .expect("initial active booking should succeed");

    // Partial overlap at the end, exact overlap, enclosing overlap, and confirmed overlap.
    for (idx, (start_h, end_h, status)) in [
        (4, 6, "pending_payment"),
        (3, 5, "confirmed"),
        (2, 6, "pending_payment"),
        (2, 4, "confirmed"),
    ]
    .into_iter()
    .enumerate()
    {
        let code = format!("BKOVER000{}", idx + 1);
        let res = insert_booking(&pool, &code, utc_at(start_h), utc_at(end_h), status).await;
        assert_pg_constraint_error(res, "23P01", "bookings_no_overlap");
    }

    // Half-open [start, end) allows immediately adjacent slots before and after.
    insert_booking(&pool, "BKADJ00001", utc_at(1), utc_at(3), "confirmed")
        .await
        .expect("adjacent earlier slot should succeed");
    insert_booking(&pool, "BKADJ00002", utc_at(5), utc_at(7), "pending_payment")
        .await
        .expect("adjacent later slot should succeed");

    // Confirming the original booking still rejects overlapping active bookings.
    update_booking_status(&pool, base_id, "confirmed")
        .await
        .expect("updating active booking to confirmed should succeed");

    let res = insert_booking(&pool, "BKOVER0005", utc_at(4), utc_at(5), "confirmed").await;
    assert_pg_constraint_error(res, "23P01", "bookings_no_overlap");
}

#[sqlx::test(migrations = "./migrations")]
async fn expired_and_cancelled_bookings_do_not_block_slot(pool: PgPool) {
    let start = utc_at(6);
    let end = utc_at(8);

    // Multiple expired and cancelled bookings on the exact same slot are allowed.
    insert_booking(&pool, "BKEXP00001", start, end, "expired")
        .await
        .expect("expired booking should succeed");
    insert_booking(&pool, "BKCANC0001", start, end, "cancelled")
        .await
        .expect("cancelled booking on same slot should succeed");

    // An active pending_payment booking can still take that slot.
    let active_id = insert_booking(&pool, "BKACT00001", start, end, "pending_payment")
        .await
        .expect("active booking after expired/cancelled should succeed");

    // Once active booking expires, a new confirmed booking can take the same slot.
    update_booking_status(&pool, active_id, "expired")
        .await
        .expect("expiring booking should succeed");

    let confirmed_id = insert_booking(&pool, "BKCONF0001", start, end, "confirmed")
        .await
        .expect("new booking after previous expired should succeed");

    // Once confirmed booking is cancelled, a new pending_payment booking can take the slot.
    update_booking_status(&pool, confirmed_id, "cancelled")
        .await
        .expect("cancelling booking should succeed");

    insert_booking(&pool, "BKACT00002", start, end, "pending_payment")
        .await
        .expect("new booking after previous cancelled should succeed");
}

#[sqlx::test(migrations = "./migrations")]
async fn overlapping_blocked_slots_are_rejected_and_adjacent_allowed(pool: PgPool) {
    insert_blocked_slot(&pool, utc_at(9), utc_at(11), Some("Maintenance"))
        .await
        .expect("initial blocked slot should succeed");

    for (start_h, end_h) in [(10, 12), (9, 11), (8, 12), (8, 10)] {
        let res = insert_blocked_slot(&pool, utc_at(start_h), utc_at(end_h), Some("Overlap")).await;
        assert_pg_constraint_error(res, "23P01", "blocked_slots_no_overlap");
    }

    // Half-open [start, end) allows touching boundary slots.
    insert_blocked_slot(&pool, utc_at(7), utc_at(9), Some("Before"))
        .await
        .expect("adjacent earlier blocked slot should succeed");
    insert_blocked_slot(&pool, utc_at(11), utc_at(13), Some("After"))
        .await
        .expect("adjacent later blocked slot should succeed");
}

#[sqlx::test(migrations = "./migrations")]
async fn notifications_unique_and_payments_constraints_work(pool: PgPool) {
    let booking_id = insert_booking(&pool, "BKNOTE0001", utc_at(10), utc_at(12), "confirmed")
        .await
        .expect("booking should insert");

    sqlx::query!(
        r#"
        INSERT INTO payments (booking_id, midtrans_order_id, gross_amount, expires_at)
        VALUES ($1, 'BK-BKNOTE0001', 200000, $2)
        "#,
        booking_id,
        utc_at(9),
    )
    .execute(&pool)
    .await
    .expect("payment should insert");

    // ON DELETE RESTRICT on payments prevents deleting referenced booking.
    let delete_booking = sqlx::query!("DELETE FROM bookings WHERE id = $1", booking_id)
        .execute(&pool)
        .await;
    assert_pg_constraint_error(delete_booking, "23503", "payments_booking_id_fkey");

    // Unique (booking_id, channel, type) prevents duplicate notification scheduling.
    sqlx::query!(
        r#"
        INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
        VALUES ($1, 'whatsapp', 'booking_confirmed', '6281234567890', now())
        "#,
        booking_id,
    )
    .execute(&pool)
    .await
    .expect("first notification should insert");

    let duplicate_notification = sqlx::query!(
        r#"
        INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
        VALUES ($1, 'whatsapp', 'booking_confirmed', '6281234567890', now())
        "#,
        booking_id,
    )
    .execute(&pool)
    .await;
    assert_pg_constraint_error(duplicate_notification, "23505", "notifications_unique");

    // Different channel for the same booking and type succeeds.
    sqlx::query!(
        r#"
        INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
        VALUES ($1, 'email', 'booking_confirmed', 'budi@example.com', now())
        "#,
        booking_id,
    )
    .execute(&pool)
    .await
    .expect("email notification for same type should succeed");
}
