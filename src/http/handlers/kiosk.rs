use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::attendance as attendance_actions;
use crate::http::handlers::attendance as attendance_handlers;
use crate::models::{
    Attendance, AttendanceEventType, AttendanceLog, AttendanceStatus, Device, DeviceStatus,
    Setting, User, UserPolicy,
};
use crate::services::face_recognition::FaceRecognitionService;

#[laravel::input]
#[validate(anyone)]
pub struct KioskScanInput {
    pub device_code: Option<String>,
    pub image: Option<UploadedFile>,
    pub image_base64: Option<String>,
    #[serde(default)]
    pub auto_scan: bool,
}

#[laravel::input]
#[validate(authorize(UserPolicy::view_any))]
pub struct ManualAttendanceInput {
    #[validate(exists(User::id))]
    pub user_id: i64,
    pub attendance_date: Date,
    #[validate(required, one_of(["check_in", "check_out", "leave"]))]
    pub action_type: String,
    pub status: Option<AttendanceStatus>,
    #[validate(max_length(500))]
    pub notes: Option<String>,
}

async fn ensure_tablet_kiosk_device(requested_code: Option<&str>) -> laravel::Result<Device> {
    if let Some(code) = requested_code.map(str::trim).filter(|s| !s.is_empty())
        && let Some(device) = Device::first_where(Device::device_id.eq(code)).await?
        && device.is_active
    {
        return Ok(device);
    }

    if let Some(existing) = Device::first_where(Device::device_id.eq("TABLET-KIOSK-001")).await? {
        return Ok(existing);
    }

    create!(Device {
        device_id: "TABLET-KIOSK-001",
        name: "Tablet Kiosk Absensi",
        location: "Pintu Masuk Utama",
        status: DeviceStatus::Online,
        last_heartbeat_at: Some(laravel::now().timestamp()),
        firmware_version: Some("tablet-web-1.0".to_owned()),
        ip_address: Some("127.0.0.1".to_owned()),
        is_active: true,
    })
    .await
}

pub async fn index() -> laravel::Result<Page> {
    let tz_name = Setting::get_string("attendance_timezone", "Asia/Jakarta").await?;
    let today = laravel::now()
        .in_tz(&tz_name)
        .map(|z| z.date())
        .unwrap_or_else(|_| laravel::time::today());

    let device = ensure_tablet_kiosk_device(None).await?;

    Ok(inertia::render(
        "Kiosk/Index",
        props! {
            device_code => device.device_id,
            device_name => device.name,
            device_location => device.location,
            today => today.to_string(),
            timezone => tz_name,
        },
    ))
}

pub async fn scan(
    face_service: Inject<FaceRecognitionService>,
    input: ValidRequest<KioskScanInput>,
) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let client_ip = request.ip().to_string();

    let image_bytes = if let Some(file) = form.image {
        file.bytes().await?.to_vec()
    } else if let Some(encoded) = form.image_base64 {
        let trimmed = encoded.trim();
        let payload = trimmed
            .split_once(",")
            .map(|(_, b64)| b64)
            .unwrap_or(trimmed);
        match BASE64.decode(payload) {
            Ok(bytes) => bytes,
            Err(_) => {
                return Ok((
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({
                        "success": false,
                        "status": "invalid_image",
                        "message": "Format gambar kamera tidak valid."
                    })),
                )
                    .into_response());
            }
        }
    } else {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "success": false,
                "status": "invalid_image",
                "message": "Gambar wajah belum diambil."
            })),
        )
            .into_response());
    };

    let mut device = ensure_tablet_kiosk_device(form.device_code.as_deref()).await?;
    let now = laravel::now().timestamp();
    update!(device {
        status: DeviceStatus::Online,
        last_heartbeat_at: Some(now),
        ip_address: Some(client_ip.clone()),
    })
    .await?;

    // Avoid spamming attendance_logs with idle no_face events during continuous tablet auto-scan
    let log_no_face = !form.auto_scan;
    let outcome = attendance_actions::process_capture_with_options(
        &device,
        now,
        None,
        image_bytes,
        client_ip,
        &face_service,
        log_no_face,
    )
    .await?;

    Ok((outcome.http_status, Json(outcome.body)).into_response())
}

pub async fn manual_store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<ManualAttendanceInput>,
) -> laravel::Result<Redirect> {
    let target = User::find_or_fail(form.user_id).await?;
    if !target.is_active {
        invalid!(user_id => "Pengguna tidak aktif.");
    }

    let now = laravel::now().timestamp();
    let schedule =
        attendance_actions::resolve_schedule_for_user(target.id, form.attendance_date).await?;

    db::transaction(async |_| {
        let existing = Attendance::query()
            .filter(Attendance::user_id.eq(target.id))
            .filter(Attendance::attendance_date.eq(form.attendance_date))
            .first()
            .await?;

        let note_text = form.notes.clone().or_else(|| {
            Some(format!(
                "Absen manual oleh {} ({})",
                actor.name, form.action_type
            ))
        });

        match form.action_type.as_str() {
            "check_in" => {
                let status = form.status.unwrap_or(AttendanceStatus::Present);
                let attendance = match existing {
                    Some(mut row) => {
                        update!(row {
                            check_in_at: Some(now),
                            status,
                            notes: note_text.clone(),
                        })
                        .await?;
                        row
                    }
                    None => {
                        create!(Attendance {
                            user_id: target.id,
                            device_id: Option::<i64>::None,
                            schedule_id: schedule.as_ref().map(|s| s.id),
                            attendance_date: form.attendance_date,
                            check_in_at: Some(now),
                            check_out_at: Option::<Timestamp>::None,
                            status,
                            late_minutes: 0,
                            check_in_confidence: Option::<f64>::None,
                            check_out_confidence: Option::<f64>::None,
                            check_in_photo_path: Option::<String>::None,
                            check_out_photo_path: Option::<String>::None,
                            notes: note_text.clone(),
                        })
                        .await?
                    }
                };

                create!(AttendanceLog {
                    idempotency_key: Option::<String>::None,
                    device_id: Option::<i64>::None,
                    user_id: Some(target.id),
                    attendance_id: Some(attendance.id),
                    event_type: AttendanceEventType::CheckIn,
                    similarity_score: Option::<f64>::None,
                    threshold_used: Option::<f64>::None,
                    model_version: Some("manual".to_owned()),
                    captured_at: now,
                    proof_image_path: Option::<String>::None,
                    request_metadata: Some(
                        json!({ "manual_by": actor.id, "actor_name": actor.name }),
                    ),
                    message: format!("Check-in manual oleh {}.", actor.name),
                })
                .await?;
            }
            "check_out" => {
                let attendance = match existing {
                    Some(mut row) => {
                        update!(row {
                            check_out_at: Some(now),
                            notes: note_text.clone().or_else(|| row.notes.clone()),
                        })
                        .await?;
                        row
                    }
                    None => {
                        create!(Attendance {
                            user_id: target.id,
                            device_id: Option::<i64>::None,
                            schedule_id: schedule.as_ref().map(|s| s.id),
                            attendance_date: form.attendance_date,
                            check_in_at: Some(now),
                            check_out_at: Some(now),
                            status: form.status.unwrap_or(AttendanceStatus::Present),
                            late_minutes: 0,
                            check_in_confidence: Option::<f64>::None,
                            check_out_confidence: Option::<f64>::None,
                            check_in_photo_path: Option::<String>::None,
                            check_out_photo_path: Option::<String>::None,
                            notes: note_text.clone(),
                        })
                        .await?
                    }
                };

                create!(AttendanceLog {
                    idempotency_key: Option::<String>::None,
                    device_id: Option::<i64>::None,
                    user_id: Some(target.id),
                    attendance_id: Some(attendance.id),
                    event_type: AttendanceEventType::CheckOut,
                    similarity_score: Option::<f64>::None,
                    threshold_used: Option::<f64>::None,
                    model_version: Some("manual".to_owned()),
                    captured_at: now,
                    proof_image_path: Option::<String>::None,
                    request_metadata: Some(
                        json!({ "manual_by": actor.id, "actor_name": actor.name }),
                    ),
                    message: format!("Check-out manual oleh {}.", actor.name),
                })
                .await?;
            }
            _ => {
                let attendance = match existing {
                    Some(mut row) => {
                        update!(row {
                            status: AttendanceStatus::Leave,
                            notes: note_text.clone(),
                        })
                        .await?;
                        row
                    }
                    None => {
                        create!(Attendance {
                            user_id: target.id,
                            device_id: Option::<i64>::None,
                            schedule_id: schedule.as_ref().map(|s| s.id),
                            attendance_date: form.attendance_date,
                            check_in_at: Option::<Timestamp>::None,
                            check_out_at: Option::<Timestamp>::None,
                            status: AttendanceStatus::Leave,
                            late_minutes: 0,
                            check_in_confidence: Option::<f64>::None,
                            check_out_confidence: Option::<f64>::None,
                            check_in_photo_path: Option::<String>::None,
                            check_out_photo_path: Option::<String>::None,
                            notes: note_text.clone(),
                        })
                        .await?
                    }
                };

                create!(AttendanceLog {
                    idempotency_key: Option::<String>::None,
                    device_id: Option::<i64>::None,
                    user_id: Some(target.id),
                    attendance_id: Some(attendance.id),
                    event_type: AttendanceEventType::CheckIn,
                    similarity_score: Option::<f64>::None,
                    threshold_used: Option::<f64>::None,
                    model_version: Some("manual".to_owned()),
                    captured_at: now,
                    proof_image_path: Option::<String>::None,
                    request_metadata: Some(json!({ "manual_by": actor.id, "kind": "leave" })),
                    message: format!("Izin/cuti dicatat manual oleh {}.", actor.name),
                })
                .await?;
            }
        }

        Ok(())
    })
    .await?;

    Ok(redirect!(attendance_handlers::index).with(
        "status",
        format!(
            "Absen manual ({}) untuk {} berhasil dicatat.",
            form.action_type, target.name
        ),
    ))
}
