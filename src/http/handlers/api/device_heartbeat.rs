use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::devices as device_actions;
use crate::models::{Device, DeviceStatus};

#[laravel::input]
#[validate(anyone)]
pub struct HeartbeatInput {
    #[validate(required, max_length(64))]
    pub device_id: String,
    #[validate(max_length(64))]
    pub firmware_version: Option<String>,
    #[validate(max_length(64))]
    pub ip_address: Option<String>,
    pub rssi: Option<i32>,
    pub free_heap: Option<u64>,
}

pub async fn store(input: ValidRequest<HeartbeatInput>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let client_ip = request.ip().to_string();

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
                "Heartbeat ditolak: API key tidak valid atau dicabut.",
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

    let now = laravel::now().timestamp();
    let reported_ip = form.ip_address.clone().unwrap_or_else(|| client_ip.clone());
    let firmware = form
        .firmware_version
        .clone()
        .or_else(|| device.firmware_version.clone());

    update!(device {
        status: DeviceStatus::Online,
        last_heartbeat_at: Some(now),
        firmware_version: firmware,
        ip_address: Some(reported_ip.clone()),
    })
    .await?;

    device_actions::record_device_log(
        device.id,
        "info",
        "heartbeat",
        "Device heartbeat diterima.",
        Some(json!({
            "rssi": form.rssi,
            "free_heap": form.free_heap,
            "firmware_version": form.firmware_version,
        })),
        Some(reported_ip),
    )
    .await?;

    Ok(Json(json!({
        "success": true,
        "status": "online",
        "message": "Heartbeat recorded",
        "server_time": now.to_string(),
    }))
    .into_response())
}
