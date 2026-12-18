use laravel::model::{create, update};
use laravel::time::Timestamp;
use rand::RngCore;
use serde_json::Value;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::models::{Device, DeviceApiKey, DeviceLog};

pub struct GeneratedApiKey {
    pub record: DeviceApiKey,
    pub plaintext: String,
}

pub fn hash_api_key(raw_key: &str) -> String {
    let digest = Sha256::digest(raw_key.as_bytes());
    hex::encode(digest)
}

pub async fn generate_api_key(device: &Device, name: &str) -> laravel::Result<GeneratedApiKey> {
    let mut random_bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut random_bytes);
    let secret_hex = hex::encode(random_bytes);
    let plaintext = format!("sas_dev_{secret_hex}");
    let key_prefix = plaintext.chars().take(16).collect::<String>();
    let key_hash = hash_api_key(&plaintext);

    let record = create!(DeviceApiKey {
        device_id: device.id,
        name,
        key_prefix,
        key_hash,
        last_used_at: Option::<Timestamp>::None,
        expires_at: Option::<Timestamp>::None,
        revoked_at: Option::<Timestamp>::None,
    })
    .await?;

    Ok(GeneratedApiKey { record, plaintext })
}

pub async fn authenticate_device(
    device_code: &str,
    raw_api_key: &str,
) -> laravel::Result<Option<(Device, DeviceApiKey)>> {
    let Some(device) = Device::first_where(Device::device_id.eq(device_code)).await? else {
        return Ok(None);
    };

    if !device.is_active {
        return Ok(None);
    }

    let provided_hash = hash_api_key(raw_api_key);
    let keys = DeviceApiKey::query()
        .filter(DeviceApiKey::device_id.eq(device.id))
        .filter(DeviceApiKey::revoked_at.is_null())
        .get()
        .await?;

    let now = laravel::now().timestamp();
    for mut key in keys {
        if !key.is_valid_at(now) {
            continue;
        }
        let matches: bool = key.key_hash.as_bytes().ct_eq(provided_hash.as_bytes()).into();
        if matches {
            update!(key {
                last_used_at: Some(now)
            })
            .await?;
            return Ok(Some((device, key)));
        }
    }

    Ok(None)
}

pub async fn record_device_log(
    device_id: i64,
    level: &str,
    event_type: &str,
    message: &str,
    metadata: Option<Value>,
    ip_address: Option<String>,
) -> laravel::Result<DeviceLog> {
    create!(DeviceLog {
        device_id,
        level,
        event_type,
        message,
        metadata,
        ip_address,
    })
    .await
}
