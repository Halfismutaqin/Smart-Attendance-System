use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    Online,
    Offline,
    Maintenance,
}

#[model]
pub struct Device {
    pub id: i64,
    pub device_id: String,
    pub name: String,
    pub location: String,
    #[default]
    pub status: DeviceStatus,
    pub last_heartbeat_at: Option<Timestamp>,
    pub firmware_version: Option<String>,
    pub ip_address: Option<String>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub api_keys: HasMany<DeviceApiKey>,
    #[has_many]
    pub logs: HasMany<DeviceLog>,
}

#[factory(Device)]
pub struct DeviceFactory;

impl DeviceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Device> {
        let code = format!("ESP32-CAM-{:03}", fake.number(100..999));
        create!(Device {
            device_id: code,
            name: "Main Lobby Camera",
            location: "Building A - Entrance",
            status: DeviceStatus::Online,
            last_heartbeat_at: Some(laravel::now().timestamp()),
            firmware_version: Some("1.0.0".to_owned()),
            ip_address: Some("192.168.1.50".to_owned()),
            is_active: true,
        })
    }
}

#[model]
pub struct DeviceApiKey {
    pub id: i64,
    pub device_id: i64,
    pub name: String,
    pub key_prefix: String,
    #[serde(skip)]
    pub key_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub device: BelongsTo<Device>,
}

impl DeviceApiKey {
    pub fn is_valid_at(&self, now: Timestamp) -> bool {
        if self.revoked_at.is_some() {
            return false;
        }
        if let Some(expires_at) = self.expires_at
            && expires_at <= now
        {
            return false;
        }
        true
    }
}

#[model]
pub struct DeviceLog {
    pub id: i64,
    pub device_id: i64,
    #[default]
    pub level: String,
    pub event_type: String,
    pub message: String,
    pub metadata: Option<Value>,
    pub ip_address: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub device: BelongsTo<Device>,
}
