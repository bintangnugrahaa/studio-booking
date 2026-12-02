use chrono::{DateTime, Utc};

use crate::models::NotificationType;
use crate::util::time::{format_wib_date_id, format_wib_time_range};

/// Input data required to render WhatsApp and email notification templates.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // Consumed by notification delivery job (T4-04) and unit/manual tests.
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
#[allow(dead_code)] // Consumed by notification delivery job (T4-04) and unit/manual tests.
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
#[allow(dead_code)] // Consumed by notification delivery job (T4-04) and unit/manual tests.
pub fn render_whatsapp_message(
    kind: NotificationType,
    input: &NotificationTemplateInput<'_>,
) -> String {
    let copy = copy_for(kind);
    let details = format_details(input);
    render_plain_message(&copy, &details, true)
}

/// Render subject, HTML, and plain-text email content for the given notification type.
#[allow(dead_code)] // Consumed by notification delivery job (T4-04) and unit/manual tests.
pub fn render_email(
    kind: NotificationType,
    input: &NotificationTemplateInput<'_>,
) -> RenderedEmail {
    let copy = copy_for(kind);
    let details = format_details(input);
    render_email_from_parts(&copy, &details)
}

/// Render both WhatsApp and email templates in one pass.
#[allow(dead_code)] // Consumed by unit/manual tests and future notification senders.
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use chrono::{TimeZone, Utc};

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
}
