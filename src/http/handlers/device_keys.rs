use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::actions::devices as device_actions;
use crate::models::{Device, DeviceApiKey, User, UserPolicy};

#[laravel::input]
#[validate(authorize(UserPolicy::manage_devices))]
pub struct StoreDeviceKey {
    #[validate(required, max_length(120))]
    pub name: String,
}

pub async fn store(device: Device, inertia: Inertia, Valid(form): Valid<StoreDeviceKey>) -> laravel::Result<Response> {
    let generated = device_actions::generate_api_key(&device, &form.name).await?;

    device_actions::record_device_log(
        device.id,
        "info",
        "api_key_created",
        &format!("API key '{}' dibuat.", generated.record.name),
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
        .flash(
            "toast",
            "API key baru berhasil dibuat. Salin sekarang karena hanya ditampilkan sekali.",
        )
        .back()
        .into_response())
}

pub async fn destroy(Authenticated(actor): Authenticated<User>, mut key: DeviceApiKey) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::manage_devices, ()).await?;

    update!(key {
        revoked_at: Some(laravel::now().timestamp()),
    })
    .await?;

    device_actions::record_device_log(
        key.device_id,
        "warn",
        "api_key_revoked",
        &format!("API key '{}' ({}) dicabut.", key.name, key.key_prefix),
        None,
        None,
    )
    .await?;

    Ok(Redirect::back().with("status", "API key berhasil dicabut."))
}
