use laravel::db::seeder;
use laravel::model::create;
use laravel::time::civil::Time;

use crate::models::{
    AttendanceSchedule, Device, DeviceStatus, Setting, User, UserProfile, UserRole,
};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let admin = match User::first_where(User::email.eq("admin@smartattendance.local")).await? {
        Some(existing) => existing,
        None => {
            let user = create!(User {
                name: "System Administrator",
                email: "admin@smartattendance.local",
                role: UserRole::Admin,
                is_active: true,
                email_verified_at: Some(laravel::now().timestamp()),
                password: "password",
            })
            .await?;

            create!(UserProfile {
                user_id: user.id,
                employee_number: "ADM-001",
                full_name: "System Administrator",
                department: "IT & Operations",
                position: "System Administrator",
                phone: Option::<String>::None,
                avatar_path: Option::<String>::None,
            })
            .await?;

            user
        }
    };

    if AttendanceSchedule::first_where(AttendanceSchedule::code.eq("REG-01"))
        .await?
        .is_none()
    {
        create!(AttendanceSchedule {
            code: "REG-01",
            name: "Regular Office Hours",
            work_days: 31, // Mon-Fri
            check_in_start: Time::constant(6, 0, 0, 0),
            check_in_time: Time::constant(8, 0, 0, 0),
            late_tolerance_minutes: 15,
            check_out_start: Time::constant(16, 0, 0, 0),
            check_out_time: Time::constant(17, 0, 0, 0),
            check_out_end: Time::constant(22, 0, 0, 0),
            duplicate_cooldown_seconds: 300,
            is_default: true,
            is_active: true,
        })
        .await?;
    }

    if Device::first_where(Device::device_id.eq("ESP32-CAM-001"))
        .await?
        .is_none()
    {
        create!(Device {
            device_id: "ESP32-CAM-001",
            name: "Main Lobby Camera",
            location: "Gedung Utama - Lantai 1",
            status: DeviceStatus::Offline,
            last_heartbeat_at: Option::<laravel::time::Timestamp>::None,
            firmware_version: Some("1.0.0".to_owned()),
            ip_address: Option::<String>::None,
            is_active: true,
        })
        .await?;
    }

    seed_default_settings(Some(admin.id)).await?;

    Ok(())
}

pub async fn seed_default_settings(updated_by: Option<i64>) -> laravel::Result<()> {
    let defaults = [
        (
            "face_similarity_threshold",
            "0.40",
            "float",
            "face_recognition",
            "Minimum cosine similarity required to match a face",
        ),
        (
            "face_detection_threshold",
            "0.65",
            "float",
            "face_recognition",
            "Minimum confidence score for face detection",
        ),
        (
            "face_model_version",
            "yunet_2023mar+sface_2021dec:v1",
            "string",
            "face_recognition",
            "Active ONNX model version tag for face embeddings",
        ),
        (
            "reject_multiple_faces",
            "true",
            "boolean",
            "face_recognition",
            "Reject attendance capture if more than one face is detected",
        ),
        (
            "liveness_check_enabled",
            "true",
            "boolean",
            "security",
            "Enable passive image quality & anti-spoofing heuristics",
        ),
        (
            "liveness_min_sharpness",
            "15.0",
            "float",
            "security",
            "Minimum Laplacian sharpness score for passive liveness check",
        ),
        (
            "duplicate_cooldown_seconds",
            "300",
            "integer",
            "attendance",
            "Minimum seconds between check-in and check-out to prevent accidental duplicate scans",
        ),
        (
            "device_replay_window_seconds",
            "300",
            "integer",
            "security",
            "Maximum allowed timestamp drift in seconds for device requests",
        ),
        (
            "device_offline_after_seconds",
            "180",
            "integer",
            "devices",
            "Mark device offline if no heartbeat received within this duration",
        ),
        (
            "attendance_timezone",
            "Asia/Jakarta",
            "string",
            "general",
            "IANA timezone used for attendance schedule evaluation",
        ),
    ];

    for (key, value, value_type, group, description) in defaults {
        if Setting::first_where(Setting::key.eq(key)).await?.is_none() {
            create!(Setting {
                key,
                value,
                value_type,
                group,
                description: Some(description.to_owned()),
                updated_by,
            })
            .await?;
        }
    }

    Ok(())
}
