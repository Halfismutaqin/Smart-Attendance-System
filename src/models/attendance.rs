use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{AttendanceSchedule, Device, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AttendanceStatus {
    Present,
    Late,
    Absent,
    Holiday,
    Leave,
}

#[model(table = "attendance")]
pub struct Attendance {
    pub id: i64,
    pub user_id: i64,
    pub device_id: Option<i64>,
    pub schedule_id: Option<i64>,
    pub attendance_date: Date,
    pub check_in_at: Option<Timestamp>,
    pub check_out_at: Option<Timestamp>,
    #[default]
    pub status: AttendanceStatus,
    #[default]
    pub late_minutes: i32,
    pub check_in_confidence: Option<f64>,
    pub check_out_confidence: Option<f64>,
    pub check_in_photo_path: Option<String>,
    pub check_out_photo_path: Option<String>,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub device: BelongsTo<Option<Device>>,
    #[belongs_to(foreign_key = "schedule_id")]
    pub schedule: BelongsTo<Option<AttendanceSchedule>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AttendanceEventType {
    CheckIn,
    CheckOut,
    DuplicateBlocked,
    UnknownFace,
    NoFace,
    MultipleFaces,
    ScheduleRejected,
    LivenessFailed,
    Error,
}

#[model]
pub struct AttendanceLog {
    pub id: i64,
    pub idempotency_key: Option<String>,
    pub device_id: Option<i64>,
    pub user_id: Option<i64>,
    pub attendance_id: Option<i64>,
    pub event_type: AttendanceEventType,
    pub similarity_score: Option<f64>,
    pub threshold_used: Option<f64>,
    pub model_version: Option<String>,
    pub captured_at: Timestamp,
    pub proof_image_path: Option<String>,
    pub request_metadata: Option<Value>,
    pub message: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub device: BelongsTo<Option<Device>>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub attendance: BelongsTo<Option<Attendance>>,
}
