use laravel::auth::Authenticated;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::devices as device_actions;
use crate::models::{Device, DeviceApiKey, DeviceLog, DeviceStatus, Setting, User, UserPolicy};

#[laravel::input]
#[validate(authorize(UserPolicy::manage_devices))]
pub struct StoreDevice {
    #[validate(required, max_length(64), unique(Device::device_id))]
    pub device_id: String,
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, max_length(191))]
    pub location: String,
    #[validate(max_length(64))]
    pub firmware_version: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[laravel::input]
#[validate(authorize(UserPolicy::manage_devices))]
pub struct UpdateDevice {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, max_length(191))]
    pub location: String,
    #[validate(max_length(64))]
    pub firmware_version: Option<String>,
    pub status: DeviceStatus,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize)]
struct DeviceSummary {
    device: Device,
    effective_status: DeviceStatus,
    active_key_count: usize,
    api_keys: Vec<DeviceApiKey>,
}

pub async fn index(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::manage_devices, ()).await?;

    let offline_after = Setting::get_i64("device_offline_after_seconds", 180).await?;
    let now = laravel::now().timestamp();

    let devices = Device::query()
        .with(Device::api_keys)
        .order_by(Device::id.desc())
        .get()
        .await?;

    let recent_logs = DeviceLog::query()
        .with(DeviceLog::device)
        .order_by(DeviceLog::created_at.desc())
        .limit(50)
        .get()
        .await?;

    let summaries = devices
        .into_iter()
        .map(|device| {
            let effective_status = if device.status == DeviceStatus::Maintenance {
                DeviceStatus::Maintenance
            } else if let Some(hb) = device.last_heartbeat_at {
                let elapsed = hb.diff_in_seconds(&now);
                if elapsed <= offline_after && device.is_active {
                    DeviceStatus::Online
                } else {
                    DeviceStatus::Offline
                }
            } else {
                DeviceStatus::Offline
            };

            let api_keys = device.api_keys.as_ref().to_vec();
            let active_key_count = api_keys.iter().filter(|k| k.is_valid_at(now)).count();

            DeviceSummary {
                device,
                effective_status,
                active_key_count,
                api_keys,
            }
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "Devices/Index",
        props! {
            devices => summaries,
            recent_logs,
        },
    ))
}

pub async fn store(inertia: Inertia, Valid(form): Valid<StoreDevice>) -> laravel::Result<Response> {
    let device = create!(Device {
        device_id: &form.device_id,
        name: &form.name,
        location: &form.location,
        status: DeviceStatus::Offline,
        last_heartbeat_at: Option::<laravel::time::Timestamp>::None,
        firmware_version: form.firmware_version.clone(),
        ip_address: Option::<String>::None,
        is_active: form.is_active,
    })
    .await?;

    let generated = device_actions::generate_api_key(&device, "Primary ESP32-CAM Key").await?;
    device_actions::record_device_log(
        device.id,
        "info",
        "device_created",
        "Perangkat didaftarkan dan API key awal dibuat.",
        None,
        None,
    )
    .await?;

    Ok(inertia
        .flash(
            "generated_api_key",
            serde_json::json!({
                "device_id": device.device_id,
                "key_name": generated.record.name,
                "api_key": generated.plaintext,
            }),
        )
        .flash("toast", "Perangkat berhasil ditambahkan. Simpan API key sekarang.")
        .back()
        .into_response())
}

pub async fn update(mut device: Device, Valid(form): Valid<UpdateDevice>) -> laravel::Result<Redirect> {
    update!(device {
        name: &form.name,
        location: &form.location,
        firmware_version: form.firmware_version.clone(),
        status: form.status,
        is_active: form.is_active,
    })
    .await?;

    Ok(redirect!(index).with("status", "Perangkat berhasil diperbarui."))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    device: Device,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::manage_devices, ()).await?;
    device.delete().await?;

    Ok(redirect!(index).with("status", "Perangkat berhasil dihapus."))
}
