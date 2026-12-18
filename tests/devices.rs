use app::actions::devices as device_actions;
use app::models::{Device, DeviceApiKey, DeviceLog, DeviceStatus, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn admin_can_register_device_and_authenticate_heartbeat(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/devices")
        .acting_as(&admin)
        .form([
            ("device_id", "ESP32-LOBBY-01"),
            ("name", "Lobby Gate"),
            ("location", "Lantai 1"),
            ("firmware_version", "1.0.0"),
            ("is_active", "true"),
        ])
        .await
        .assert_redirect();

    let device = Device::first_where(Device::device_id.eq("ESP32-LOBBY-01"))
        .await?
        .expect("device created");
    let keys = DeviceApiKey::query()
        .filter(DeviceApiKey::device_id.eq(device.id))
        .get()
        .await?;
    assert_eq!(keys.len(), 1);

    let generated = device_actions::generate_api_key(&device, "Firmware Key").await?;

    // Missing header -> 401
    app.post("/api/v1/device/heartbeat")
        .json(json!({
            "device_id": "ESP32-LOBBY-01",
            "firmware_version": "1.1.0"
        }))
        .await
        .assert_unauthorized();

    // Valid key -> 200 and updates status + last_heartbeat_at + logs
    app.post("/api/v1/device/heartbeat")
        .header("x-device-key", &generated.plaintext)
        .json(json!({
            "device_id": "ESP32-LOBBY-01",
            "firmware_version": "1.1.0",
            "ip_address": "192.168.1.44",
            "rssi": -55
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "success": true,
            "status": "online"
        }));

    let updated = Device::find_or_fail(device.id).await?;
    assert_eq!(updated.status, DeviceStatus::Online);
    assert_eq!(updated.firmware_version.as_deref(), Some("1.1.0"));
    assert!(updated.last_heartbeat_at.is_some());

    let logs = DeviceLog::query()
        .filter(DeviceLog::device_id.eq(device.id))
        .filter(DeviceLog::event_type.eq("heartbeat"))
        .count()
        .await?;
    assert_eq!(logs, 1);

    // Revoke key -> subsequent heartbeat is 401
    app.delete(format!("/device-keys/{}", generated.record.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.post("/api/v1/device/heartbeat")
        .header("x-device-key", &generated.plaintext)
        .json(json!({ "device_id": "ESP32-LOBBY-01" }))
        .await
        .assert_unauthorized();

    Ok(())
}
