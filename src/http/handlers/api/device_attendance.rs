use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::attendance as attendance_actions;
use crate::actions::devices as device_actions;
use crate::models::{Device, DeviceStatus, Setting};
use crate::services::face_recognition::FaceRecognitionService;

#[laravel::input]
#[validate(anyone)]
pub struct DeviceAttendanceInput {
    #[validate(required, max_length(64))]
    pub device_id: String,
    #[validate(required, max_length(64))]
    pub timestamp: String,
    #[validate(required, max_kilobytes(5120))]
    pub image: UploadedFile,
}

pub async fn store(
    face_service: Inject<FaceRecognitionService>,
    input: ValidRequest<DeviceAttendanceInput>,
) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let client_ip = request.ip().to_string();

    // 1. Device API key validation
    let Some(raw_key) = request.header("x-device-key") else {
        return Ok((
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "success": false,
                "status": "unauthorized",
                "message": "Missing X-Device-Key header"
            })),
        )
            .into_response());
    };

    let Some((mut device, _key)) =
        device_actions::authenticate_device(&form.device_id, raw_key).await?
    else {
        if let Some(existing) = Device::first_where(Device::device_id.eq(&form.device_id)).await? {
            let _ = device_actions::record_device_log(
                existing.id,
                "warn",
                "auth_failed",
                "Attendance request ditolak: API key tidak valid.",
                None,
                Some(client_ip),
            )
            .await;
        }
        return Ok((
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "success": false,
                "status": "unauthorized",
                "message": "Invalid or revoked device credentials"
            })),
        )
            .into_response());
    };

    // 2. Request timestamp & replay protection validation
    let Ok(captured_at) = form.timestamp.trim().parse::<Timestamp>() else {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "success": false,
                "status": "invalid_timestamp",
                "message": "Timestamp must be valid ISO-8601 / RFC3339 with timezone offset"
            })),
        )
            .into_response());
    };

    let now = laravel::now().timestamp();
    let replay_window = Setting::get_i64("device_replay_window_seconds", 300).await?;
    let drift = (now.as_second() - captured_at.as_second()).abs();
    if drift > replay_window {
        let _ = device_actions::record_device_log(
            device.id,
            "warn",
            "replay_rejected",
            &format!("Timestamp drift {drift}s melebihi batas {replay_window}s."),
            Some(json!({ "timestamp": form.timestamp, "drift_seconds": drift })),
            Some(client_ip),
        )
        .await;

        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "success": false,
                "status": "replay_rejected",
                "message": "Timestamp outside allowed replay protection window"
            })),
        )
            .into_response());
    }

    // Update device online status & heartbeat
    update!(device {
        status: DeviceStatus::Online,
        last_heartbeat_at: Some(now),
        ip_address: Some(client_ip.clone()),
    })
    .await?;

    let idempotency_key = request
        .header("x-idempotency-key")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(128).collect::<String>());

    let image_bytes = form.image.bytes().await?.to_vec();

    // 3-9. Image validation, face recognition, schedule check & transactional persistence
    let outcome = attendance_actions::process_device_capture(
        &device,
        captured_at,
        idempotency_key,
        image_bytes,
        client_ip.clone(),
        &face_service,
    )
    .await?;

    let _ = device_actions::record_device_log(
        device.id,
        if outcome.body.success { "info" } else { "warn" },
        "attendance_request",
        &format!(
            "Attendance status='{}': {}",
            outcome.body.status, outcome.body.message
        ),
        None,
        Some(client_ip),
    )
    .await;

    Ok((outcome.http_status, Json(outcome.body)).into_response())
}
