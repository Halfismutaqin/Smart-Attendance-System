use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Setting, User, UserPolicy};
use crate::seeders::seed_default_settings;

#[laravel::input]
#[validate(authorize(UserPolicy::manage_settings))]
pub struct UpdateSettings {
    #[validate(min_value(0.1), max_value(0.99))]
    pub face_similarity_threshold: f64,
    #[validate(min_value(0.1), max_value(0.99))]
    pub face_detection_threshold: f64,
    #[validate(required, max_length(64))]
    pub face_model_version: String,
    #[serde(default)]
    pub reject_multiple_faces: bool,
    #[serde(default)]
    pub liveness_check_enabled: bool,
    #[validate(min_value(0.0), max_value(500.0))]
    pub liveness_min_sharpness: f64,
    #[validate(min_value(0), max_value(7200))]
    pub duplicate_cooldown_seconds: i64,
    #[validate(min_value(30), max_value(3600))]
    pub device_replay_window_seconds: i64,
    #[validate(min_value(30), max_value(86400))]
    pub device_offline_after_seconds: i64,
    #[validate(required, max_length(64))]
    pub attendance_timezone: String,
}

pub async fn index(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::manage_settings, ()).await?;
    seed_default_settings(Some(actor.id)).await?;

    let settings = Setting::query()
        .order_by(Setting::group)
        .order_by(Setting::key)
        .get()
        .await?;

    Ok(inertia::render("Settings/Index", props! { settings }))
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<UpdateSettings>,
) -> laravel::Result<Redirect> {
    let entries = [
        (
            "face_similarity_threshold",
            format!("{:.2}", form.face_similarity_threshold),
            "float",
            "face_recognition",
        ),
        (
            "face_detection_threshold",
            format!("{:.2}", form.face_detection_threshold),
            "float",
            "face_recognition",
        ),
        (
            "face_model_version",
            form.face_model_version.clone(),
            "string",
            "face_recognition",
        ),
        (
            "reject_multiple_faces",
            form.reject_multiple_faces.to_string(),
            "boolean",
            "face_recognition",
        ),
        (
            "liveness_check_enabled",
            form.liveness_check_enabled.to_string(),
            "boolean",
            "security",
        ),
        (
            "liveness_min_sharpness",
            format!("{:.1}", form.liveness_min_sharpness),
            "float",
            "security",
        ),
        (
            "duplicate_cooldown_seconds",
            form.duplicate_cooldown_seconds.to_string(),
            "integer",
            "attendance",
        ),
        (
            "device_replay_window_seconds",
            form.device_replay_window_seconds.to_string(),
            "integer",
            "security",
        ),
        (
            "device_offline_after_seconds",
            form.device_offline_after_seconds.to_string(),
            "integer",
            "devices",
        ),
        (
            "attendance_timezone",
            form.attendance_timezone.clone(),
            "string",
            "general",
        ),
    ];

    for (key, value, value_type, group) in entries {
        if let Some(mut existing) = Setting::first_where(Setting::key.eq(key)).await? {
            update!(existing {
                value,
                updated_by: Some(actor.id),
            })
            .await?;
        } else {
            create!(Setting {
                key,
                value,
                value_type,
                group,
                description: Option::<String>::None,
                updated_by: Some(actor.id),
            })
            .await?;
        }
    }

    Ok(redirect!(index).with("status", "Pengaturan sistem berhasil disimpan."))
}
