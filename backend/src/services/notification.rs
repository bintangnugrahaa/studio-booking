use chrono::{DateTime, Duration, Utc};
use sqlx::{PgExecutor, PgPool};

use crate::db;
use crate::db::notifications::NewNotificationItem;
use crate::error::AppError;
use crate::integrations::fonnte::FonnteClient;
use crate::integrations::resend::{ResendClient, ResendEmailInput};
use crate::models::{
    BookingStateRow, BookingStatus, NotificationChannel, NotificationDueRow, NotificationStatus,
    NotificationType,
};
use crate::util::time::{format_wib_date_id, format_wib_time_range};

/// Maximum delivery attempts before a notification is permanently marked `failed`.
pub const MAX_NOTIFICATION_ATTEMPTS: i16 = 3;

/// Delay in minutes before retrying a failed notification delivery attempt.
pub const NOTIFICATION_RETRY_DELAY_MINUTES: i64 = 5;

const MAX_ERROR_MESSAGE_LEN: usize = 500;

/// Input data required to render WhatsApp and email notification templates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationTemplateInput<'a> {
    pub studio_name: &'a str,
    pub customer_name: &'a str,
    pub booking_code: &'a str,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub duration_hours: i16,
    pub public_base_url: &'a str,
}

/// Rendered email subject, HTML body, and plain-text fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedEmail {
    pub subject: String,
    pub html: String,
    pub text: String,
}

/// Combined WhatsApp and email payloads for a booking notification event.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // Consumed by unit/manual tests and future notification senders.
pub struct RenderedNotification {
    pub whatsapp_message: String,
    pub email: RenderedEmail,
}

struct NotificationCopy {
    subject_title: &'static str,
    heading: &'static str,
    intro: &'static str,
}

struct FormattedDetails {
    studio_name: String,
    customer_name: String,
    booking_code: String,
    date_wib: String,
    time_wib: String,
    duration_label: String,
    booking_url: String,
}

fn copy_for(kind: NotificationType) -> NotificationCopy {
    match kind {
        NotificationType::BookingConfirmed => NotificationCopy {
            subject_title: "Booking Terkonfirmasi",
            heading: "Booking terkonfirmasi",
            intro: "Pembayaran kamu sudah kami terima dan jadwal studio kamu sudah terkonfirmasi.",
        },
        NotificationType::ReminderH1 => NotificationCopy {
            subject_title: "Pengingat Besok",
            heading: "Pengingat besok",
            intro: "Ini pengingat untuk jadwal studio kamu besok. Pastikan datang tepat waktu ya.",
        },
        NotificationType::Reminder2h => NotificationCopy {
            subject_title: "Pengingat 2 Jam Lagi",
            heading: "Pengingat 2 jam lagi",
            intro: "Jadwal studio kamu akan dimulai sekitar 2 jam lagi. Sampai jumpa di studio.",
        },
    }
}

fn format_details(input: &NotificationTemplateInput<'_>) -> FormattedDetails {
    let base_url = input.public_base_url.trim().trim_end_matches('/');
    let code = input.booking_code.trim();

    FormattedDetails {
        studio_name: input.studio_name.trim().to_string(),
        customer_name: input.customer_name.trim().to_string(),
        booking_code: code.to_string(),
        date_wib: format_wib_date_id(input.start_at),
        time_wib: format_wib_time_range(input.start_at, input.end_at),
        duration_label: format!("{} jam", input.duration_hours),
        booking_url: format!("{base_url}/booking/{code}"),
    }
}

fn escape_html(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn render_plain_message(
    copy: &NotificationCopy,
    details: &FormattedDetails,
    bold_heading: bool,
) -> String {
    let title = format!("{} - {}", copy.heading, details.studio_name);
    let header_line = if bold_heading {
        format!("*{title}*")
    } else {
        title
    };
    let link_section = if bold_heading {
        format!("Detail booking:\n{}", details.booking_url)
    } else {
        format!("Detail booking: {}", details.booking_url)
    };

    format!(
        "{header_line}\n\n\
         Halo {name},\n\
         {intro}\n\n\
         Studio: {studio}\n\
         Kode booking: {code}\n\
         Tanggal: {date}\n\
         Jam: {time}\n\
         Durasi: {duration}\n\n\
         {link_section}",
        name = details.customer_name,
        intro = copy.intro,
        studio = details.studio_name,
        code = details.booking_code,
        date = details.date_wib,
        time = details.time_wib,
        duration = details.duration_label,
    )
}

fn render_email_from_parts(copy: &NotificationCopy, details: &FormattedDetails) -> RenderedEmail {
    let subject = format!(
        "[{}] {} ({})",
        details.studio_name, copy.subject_title, details.booking_code
    );
    let text = render_plain_message(copy, details, false);

    let studio_html = escape_html(&details.studio_name);
    let name_html = escape_html(&details.customer_name);
    let code_html = escape_html(&details.booking_code);
    let date_html = escape_html(&details.date_wib);
    let time_html = escape_html(&details.time_wib);
    let duration_html = escape_html(&details.duration_label);
    let url_html = escape_html(&details.booking_url);
    let heading_html = escape_html(copy.heading);
    let intro_html = escape_html(copy.intro);

    let html = format!(
        "<!DOCTYPE html>\
<html lang=\"id\">\
<body style=\"margin:0;padding:16px;background-color:#fafaf9;font-family:Inter,Arial,sans-serif;color:#1c1917;\">\
<div style=\"max-width:520px;margin:0 auto;background-color:#ffffff;border:1px solid #e7e5e4;border-radius:8px;padding:24px;\">\
<p style=\"margin:0 0 8px 0;font-size:13px;color:#78716c;\">{studio_html}</p>\
<h1 style=\"margin:0 0 12px 0;font-size:20px;line-height:1.3;\">{heading_html}</h1>\
<p style=\"margin:0 0 16px 0;font-size:14px;line-height:1.5;\">Halo {name_html},<br>{intro_html}</p>\
<table style=\"width:100%;border-collapse:collapse;font-size:14px;margin-bottom:20px;\">\
<tr><td style=\"padding:6px 0;color:#78716c;width:120px;\">Studio</td><td style=\"padding:6px 0;font-weight:600;\">{studio_html}</td></tr>\
<tr><td style=\"padding:6px 0;color:#78716c;\">Kode booking</td><td style=\"padding:6px 0;font-weight:600;\">{code_html}</td></tr>\
<tr><td style=\"padding:6px 0;color:#78716c;\">Tanggal</td><td style=\"padding:6px 0;\">{date_html}</td></tr>\
<tr><td style=\"padding:6px 0;color:#78716c;\">Jam</td><td style=\"padding:6px 0;\">{time_html}</td></tr>\
<tr><td style=\"padding:6px 0;color:#78716c;\">Durasi</td><td style=\"padding:6px 0;\">{duration_html}</td></tr>\
</table>\
<p style=\"margin:0 0 12px 0;\"><a href=\"{url_html}\" style=\"display:inline-block;padding:10px 16px;background-color:#4f46e5;color:#ffffff;text-decoration:none;border-radius:6px;font-size:14px;font-weight:600;\">Lihat Detail Booking</a></p>\
<p style=\"margin:0;font-size:12px;color:#78716c;word-break:break-all;\">Tautan langsung: <a href=\"{url_html}\" style=\"color:#4f46e5;\">{url_html}</a></p>\
</div>\
</body>\
</html>"
    );

    RenderedEmail {
        subject,
        html,
        text,
    }
}

/// Render a concise Indonesian WhatsApp message for the given notification type.
pub fn render_whatsapp_message(
    kind: NotificationType,
    input: &NotificationTemplateInput<'_>,
) -> String {
    let copy = copy_for(kind);
    let details = format_details(input);
    render_plain_message(&copy, &details, true)
}

/// Render subject, HTML, and plain-text email content for the given notification type.
pub fn render_email(
    kind: NotificationType,
    input: &NotificationTemplateInput<'_>,
) -> RenderedEmail {
    let copy = copy_for(kind);
    let details = format_details(input);
    render_email_from_parts(&copy, &details)
}

/// Render both WhatsApp and email templates in one pass.
#[allow(dead_code)] // Consumed by unit and manual verification tests.
pub fn render_notification(
    kind: NotificationType,
    input: &NotificationTemplateInput<'_>,
) -> RenderedNotification {
    let copy = copy_for(kind);
    let details = format_details(input);
    RenderedNotification {
        whatsapp_message: render_plain_message(&copy, &details, true),
        email: render_email_from_parts(&copy, &details),
    }
}

/// Summary counters returned by a notification dispatch batch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NotificationDispatchStats {
    pub picked: usize,
    pub sent: usize,
    pub retried: usize,
    pub failed: usize,
    pub skipped: usize,
}

fn push_dual_channel_items(
    items: &mut Vec<NewNotificationItem>,
    booking: &BookingStateRow,
    notification_type: NotificationType,
    scheduled_at: DateTime<Utc>,
) {
    items.push(NewNotificationItem {
        booking_id: booking.id,
        channel: NotificationChannel::Whatsapp,
        notification_type,
        recipient: booking.customer_phone.clone(),
        scheduled_at,
    });
    items.push(NewNotificationItem {
        booking_id: booking.id,
        channel: NotificationChannel::Email,
        notification_type,
        recipient: booking.customer_email.clone(),
        scheduled_at,
    });
}

/// Build notification schedule rows for a newly confirmed booking.
///
/// Always schedules `booking_confirmed` immediately, and schedules `reminder_h1` (`start_at - 24h`)
/// and `reminder_2h` (`start_at - 2h`) only when their scheduled time is still in the future.
pub fn plan_booking_notifications(
    booking: &BookingStateRow,
    now: DateTime<Utc>,
) -> Vec<NewNotificationItem> {
    let mut items = Vec::with_capacity(6);

    push_dual_channel_items(&mut items, booking, NotificationType::BookingConfirmed, now);

    let reminder_h1_at = booking.start_at - Duration::hours(24);
    if reminder_h1_at > now {
        push_dual_channel_items(
            &mut items,
            booking,
            NotificationType::ReminderH1,
            reminder_h1_at,
        );
    }

    let reminder_2h_at = booking.start_at - Duration::hours(2);
    if reminder_2h_at > now {
        push_dual_channel_items(
            &mut items,
            booking,
            NotificationType::Reminder2h,
            reminder_2h_at,
        );
    }

    items
}

/// Insert scheduled notifications for a newly confirmed booking idempotently inside a transaction.
pub async fn schedule_booking_notifications<'e, E: PgExecutor<'e>>(
    executor: E,
    booking: &BookingStateRow,
    now: DateTime<Utc>,
) -> Result<u64, sqlx::Error> {
    let items = plan_booking_notifications(booking, now);
    db::notifications::insert_notifications_idempotent(executor, &items).await
}

/// Compute the next `(attempts, status, scheduled_at)` after a failed delivery attempt.
pub fn next_retry_outcome(
    current_attempts: i16,
    now: DateTime<Utc>,
) -> (i16, NotificationStatus, DateTime<Utc>) {
    let next_attempts = current_attempts.saturating_add(1);
    if next_attempts >= MAX_NOTIFICATION_ATTEMPTS {
        (next_attempts, NotificationStatus::Failed, now)
    } else {
        (
            next_attempts,
            NotificationStatus::Pending,
            now + Duration::minutes(NOTIFICATION_RETRY_DELAY_MINUTES),
        )
    }
}

fn sanitize_error_message(raw_error: &str, recipient: &str) -> String {
    let trimmed_recipient = recipient.trim();
    let redacted = if trimmed_recipient.is_empty() {
        raw_error.to_string()
    } else {
        raw_error.replace(trimmed_recipient, "[REDACTED]")
    };

    let collapsed = redacted.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= MAX_ERROR_MESSAGE_LEN {
        collapsed
    } else {
        let prefix: String = collapsed.chars().take(MAX_ERROR_MESSAGE_LEN - 3).collect();
        format!("{prefix}...")
    }
}

fn booking_status_label(status: BookingStatus) -> &'static str {
    match status {
        BookingStatus::PendingPayment => "pending_payment",
        BookingStatus::Confirmed => "confirmed",
        BookingStatus::Expired => "expired",
        BookingStatus::Cancelled => "cancelled",
    }
}

async fn deliver_single_notification(
    row: &NotificationDueRow,
    studio_name: &str,
    public_base_url: &str,
    fonnte: &FonnteClient,
    resend: &ResendClient,
) -> Result<(), String> {
    let input = NotificationTemplateInput {
        studio_name,
        customer_name: &row.customer_name,
        booking_code: &row.booking_code,
        start_at: row.start_at,
        end_at: row.end_at,
        duration_hours: row.duration_hours,
        public_base_url,
    };

    match row.channel {
        NotificationChannel::Whatsapp => {
            let message = render_whatsapp_message(row.notification_type, &input);
            fonnte
                .send_message(&row.recipient, &message)
                .await
                .map(|_| ())
                .map_err(|err| err.to_string())
        }
        NotificationChannel::Email => {
            let email = render_email(row.notification_type, &input);
            resend
                .send_email(ResendEmailInput {
                    to: &row.recipient,
                    subject: &email.subject,
                    html: &email.html,
                    text: Some(&email.text),
                })
                .await
                .map(|_| ())
                .map_err(|err| err.to_string())
        }
    }
}

/// Process up to 20 due pending notifications using `FOR UPDATE OF n SKIP LOCKED`.
pub async fn process_due_notifications(
    pool: &PgPool,
    fonnte: &FonnteClient,
    resend: &ResendClient,
    public_base_url: &str,
) -> Result<NotificationDispatchStats, AppError> {
    let mut tx = pool.begin().await?;
    let due_rows = db::notifications::fetch_due_for_update(&mut *tx).await?;
    if due_rows.is_empty() {
        tx.commit().await?;
        return Ok(NotificationDispatchStats::default());
    }

    let settings = db::settings::get_studio_settings(&mut *tx).await?;
    let mut stats = NotificationDispatchStats {
        picked: due_rows.len(),
        ..NotificationDispatchStats::default()
    };

    for row in &due_rows {
        if row.booking_status != BookingStatus::Confirmed {
            let reason = format!(
                "Dilewati: status booking {} (bukan confirmed)",
                booking_status_label(row.booking_status)
            );
            db::notifications::mark_skipped_failed(&mut *tx, row.id, &reason).await?;
            stats.skipped += 1;
            tracing::info!(
                notification_id = %row.id,
                booking_code = %row.booking_code,
                channel = row.channel.as_str(),
                notification_type = row.notification_type.as_str(),
                booking_status = booking_status_label(row.booking_status),
                "Skipped due notification because booking is no longer confirmed"
            );
            continue;
        }

        match deliver_single_notification(row, &settings.name, public_base_url, fonnte, resend)
            .await
        {
            Ok(()) => {
                db::notifications::mark_sent(&mut *tx, row.id).await?;
                stats.sent += 1;
                tracing::info!(
                    notification_id = %row.id,
                    booking_code = %row.booking_code,
                    channel = row.channel.as_str(),
                    notification_type = row.notification_type.as_str(),
                    attempts = row.attempts + 1,
                    "Sent booking notification"
                );
            }
            Err(raw_err) => {
                let safe_err = sanitize_error_message(&raw_err, &row.recipient);
                let (next_attempts, next_status, next_scheduled_at) =
                    next_retry_outcome(row.attempts, Utc::now());

                db::notifications::mark_retry_or_failed(
                    &mut *tx,
                    row.id,
                    next_status,
                    next_attempts,
                    next_scheduled_at,
                    &safe_err,
                )
                .await?;

                if next_status == NotificationStatus::Failed {
                    stats.failed += 1;
                    tracing::error!(
                        notification_id = %row.id,
                        booking_code = %row.booking_code,
                        channel = row.channel.as_str(),
                        notification_type = row.notification_type.as_str(),
                        attempts = next_attempts,
                        error = %safe_err,
                        "Notification permanently failed after reaching max attempts"
                    );
                } else {
                    stats.retried += 1;
                    tracing::warn!(
                        notification_id = %row.id,
                        booking_code = %row.booking_code,
                        channel = row.channel.as_str(),
                        notification_type = row.notification_type.as_str(),
                        attempts = next_attempts,
                        next_scheduled_at = %next_scheduled_at,
                        error = %safe_err,
                        "Notification delivery failed; scheduled retry"
                    );
                }
            }
        }
    }

    tx.commit().await?;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use axum::Router;
    use axum::extract::State;
    use axum::http::StatusCode;
    use axum::routing::post;
    use chrono::{TimeZone, Utc};
    use sqlx::PgPool;
    use uuid::Uuid;

    use super::*;
    use crate::integrations::fonnte::FonnteClient;
    use crate::integrations::resend::{ResendClient, ResendEmailInput};
    use crate::util::phone::normalize_whatsapp_phone;

    fn sample_input<'a>() -> NotificationTemplateInput<'a> {
        let start_at = Utc
            .with_ymd_and_hms(2026, 12, 10, 2, 0, 0)
            .single()
            .expect("valid start");
        let end_at = Utc
            .with_ymd_and_hms(2026, 12, 10, 4, 0, 0)
            .single()
            .expect("valid end");

        NotificationTemplateInput {
            studio_name: "Studio Kami",
            customer_name: "Budi Santoso",
            booking_code: "K7M2QX9HTA",
            start_at,
            end_at,
            duration_hours: 2,
            public_base_url: "https://booking.studiokami.id/",
        }
    }

    fn assert_contains_required_details(text: &str) {
        assert!(text.contains("Studio Kami"), "missing studio name: {text}");
        assert!(
            text.contains("Kamis, 10 Desember 2026"),
            "missing WIB date: {text}"
        );
        assert!(
            text.contains("09:00–11:00 WIB"),
            "missing WIB time range: {text}"
        );
        assert!(text.contains("2 jam"), "missing duration: {text}");
        assert!(text.contains("K7M2QX9HTA"), "missing booking code: {text}");
        assert!(
            text.contains("https://booking.studiokami.id/booking/K7M2QX9HTA"),
            "missing normalized booking URL: {text}"
        );
    }

    #[test]
    fn renders_all_three_notification_types_with_required_details_and_wib_formatting() {
        let input = sample_input();

        let cases = [
            (
                NotificationType::BookingConfirmed,
                "Booking Terkonfirmasi",
                "Booking terkonfirmasi",
            ),
            (
                NotificationType::ReminderH1,
                "Pengingat Besok",
                "Pengingat besok",
            ),
            (
                NotificationType::Reminder2h,
                "Pengingat 2 Jam Lagi",
                "Pengingat 2 jam lagi",
            ),
        ];

        for (kind, expected_subject_part, expected_heading) in cases {
            let rendered = render_notification(kind, &input);

            assert!(
                rendered.whatsapp_message.contains(expected_heading),
                "WA missing heading for {kind:?}"
            );
            assert!(rendered.whatsapp_message.contains("Halo Budi Santoso,"));
            assert_contains_required_details(&rendered.whatsapp_message);

            assert!(
                rendered.email.subject.contains(expected_subject_part),
                "Subject missing label for {kind:?}: {}",
                rendered.email.subject
            );
            assert!(rendered.email.subject.contains("Studio Kami"));
            assert!(rendered.email.subject.contains("K7M2QX9HTA"));

            assert!(rendered.email.html.contains(expected_heading));
            assert_contains_required_details(&rendered.email.html);
            assert!(rendered.email.text.contains(expected_heading));
            assert_contains_required_details(&rendered.email.text);
        }
    }

    #[test]
    fn converts_utc_midnight_boundary_to_wib_calendar_date() {
        // 2026-12-09 17:00 UTC is already 2026-12-10 00:00 WIB.
        let start_at = Utc
            .with_ymd_and_hms(2026, 12, 9, 17, 0, 0)
            .single()
            .expect("valid start");
        let end_at = Utc
            .with_ymd_and_hms(2026, 12, 9, 18, 0, 0)
            .single()
            .expect("valid end");

        let input = NotificationTemplateInput {
            studio_name: "Studio Kami",
            customer_name: "Siti",
            booking_code: "ABC1234567",
            start_at,
            end_at,
            duration_hours: 1,
            public_base_url: "http://localhost:5173",
        };

        let wa = render_whatsapp_message(NotificationType::Reminder2h, &input);
        assert!(wa.contains("Kamis, 10 Desember 2026"));
        assert!(wa.contains("00:00–01:00 WIB"));
        assert!(wa.contains("1 jam"));
        assert!(wa.contains("http://localhost:5173/booking/ABC1234567"));
    }

    #[test]
    fn html_email_escapes_special_characters_in_user_and_studio_fields() {
        let mut input = sample_input();
        input.studio_name = "Studio <A&B>";
        input.customer_name = "Budi \"<script>alert(1)</script>\"";

        let email = render_email(NotificationType::BookingConfirmed, &input);
        assert!(!email.html.contains("<script>"));
        assert!(email.html.contains("Studio &lt;A&amp;B&gt;"));
        assert!(
            email
                .html
                .contains("Budi &quot;&lt;script&gt;alert(1)&lt;/script&gt;&quot;")
        );
    }

    /// Manual live verification test for Fonnte + Resend.
    /// Run from `backend/`:
    /// TEST_WHATSAPP_TO=08xxxxxxxxxx TEST_EMAIL_TO=kamu@example.com cargo test manual_send_whatsapp_and_email_from_env -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "Manual live send test; requires FONNTE_TOKEN, RESEND_API_KEY, EMAIL_FROM, TEST_WHATSAPP_TO, and TEST_EMAIL_TO"]
    async fn manual_send_whatsapp_and_email_from_env() {
        dotenvy::dotenv().ok();

        let fonnte_token = std::env::var("FONNTE_TOKEN")
            .expect("FONNTE_TOKEN must be set")
            .trim()
            .to_string();
        assert!(!fonnte_token.is_empty(), "FONNTE_TOKEN cannot be empty");

        let resend_api_key = std::env::var("RESEND_API_KEY")
            .expect("RESEND_API_KEY must be set")
            .trim()
            .to_string();
        assert!(!resend_api_key.is_empty(), "RESEND_API_KEY cannot be empty");

        let email_from = std::env::var("EMAIL_FROM")
            .expect("EMAIL_FROM must be set")
            .trim()
            .to_string();
        assert!(!email_from.is_empty(), "EMAIL_FROM cannot be empty");

        let public_base_url = std::env::var("PUBLIC_BASE_URL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "http://localhost:5173".to_string());

        let raw_wa_target = std::env::var("TEST_WHATSAPP_TO")
            .or_else(|_| std::env::var("TEST_WHATSAPP_TARGET"))
            .expect("Set TEST_WHATSAPP_TO (e.g. 081234567890 or 6281234567890) in env");
        let wa_target =
            normalize_whatsapp_phone(&raw_wa_target).expect("TEST_WHATSAPP_TO must be valid");

        let email_to = std::env::var("TEST_EMAIL_TO")
            .expect("Set TEST_EMAIL_TO (recipient email) in env")
            .trim()
            .to_string();
        assert!(!email_to.is_empty(), "TEST_EMAIL_TO cannot be empty");

        let start_at = Utc
            .with_ymd_and_hms(2026, 12, 10, 2, 0, 0)
            .single()
            .expect("valid start");
        let end_at = Utc
            .with_ymd_and_hms(2026, 12, 10, 4, 0, 0)
            .single()
            .expect("valid end");

        let rendered = render_notification(
            NotificationType::BookingConfirmed,
            &NotificationTemplateInput {
                studio_name: "Studio Kami",
                customer_name: "Pemilik Studio",
                booking_code: "TESTK7M2QX",
                start_at,
                end_at,
                duration_hours: 2,
                public_base_url: &public_base_url,
            },
        );

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("build reqwest client");

        let fonnte = FonnteClient::with_base_url(
            http.clone(),
            crate::integrations::fonnte::FONNTE_BASE_URL,
            fonnte_token,
        );
        let wa_result = fonnte
            .send_message(&wa_target, &rendered.whatsapp_message)
            .await
            .expect("Fonnte manual test send failed");
        println!(
            "Fonnte sent successfully: message_ids={:?}, process={:?}, detail={:?}",
            wa_result.message_ids, wa_result.process, wa_result.detail
        );

        let resend = ResendClient::with_base_url(
            http,
            crate::integrations::resend::RESEND_BASE_URL,
            resend_api_key,
            email_from,
        );
        let email_result = resend
            .send_email(ResendEmailInput {
                to: &email_to,
                subject: &rendered.email.subject,
                html: &rendered.email.html,
                text: Some(&rendered.email.text),
            })
            .await
            .expect("Resend manual test send failed");
        println!("Resend sent successfully: id={}", email_result.id);
    }

    #[derive(Clone)]
    struct MockProviderScriptState {
        responses: Arc<Mutex<VecDeque<(StatusCode, String)>>>,
        captured_bodies: Arc<Mutex<Vec<String>>>,
    }

    async fn mock_provider_handler(
        State(state): State<MockProviderScriptState>,
        body: String,
    ) -> (StatusCode, String) {
        state
            .captured_bodies
            .lock()
            .expect("lock bodies")
            .push(body);
        let next = state.responses.lock().expect("lock responses").pop_front();
        next.unwrap_or((
            StatusCode::OK,
            r#"{"status": true, "id": ["mock-id"]}"#.to_string(),
        ))
    }

    async fn spawn_scripted_mock_provider(
        route: &str,
        scripted: Vec<(StatusCode, String)>,
    ) -> (String, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
        let captured_bodies = Arc::new(Mutex::new(Vec::new()));
        let state = MockProviderScriptState {
            responses: Arc::new(Mutex::new(VecDeque::from(scripted))),
            captured_bodies: Arc::clone(&captured_bodies),
        };

        let app = Router::new()
            .route(route, post(mock_provider_handler))
            .with_state(state);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock provider");
        let addr = listener.local_addr().expect("mock provider addr");
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (format!("http://{addr}"), captured_bodies, handle)
    }

    async fn insert_test_booking_row(
        pool: &PgPool,
        code: &str,
        start_at: DateTime<Utc>,
        status: &str,
    ) -> BookingStateRow {
        let end_at = start_at + chrono::Duration::hours(2);
        let expires_at = Utc::now() + chrono::Duration::minutes(15);

        let id = sqlx::query_scalar!(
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
                2,
                200000,
                $4::text::booking_status,
                $5
            )
            RETURNING id
            "#,
            code,
            start_at,
            end_at,
            status,
            expires_at,
        )
        .fetch_one(pool)
        .await
        .expect("insert test booking");

        BookingStateRow {
            id,
            code: code.to_string(),
            status: match status {
                "confirmed" => BookingStatus::Confirmed,
                "cancelled" => BookingStatus::Cancelled,
                "expired" => BookingStatus::Expired,
                _ => BookingStatus::PendingPayment,
            },
            start_at,
            customer_phone: "6281234567890".to_string(),
            customer_email: "budi@example.com".to_string(),
        }
    }

    #[test]
    fn plan_booking_notifications_handles_h1_and_2h_cutoffs() {
        let now = Utc
            .with_ymd_and_hms(2026, 12, 10, 2, 0, 0)
            .single()
            .expect("valid now");
        let base_booking = BookingStateRow {
            id: Uuid::new_v4(),
            code: "K7M2QX9HTA".to_string(),
            status: BookingStatus::Confirmed,
            start_at: now + chrono::Duration::hours(48),
            customer_phone: "6281234567890".to_string(),
            customer_email: "budi@example.com".to_string(),
        };

        // > 24h before start: booking_confirmed + reminder_h1 + reminder_2h (6 rows).
        let full = plan_booking_notifications(&base_booking, now);
        assert_eq!(full.len(), 6);
        assert_eq!(full[0].scheduled_at, now);
        assert_eq!(full[2].notification_type, NotificationType::ReminderH1);
        assert_eq!(
            full[2].scheduled_at,
            base_booking.start_at - chrono::Duration::hours(24)
        );
        assert_eq!(full[4].notification_type, NotificationType::Reminder2h);
        assert_eq!(
            full[4].scheduled_at,
            base_booking.start_at - chrono::Duration::hours(2)
        );

        // < 24h (e.g. 10h) and exact 24h boundary: skip reminder_h1, keep booking_confirmed + reminder_2h (4 rows).
        for hours_ahead in [10, 24] {
            let near = BookingStateRow {
                start_at: now + chrono::Duration::hours(hours_ahead),
                ..base_booking.clone()
            };
            let planned = plan_booking_notifications(&near, now);
            assert_eq!(planned.len(), 4);
            assert!(
                planned
                    .iter()
                    .all(|n| n.notification_type != NotificationType::ReminderH1)
            );
            assert!(
                planned
                    .iter()
                    .any(|n| n.notification_type == NotificationType::Reminder2h)
            );
        }

        // <= 2h (e.g. 90m or exact 2h): skip both reminder_h1 and reminder_2h (2 rows).
        for minutes_ahead in [90, 120] {
            let very_near = BookingStateRow {
                start_at: now + chrono::Duration::minutes(minutes_ahead),
                ..base_booking.clone()
            };
            let planned = plan_booking_notifications(&very_near, now);
            assert_eq!(planned.len(), 2);
            assert!(
                planned
                    .iter()
                    .all(|n| n.notification_type == NotificationType::BookingConfirmed)
            );
        }
    }

    #[test]
    fn next_retry_outcome_and_error_sanitization_follow_rules() {
        let now = Utc
            .with_ymd_and_hms(2026, 12, 10, 2, 0, 0)
            .single()
            .expect("valid now");

        let (a1, s1, t1) = next_retry_outcome(0, now);
        assert_eq!(
            (a1, s1, t1),
            (
                1,
                NotificationStatus::Pending,
                now + chrono::Duration::minutes(5)
            )
        );

        let (a2, s2, t2) = next_retry_outcome(1, now);
        assert_eq!(
            (a2, s2, t2),
            (
                2,
                NotificationStatus::Pending,
                now + chrono::Duration::minutes(5)
            )
        );

        let (a3, s3, _t3) = next_retry_outcome(2, now);
        assert_eq!((a3, s3), (3, NotificationStatus::Failed));

        let sanitized = sanitize_error_message(
            "Provider failed sending to 6281234567890 due to\nnetwork   error",
            "6281234567890",
        );
        assert!(!sanitized.contains("6281234567890"));
        assert!(sanitized.contains("[REDACTED]"));
        assert_eq!(
            sanitized,
            "Provider failed sending to [REDACTED] due to network error"
        );

        let long_raw = "x".repeat(600);
        let truncated = sanitize_error_message(&long_raw, "budi@example.com");
        assert_eq!(truncated.chars().count(), MAX_ERROR_MESSAGE_LEN);
        assert!(truncated.ends_with("..."));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn schedule_booking_notifications_is_idempotent_on_duplicate_calls(pool: PgPool) {
        let now = Utc::now();
        let booking = insert_test_booking_row(
            &pool,
            "NTIDEM0001",
            now + chrono::Duration::hours(48),
            "confirmed",
        )
        .await;

        let inserted_first = schedule_booking_notifications(&pool, &booking, now)
            .await
            .expect("first schedule should succeed");
        let inserted_second = schedule_booking_notifications(&pool, &booking, now)
            .await
            .expect("duplicate schedule should be ignored");

        assert_eq!(inserted_first, 6);
        assert_eq!(inserted_second, 0);

        let count = sqlx::query_scalar!(
            "SELECT count(*) FROM notifications WHERE booking_id = $1",
            booking.id
        )
        .fetch_one(&pool)
        .await
        .expect("count notifications");
        assert_eq!(count, Some(6));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn process_due_notifications_delivers_due_items_and_leaves_future_reminders(
        pool: PgPool,
    ) {
        let now = Utc::now();
        let booking = insert_test_booking_row(
            &pool,
            "NTDUE00001",
            now + chrono::Duration::hours(48),
            "confirmed",
        )
        .await;
        schedule_booking_notifications(&pool, &booking, now - chrono::Duration::seconds(1))
            .await
            .expect("schedule notifications");

        let (fonnte_url, fonnte_reqs, fonnte_handle) = spawn_scripted_mock_provider(
            "/send",
            vec![(
                StatusCode::OK,
                r#"{"status": true, "id": ["wa-1"], "process": "pending"}"#.to_string(),
            )],
        )
        .await;
        let (resend_url, resend_reqs, resend_handle) = spawn_scripted_mock_provider(
            "/emails",
            vec![(StatusCode::OK, r#"{"id": "email-1"}"#.to_string())],
        )
        .await;

        let http = reqwest::Client::new();
        let fonnte = FonnteClient::with_base_url(http.clone(), fonnte_url, "fonnte-secret");
        let resend = ResendClient::with_base_url(
            http,
            resend_url,
            "resend-secret",
            "Studio Kami <no-reply@example.com>",
        );

        let stats = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("process due notifications");
        assert_eq!(
            stats,
            NotificationDispatchStats {
                picked: 2,
                sent: 2,
                retried: 0,
                failed: 0,
                skipped: 0,
            }
        );

        assert_eq!(fonnte_reqs.lock().expect("lock").len(), 1);
        assert_eq!(resend_reqs.lock().expect("lock").len(), 1);

        let rows = sqlx::query!(
            r#"
            SELECT
                type::text AS "notification_type!",
                status::text AS "status!",
                attempts,
                sent_at,
                last_error
            FROM notifications
            WHERE booking_id = $1
            "#,
            booking.id,
        )
        .fetch_all(&pool)
        .await
        .expect("fetch notifications");
        assert_eq!(rows.len(), 6);

        let confirmed_rows: Vec<_> = rows
            .iter()
            .filter(|r| r.notification_type == "booking_confirmed")
            .collect();
        assert_eq!(confirmed_rows.len(), 2);
        for row in confirmed_rows {
            assert_eq!(row.status, "sent");
            assert_eq!(row.attempts, 1);
            assert!(row.sent_at.is_some());
            assert!(row.last_error.is_none());
        }

        let future_rows: Vec<_> = rows
            .iter()
            .filter(|r| r.notification_type != "booking_confirmed")
            .collect();
        assert_eq!(future_rows.len(), 4);
        for row in future_rows {
            assert_eq!(row.status, "pending");
            assert_eq!(row.attempts, 0);
            assert!(row.sent_at.is_none());
        }

        fonnte_handle.abort();
        resend_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn process_due_notifications_retries_with_backoff_and_stops_at_three(pool: PgPool) {
        let now = Utc::now();
        let booking = insert_test_booking_row(
            &pool,
            "NTRETRY001",
            now + chrono::Duration::hours(1),
            "confirmed",
        )
        .await;

        let wa_id = sqlx::query_scalar!(
            r#"
            INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
            VALUES ($1, 'whatsapp', 'booking_confirmed', '6281234567890', now() - interval '1 second')
            RETURNING id
            "#,
            booking.id,
        )
        .fetch_one(&pool)
        .await
        .expect("insert wa notification");

        let email_id = sqlx::query_scalar!(
            r#"
            INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
            VALUES ($1, 'email', 'booking_confirmed', 'budi@example.com', now() - interval '1 second')
            RETURNING id
            "#,
            booking.id,
        )
        .fetch_one(&pool)
        .await
        .expect("insert email notification");

        // WA fails 3 times; Email fails once then succeeds on attempt 2.
        let (fonnte_url, fonnte_reqs, fonnte_handle) = spawn_scripted_mock_provider(
            "/send",
            vec![
                (
                    StatusCode::OK,
                    r#"{"status": false, "reason": "device disconnected"}"#.to_string(),
                ),
                (
                    StatusCode::BAD_GATEWAY,
                    r#"{"status": false, "reason": "upstream timeout"}"#.to_string(),
                ),
                (
                    StatusCode::OK,
                    r#"{"status": false, "reason": "still disconnected"}"#.to_string(),
                ),
                (
                    StatusCode::OK,
                    r#"{"status": true, "id": ["should-never-be-called"]}"#.to_string(),
                ),
            ],
        )
        .await;
        let (resend_url, resend_reqs, resend_handle) = spawn_scripted_mock_provider(
            "/emails",
            vec![
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    r#"{"name": "server_error", "message": "temporary error"}"#.to_string(),
                ),
                (StatusCode::OK, r#"{"id": "email-retry-ok"}"#.to_string()),
            ],
        )
        .await;

        let http = reqwest::Client::new();
        let fonnte = FonnteClient::with_base_url(http.clone(), fonnte_url, "fonnte-secret");
        let resend = ResendClient::with_base_url(
            http,
            resend_url,
            "resend-secret",
            "Studio Kami <no-reply@example.com>",
        );

        // Attempt 1: both fail -> pending, attempts=1, scheduled_at ~ +5m.
        let run1 = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("run 1");
        assert_eq!(run1.picked, 2);
        assert_eq!(run1.retried, 2);
        assert_eq!(run1.failed, 0);

        // Immediate re-run before 5 minutes pass must pick 0 rows.
        let immediate_rerun =
            process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
                .await
                .expect("immediate rerun");
        assert_eq!(immediate_rerun.picked, 0);

        let wa_after_1 = sqlx::query!(
            r#"SELECT status::text AS "status!", attempts, scheduled_at, last_error FROM notifications WHERE id = $1"#,
            wa_id
        )
        .fetch_one(&pool)
        .await
        .expect("wa row after 1");
        assert_eq!(wa_after_1.status, "pending");
        assert_eq!(wa_after_1.attempts, 1);
        assert!(wa_after_1.scheduled_at > Utc::now() + chrono::Duration::minutes(4));
        assert!(
            wa_after_1
                .last_error
                .as_deref()
                .is_some_and(|e| e.contains("device disconnected"))
        );

        // Simulate 5 minutes passing: Attempt 2 -> WA fails (attempts=2), Email succeeds (sent, attempts=2).
        sqlx::query!(
            "UPDATE notifications SET scheduled_at = now() - interval '1 second' WHERE booking_id = $1",
            booking.id
        )
        .execute(&pool)
        .await
        .expect("make due for attempt 2");

        let run2 = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("run 2");
        assert_eq!(run2.picked, 2);
        assert_eq!(run2.sent, 1);
        assert_eq!(run2.retried, 1);
        assert_eq!(run2.failed, 0);

        let email_after_2 = sqlx::query!(
            r#"SELECT status::text AS "status!", attempts, sent_at, last_error FROM notifications WHERE id = $1"#,
            email_id
        )
        .fetch_one(&pool)
        .await
        .expect("email row after 2");
        assert_eq!(email_after_2.status, "sent");
        assert_eq!(email_after_2.attempts, 2);
        assert!(email_after_2.sent_at.is_some());
        assert!(email_after_2.last_error.is_none());

        // Simulate 5 minutes passing: Attempt 3 -> WA fails and transitions permanently to failed (attempts=3).
        sqlx::query!(
            "UPDATE notifications SET scheduled_at = now() - interval '1 second' WHERE id = $1",
            wa_id
        )
        .execute(&pool)
        .await
        .expect("make due for attempt 3");

        let run3 = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("run 3");
        assert_eq!(run3.picked, 1);
        assert_eq!(run3.failed, 1);
        assert_eq!(run3.retried, 0);

        let wa_after_3 = sqlx::query!(
            r#"SELECT status::text AS "status!", attempts, sent_at, last_error FROM notifications WHERE id = $1"#,
            wa_id
        )
        .fetch_one(&pool)
        .await
        .expect("wa row after 3");
        assert_eq!(wa_after_3.status, "failed");
        assert_eq!(wa_after_3.attempts, 3);
        assert!(wa_after_3.sent_at.is_none());
        assert!(
            wa_after_3
                .last_error
                .as_deref()
                .is_some_and(|e| e.contains("still disconnected"))
        );

        // Even if due again, retry must stop at 3.
        sqlx::query!(
            "UPDATE notifications SET scheduled_at = now() - interval '1 second' WHERE id = $1",
            wa_id
        )
        .execute(&pool)
        .await
        .expect("backdate failed wa");
        let run4 = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("run 4");
        assert_eq!(run4.picked, 0);
        assert_eq!(fonnte_reqs.lock().expect("lock").len(), 3);
        assert_eq!(resend_reqs.lock().expect("lock").len(), 2);

        fonnte_handle.abort();
        resend_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn cancelled_bookings_never_send_pending_reminders(pool: PgPool) {
        let now = Utc::now();
        let booking_a = insert_test_booking_row(
            &pool,
            "NTCANC0001",
            now + chrono::Duration::hours(48),
            "confirmed",
        )
        .await;
        let booking_b = insert_test_booking_row(
            &pool,
            "NTCANC0002",
            now + chrono::Duration::hours(52),
            "confirmed",
        )
        .await;

        // Booking A: confirmation already sent, H-1 & 2h pending, then admin cancels booking & pending notifications.
        schedule_booking_notifications(&pool, &booking_a, now)
            .await
            .expect("schedule booking_a");
        sqlx::query!(
            "UPDATE notifications SET status = 'sent', attempts = 1, sent_at = now() WHERE booking_id = $1 AND type = 'booking_confirmed'",
            booking_a.id
        )
        .execute(&pool)
        .await
        .expect("mark booking_confirmed sent");

        let cancelled_rows = db::notifications::cancel_pending_for_booking(
            &pool,
            booking_a.id,
            "Booking dibatalkan",
        )
        .await
        .expect("cancel pending notifications");
        assert_eq!(cancelled_rows, 4);

        // Booking B: booking status becomes cancelled while a due pending reminder still exists (defense in depth).
        sqlx::query!(
            "INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at) VALUES ($1, 'whatsapp', 'reminder_2h', '6281234567890', now() - interval '1 second')",
            booking_b.id
        )
        .execute(&pool)
        .await
        .expect("insert pending reminder on booking_b");

        sqlx::query!(
            "UPDATE bookings SET status = 'cancelled', cancelled_at = now(), updated_at = now() WHERE id IN ($1, $2)",
            booking_a.id,
            booking_b.id
        )
        .execute(&pool)
        .await
        .expect("cancel bookings");

        // Even if booking A reminders are backdated, only booking B's still-pending row is fetched and skipped.
        sqlx::query!(
            "UPDATE notifications SET scheduled_at = now() - interval '1 second' WHERE booking_id = $1",
            booking_a.id
        )
        .execute(&pool)
        .await
        .expect("backdate booking_a notifications");

        let (fonnte_url, fonnte_reqs, fonnte_handle) =
            spawn_scripted_mock_provider("/send", vec![]).await;
        let (resend_url, resend_reqs, resend_handle) =
            spawn_scripted_mock_provider("/emails", vec![]).await;

        let http = reqwest::Client::new();
        let fonnte = FonnteClient::with_base_url(http.clone(), fonnte_url, "fonnte-secret");
        let resend = ResendClient::with_base_url(
            http,
            resend_url,
            "resend-secret",
            "Studio Kami <no-reply@example.com>",
        );

        let stats = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("process skipped rows");
        assert_eq!(
            stats,
            NotificationDispatchStats {
                picked: 1,
                sent: 0,
                retried: 0,
                failed: 0,
                skipped: 1,
            }
        );
        assert_eq!(fonnte_reqs.lock().expect("lock").len(), 0);
        assert_eq!(resend_reqs.lock().expect("lock").len(), 0);

        let booking_a_sent = sqlx::query_scalar!(
            "SELECT count(*) FROM notifications WHERE booking_id = $1 AND status = 'sent'",
            booking_a.id
        )
        .fetch_one(&pool)
        .await
        .expect("count sent");
        assert_eq!(booking_a_sent, Some(2));

        let booking_a_failed = sqlx::query_scalar!(
            "SELECT count(*) FROM notifications WHERE booking_id = $1 AND status = 'failed' AND attempts = 0",
            booking_a.id
        )
        .fetch_one(&pool)
        .await
        .expect("count cancelled");
        assert_eq!(booking_a_failed, Some(4));

        let booking_b_row = sqlx::query!(
            r#"SELECT status::text AS "status!", attempts, last_error FROM notifications WHERE booking_id = $1"#,
            booking_b.id
        )
        .fetch_one(&pool)
        .await
        .expect("booking_b row");
        assert_eq!(booking_b_row.status, "failed");
        assert_eq!(booking_b_row.attempts, 0);
        assert!(
            booking_b_row
                .last_error
                .as_deref()
                .is_some_and(|msg| msg.contains("cancelled"))
        );

        fonnte_handle.abort();
        resend_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn process_due_notifications_enforces_batch_limit_of_20(pool: PgPool) {
        let base_start = Utc::now() + chrono::Duration::hours(48);
        for idx in 0..11 {
            let code = format!("NTLIM{:05}", idx);
            let booking = insert_test_booking_row(
                &pool,
                &code,
                base_start + chrono::Duration::hours(idx * 2),
                "confirmed",
            )
            .await;

            for channel in ["whatsapp", "email"] {
                let recipient = if channel == "whatsapp" {
                    "6281234567890"
                } else {
                    "budi@example.com"
                };
                sqlx::query!(
                    r#"
                    INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
                    VALUES ($1, $2::text::notification_channel, 'booking_confirmed', $3, now() - interval '1 second')
                    "#,
                    booking.id,
                    channel,
                    recipient,
                )
                .execute(&pool)
                .await
                .expect("insert due notification");
            }
        }

        let fonnte_responses = vec![
            (
                StatusCode::OK,
                r#"{"status": true, "id": ["ok"]}"#.to_string()
            );
            15
        ];
        let resend_responses = vec![(StatusCode::OK, r#"{"id": "ok"}"#.to_string()); 15];
        let (fonnte_url, _fonnte_reqs, fonnte_handle) =
            spawn_scripted_mock_provider("/send", fonnte_responses).await;
        let (resend_url, _resend_reqs, resend_handle) =
            spawn_scripted_mock_provider("/emails", resend_responses).await;

        let http = reqwest::Client::new();
        let fonnte = FonnteClient::with_base_url(http.clone(), fonnte_url, "fonnte-secret");
        let resend = ResendClient::with_base_url(
            http,
            resend_url,
            "resend-secret",
            "Studio Kami <no-reply@example.com>",
        );

        let batch1 = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("batch 1");
        assert_eq!(batch1.picked, 20);
        assert_eq!(batch1.sent, 20);

        let batch2 = process_due_notifications(&pool, &fonnte, &resend, "http://localhost:5173")
            .await
            .expect("batch 2");
        assert_eq!(batch2.picked, 2);
        assert_eq!(batch2.sent, 2);

        fonnte_handle.abort();
        resend_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn fetch_due_for_update_skips_locked_rows_across_concurrent_transactions(pool: PgPool) {
        let booking = insert_test_booking_row(
            &pool,
            "NTSKIP0001",
            Utc::now() + chrono::Duration::hours(48),
            "confirmed",
        )
        .await;

        sqlx::query!(
            r#"
            INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
            VALUES
                ($1, 'whatsapp', 'booking_confirmed', '6281234567890', now() - interval '1 second'),
                ($1, 'email', 'booking_confirmed', 'budi@example.com', now() - interval '1 second')
            "#,
            booking.id,
        )
        .execute(&pool)
        .await
        .expect("insert due notifications");

        let mut tx1 = pool.begin().await.expect("begin tx1");
        let locked_by_tx1 = db::notifications::fetch_due_for_update(&mut *tx1)
            .await
            .expect("tx1 fetch due");
        assert_eq!(locked_by_tx1.len(), 2);

        let mut tx2 = pool.begin().await.expect("begin tx2");
        let locked_by_tx2 = db::notifications::fetch_due_for_update(&mut *tx2)
            .await
            .expect("tx2 fetch due should skip locked rows");
        assert!(locked_by_tx2.is_empty());

        tx2.commit().await.expect("commit tx2");
        tx1.commit().await.expect("commit tx1");
    }
}
