use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::civil::{Date, Time};
use laravel::time::{Timestamp, ZonedDateTime};
use serde::Serialize;
use serde_json::json;

use crate::models::{
    Attendance, AttendanceEventType, AttendanceLog, AttendanceSchedule,
    AttendanceScheduleAssignment, AttendanceStatus, Device, FaceProfile, Holiday, Setting, User,
    UserProfile,
};
use crate::services::face_recognition::{
    ExtractionOptions, FaceRecognitionError, FaceRecognitionService, MatchCandidate,
    find_best_match,
};

#[derive(Debug, Serialize)]
pub struct DeviceAttendanceResponse {
    pub success: bool,
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<DeviceAttendanceData>,
}

#[derive(Debug, Serialize)]
pub struct DeviceAttendanceData {
    pub user_name: String,
    pub attendance_type: String,
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub late_minutes: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub similarity: Option<f64>,
}

pub struct AttendanceProcessResult {
    pub http_status: StatusCode,
    pub body: DeviceAttendanceResponse,
}

pub async fn resolve_schedule_for_user(
    user_id: i64,
    date: Date,
) -> laravel::Result<Option<AttendanceSchedule>> {
    let assignments = AttendanceScheduleAssignment::query()
        .with(AttendanceScheduleAssignment::schedule)
        .filter(AttendanceScheduleAssignment::user_id.eq(user_id))
        .filter(AttendanceScheduleAssignment::effective_from.le(date))
        .order_by(AttendanceScheduleAssignment::effective_from.desc())
        .get()
        .await?;

    for assignment in assignments {
        let within_end = assignment.effective_to.is_none_or(|end| date <= end);
        if within_end {
            let schedule = &*assignment.schedule;
            if schedule.is_active {
                return Ok(Some(schedule.clone()));
            }
        }
    }

    let default_schedule = AttendanceSchedule::query()
        .filter(AttendanceSchedule::is_default.eq(true))
        .filter(AttendanceSchedule::is_active.eq(true))
        .first()
        .await?;

    if default_schedule.is_some() {
        return Ok(default_schedule);
    }

    AttendanceSchedule::query()
        .filter(AttendanceSchedule::is_active.eq(true))
        .order_by(AttendanceSchedule::id)
        .first()
        .await
}

fn time_to_seconds(t: Time) -> i32 {
    i32::from(t.hour()) * 3600 + i32::from(t.minute()) * 60 + i32::from(t.second())
}

fn format_in_timezone(ts: Timestamp, tz_name: &str) -> String {
    match ts.in_tz(tz_name) {
        Ok(zoned) => zoned.format("%Y-%m-%dT%H:%M:%S%:z"),
        Err(_) => ts.to_string(),
    }
}

pub async fn process_device_capture(
    device: &Device,
    captured_at: Timestamp,
    idempotency_key: Option<String>,
    image_bytes: Vec<u8>,
    client_ip: String,
    face_service: &FaceRecognitionService,
) -> laravel::Result<AttendanceProcessResult> {
    process_capture_with_options(
        device,
        captured_at,
        idempotency_key,
        image_bytes,
        client_ip,
        face_service,
        true,
    )
    .await
}

pub async fn process_capture_with_options(
    device: &Device,
    captured_at: Timestamp,
    idempotency_key: Option<String>,
    image_bytes: Vec<u8>,
    client_ip: String,
    face_service: &FaceRecognitionService,
    log_no_face: bool,
) -> laravel::Result<AttendanceProcessResult> {
    let tz_name = Setting::get_string("attendance_timezone", "Asia/Jakarta").await?;
    let threshold = Setting::get_f64("face_similarity_threshold", 0.40).await?;
    let detection_threshold = Setting::get_f64("face_detection_threshold", 0.65).await? as f32;
    let reject_multiple = Setting::get_bool("reject_multiple_faces", true).await?;
    let liveness_enabled = Setting::get_bool("liveness_check_enabled", true).await?;
    let liveness_min_sharpness = Setting::get_f64("liveness_min_sharpness", 15.0).await?;
    let global_cooldown = Setting::get_i64("duplicate_cooldown_seconds", 300).await?;

    // Idempotency replay check
    if let Some(ref key) = idempotency_key
        && let Some(prev) = AttendanceLog::first_where(AttendanceLog::idempotency_key.eq(key)).await?
        && matches!(
            prev.event_type,
            AttendanceEventType::CheckIn | AttendanceEventType::CheckOut
        )
    {
        let user_name = match prev.user_id {
            Some(uid) => User::find(uid)
                .await?
                .map(|u| u.name)
                .unwrap_or_else(|| "Unknown".to_owned()),
            None => "Unknown".to_owned(),
        };
        let attendance_type = if prev.event_type == AttendanceEventType::CheckIn {
            "check_in"
        } else {
            "check_out"
        };
        let status_str = match prev.attendance_id {
            Some(aid) => Attendance::find(aid)
                .await?
                .map(|a| format_status(a.status))
                .unwrap_or_else(|| "present".to_owned()),
            None => "present".to_owned(),
        };

        return Ok(AttendanceProcessResult {
            http_status: StatusCode::OK,
            body: DeviceAttendanceResponse {
                success: true,
                status: status_str,
                message: "Attendance already processed (idempotent replay)".to_owned(),
                data: Some(DeviceAttendanceData {
                    user_name,
                    attendance_type: attendance_type.to_owned(),
                    timestamp: format_in_timezone(prev.captured_at, &tz_name),
                    late_minutes: None,
                    similarity: prev.similarity_score,
                }),
            },
        });
    }

    let options = ExtractionOptions {
        detection_threshold,
        reject_multiple_faces: reject_multiple,
        liveness_check_enabled: liveness_enabled,
        liveness_min_sharpness,
    };

    let extracted = match face_service.extract_face(image_bytes.clone(), options).await {
        Ok(ext) => ext,
        Err(err) => {
            let (event_type, status_code, status_label) = match &err {
                FaceRecognitionError::InvalidImageSize
                | FaceRecognitionError::UnsupportedImageFormat
                | FaceRecognitionError::DecodeFailed(_)
                | FaceRecognitionError::InvalidImageDimensions => (
                    AttendanceEventType::Error,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "invalid_image",
                ),
                FaceRecognitionError::NoFaceDetected => (
                    AttendanceEventType::NoFace,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "no_face",
                ),
                FaceRecognitionError::MultipleFacesDetected(_) => (
                    AttendanceEventType::MultipleFaces,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "multiple_faces",
                ),
                FaceRecognitionError::LivenessCheckFailed { .. } => (
                    AttendanceEventType::LivenessFailed,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "liveness_failed",
                ),
                FaceRecognitionError::ModelUnavailable(_)
                | FaceRecognitionError::InferenceFailed(_) => (
                    AttendanceEventType::Error,
                    StatusCode::SERVICE_UNAVAILABLE,
                    "engine_error",
                ),
            };

            let should_log = log_no_face || !matches!(err, FaceRecognitionError::NoFaceDetected);
            if should_log {
                let _ = create!(AttendanceLog {
                    idempotency_key: idempotency_key.clone(),
                    device_id: Some(device.id),
                    user_id: Option::<i64>::None,
                    attendance_id: Option::<i64>::None,
                    event_type,
                    similarity_score: Option::<f64>::None,
                    threshold_used: Some(threshold),
                    model_version: Some(face_service.model_version()),
                    captured_at,
                    proof_image_path: Option::<String>::None,
                    request_metadata: Some(json!({ "ip": client_ip, "device_code": device.device_id })),
                    message: err.to_string(),
                })
                .await;
            }

            return Ok(AttendanceProcessResult {
                http_status: status_code,
                body: DeviceAttendanceResponse {
                    success: false,
                    status: status_label.to_owned(),
                    message: err.to_string(),
                    data: None,
                },
            });
        }
    };

    let active_profiles = FaceProfile::query()
        .filter(FaceProfile::is_active.eq(true))
        .filter(FaceProfile::model_version.eq(&extracted.model_version))
        .get()
        .await?;

    let candidates: Vec<MatchCandidate<'_>> = active_profiles
        .iter()
        .map(|p| MatchCandidate {
            user_id: p.user_id,
            model_version: p.model_version.as_str(),
            embedding: p.centroid_embedding.as_slice(),
        })
        .collect();

    let Some(matched) = find_best_match(
        &extracted.embedding,
        &extracted.model_version,
        &candidates,
        threshold,
    ) else {
        let local_zoned = to_zoned(captured_at, &tz_name);
        let proof_path = format!(
            "attendance/{}/unknown_{}_{}.jpg",
            local_zoned.date(),
            device.device_id,
            captured_at.as_second()
        );
        let _ = storage::put(&proof_path, image_bytes).await;

        create!(AttendanceLog {
            idempotency_key: idempotency_key.clone(),
            device_id: Some(device.id),
            user_id: Option::<i64>::None,
            attendance_id: Option::<i64>::None,
            event_type: AttendanceEventType::UnknownFace,
            similarity_score: Option::<f64>::None,
            threshold_used: Some(threshold),
            model_version: Some(extracted.model_version),
            captured_at,
            proof_image_path: Some(proof_path),
            request_metadata: Some(json!({ "ip": client_ip, "device_code": device.device_id })),
            message: "Wajah tidak dikenal atau di bawah ambang kemiripan.".to_owned(),
        })
        .await?;

        return Ok(AttendanceProcessResult {
            http_status: StatusCode::UNPROCESSABLE_ENTITY,
            body: DeviceAttendanceResponse {
                success: false,
                status: "unknown_face".to_owned(),
                message: "Face not recognized".to_owned(),
                data: None,
            },
        });
    };

    let Some(user) = User::find(matched.user_id).await? else {
        return Ok(AttendanceProcessResult {
            http_status: StatusCode::UNPROCESSABLE_ENTITY,
            body: DeviceAttendanceResponse {
                success: false,
                status: "unknown_face".to_owned(),
                message: "Matched user account not found".to_owned(),
                data: None,
            },
        });
    };

    if !user.is_active {
        create!(AttendanceLog {
            idempotency_key: idempotency_key.clone(),
            device_id: Some(device.id),
            user_id: Some(user.id),
            attendance_id: Option::<i64>::None,
            event_type: AttendanceEventType::ScheduleRejected,
            similarity_score: Some(matched.similarity),
            threshold_used: Some(threshold),
            model_version: Some(extracted.model_version),
            captured_at,
            proof_image_path: Option::<String>::None,
            request_metadata: Some(json!({ "ip": client_ip })),
            message: "Akun pengguna tidak aktif.".to_owned(),
        })
        .await?;

        return Ok(AttendanceProcessResult {
            http_status: StatusCode::FORBIDDEN,
            body: DeviceAttendanceResponse {
                success: false,
                status: "user_inactive".to_owned(),
                message: "User account is inactive".to_owned(),
                data: None,
            },
        });
    }

    let display_name = UserProfile::first_where(UserProfile::user_id.eq(user.id))
        .await?
        .map(|p| p.full_name)
        .unwrap_or_else(|| user.name.clone());

    let local_zoned = to_zoned(captured_at, &tz_name);
    let attendance_date = local_zoned.date();
    let local_time = local_zoned.time();
    let local_seconds = time_to_seconds(local_time);

    // Holiday check
    if let Some(holiday) = Holiday::first_where(Holiday::holiday_date.eq(attendance_date)).await? {
        let msg = format!("Hari libur: {}", holiday.name);
        create!(AttendanceLog {
            idempotency_key: idempotency_key.clone(),
            device_id: Some(device.id),
            user_id: Some(user.id),
            attendance_id: Option::<i64>::None,
            event_type: AttendanceEventType::ScheduleRejected,
            similarity_score: Some(matched.similarity),
            threshold_used: Some(threshold),
            model_version: Some(extracted.model_version),
            captured_at,
            proof_image_path: Option::<String>::None,
            request_metadata: Some(json!({ "holiday": holiday.name })),
            message: msg.clone(),
        })
        .await?;

        return Ok(AttendanceProcessResult {
            http_status: StatusCode::UNPROCESSABLE_ENTITY,
            body: DeviceAttendanceResponse {
                success: false,
                status: "holiday".to_owned(),
                message: msg,
                data: None,
            },
        });
    }

    // Schedule resolution & workday check
    let Some(schedule) = resolve_schedule_for_user(user.id, attendance_date).await? else {
        return Ok(AttendanceProcessResult {
            http_status: StatusCode::UNPROCESSABLE_ENTITY,
            body: DeviceAttendanceResponse {
                success: false,
                status: "no_schedule".to_owned(),
                message: "No active attendance schedule configured".to_owned(),
                data: None,
            },
        });
    };

    if !schedule.includes_weekday(attendance_date.weekday()) {
        let msg = format!("Bukan hari kerja pada jadwal '{}'.", schedule.name);
        create!(AttendanceLog {
            idempotency_key: idempotency_key.clone(),
            device_id: Some(device.id),
            user_id: Some(user.id),
            attendance_id: Option::<i64>::None,
            event_type: AttendanceEventType::ScheduleRejected,
            similarity_score: Some(matched.similarity),
            threshold_used: Some(threshold),
            model_version: Some(extracted.model_version),
            captured_at,
            proof_image_path: Option::<String>::None,
            request_metadata: Some(json!({ "schedule": schedule.code })),
            message: msg.clone(),
        })
        .await?;

        return Ok(AttendanceProcessResult {
            http_status: StatusCode::UNPROCESSABLE_ENTITY,
            body: DeviceAttendanceResponse {
                success: false,
                status: "non_workday".to_owned(),
                message: msg,
                data: None,
            },
        });
    }

    let formatted_ts = format_in_timezone(captured_at, &tz_name);
    let effective_cooldown = i64::from(schedule.duplicate_cooldown_seconds).max(global_cooldown);

    let outcome = db::transaction(async |_| {
        let existing = Attendance::query()
            .filter(Attendance::user_id.eq(user.id))
            .filter(Attendance::attendance_date.eq(attendance_date))
            .first()
            .await?;

        match existing {
            None => {
                // Check-In flow
                let check_in_start_sec = time_to_seconds(schedule.check_in_start);
                if local_seconds < check_in_start_sec {
                    let msg = format!(
                        "Belum memasuki waktu check-in (mulai {}).",
                        schedule.check_in_start
                    );
                    create!(AttendanceLog {
                        idempotency_key: idempotency_key.clone(),
                        device_id: Some(device.id),
                        user_id: Some(user.id),
                        attendance_id: Option::<i64>::None,
                        event_type: AttendanceEventType::ScheduleRejected,
                        similarity_score: Some(matched.similarity),
                        threshold_used: Some(threshold),
                        model_version: Some(extracted.model_version.clone()),
                        captured_at,
                        proof_image_path: Option::<String>::None,
                        request_metadata: Some(json!({ "schedule": schedule.code })),
                        message: msg.clone(),
                    })
                    .await?;

                    return Ok(AttendanceProcessResult {
                        http_status: StatusCode::UNPROCESSABLE_ENTITY,
                        body: DeviceAttendanceResponse {
                            success: false,
                            status: "outside_schedule".to_owned(),
                            message: msg,
                            data: None,
                        },
                    });
                }

                let check_in_sec = time_to_seconds(schedule.check_in_time);
                let deadline_sec = check_in_sec + schedule.late_tolerance_minutes * 60;
                let (status, late_minutes) = if local_seconds > deadline_sec {
                    let mins = ((local_seconds - check_in_sec) + 59) / 60;
                    (AttendanceStatus::Late, mins.max(1))
                } else {
                    (AttendanceStatus::Present, 0)
                };

                let proof_path = format!(
                    "attendance/{}/user_{}_in_{}.jpg",
                    attendance_date,
                    user.id,
                    captured_at.as_second()
                );
                storage::put(&proof_path, image_bytes.clone()).await?;

                let record = create!(Attendance {
                    user_id: user.id,
                    device_id: Some(device.id),
                    schedule_id: Some(schedule.id),
                    attendance_date,
                    check_in_at: Some(captured_at),
                    check_out_at: Option::<Timestamp>::None,
                    status,
                    late_minutes,
                    check_in_confidence: Some(matched.similarity),
                    check_out_confidence: Option::<f64>::None,
                    check_in_photo_path: Some(proof_path.clone()),
                    check_out_photo_path: Option::<String>::None,
                    notes: Option::<String>::None,
                })
                .await?;

                create!(AttendanceLog {
                    idempotency_key: idempotency_key.clone(),
                    device_id: Some(device.id),
                    user_id: Some(user.id),
                    attendance_id: Some(record.id),
                    event_type: AttendanceEventType::CheckIn,
                    similarity_score: Some(matched.similarity),
                    threshold_used: Some(threshold),
                    model_version: Some(extracted.model_version.clone()),
                    captured_at,
                    proof_image_path: Some(proof_path),
                    request_metadata: Some(json!({
                        "ip": client_ip,
                        "schedule": schedule.code,
                        "late_minutes": late_minutes,
                    })),
                    message: "Check-in berhasil.".to_owned(),
                })
                .await?;

                Ok(AttendanceProcessResult {
                    http_status: StatusCode::OK,
                    body: DeviceAttendanceResponse {
                        success: true,
                        status: format_status(status),
                        message: "Attendance successful".to_owned(),
                        data: Some(DeviceAttendanceData {
                            user_name: display_name.clone(),
                            attendance_type: "check_in".to_owned(),
                            timestamp: formatted_ts.clone(),
                            late_minutes: Some(late_minutes),
                            similarity: Some((matched.similarity * 10000.0).round() / 10000.0),
                        }),
                    },
                })
            }
            Some(mut existing_row) if existing_row.check_out_at.is_none() => {
                // Check duplicate cooldown after check-in
                if let Some(in_at) = existing_row.check_in_at {
                    let elapsed = in_at.diff_in_seconds(&captured_at);
                    if elapsed < effective_cooldown {
                        let msg = format!(
                            "Absensi ganda dicegah (tunggu {} detik setelah check-in).",
                            effective_cooldown
                        );
                        create!(AttendanceLog {
                            idempotency_key: idempotency_key.clone(),
                            device_id: Some(device.id),
                            user_id: Some(user.id),
                            attendance_id: Some(existing_row.id),
                            event_type: AttendanceEventType::DuplicateBlocked,
                            similarity_score: Some(matched.similarity),
                            threshold_used: Some(threshold),
                            model_version: Some(extracted.model_version.clone()),
                            captured_at,
                            proof_image_path: Option::<String>::None,
                            request_metadata: Some(json!({ "elapsed_seconds": elapsed })),
                            message: msg.clone(),
                        })
                        .await?;

                        return Ok(AttendanceProcessResult {
                            http_status: StatusCode::CONFLICT,
                            body: DeviceAttendanceResponse {
                                success: false,
                                status: "duplicate".to_owned(),
                                message: msg,
                                data: None,
                            },
                        });
                    }
                }

                // Check-out window validation
                let out_start = time_to_seconds(schedule.check_out_start);
                let out_end = time_to_seconds(schedule.check_out_end);
                if local_seconds < out_start || local_seconds > out_end {
                    let msg = format!(
                        "Di luar jendela check-out ({} - {}).",
                        schedule.check_out_start, schedule.check_out_end
                    );
                    create!(AttendanceLog {
                        idempotency_key: idempotency_key.clone(),
                        device_id: Some(device.id),
                        user_id: Some(user.id),
                        attendance_id: Some(existing_row.id),
                        event_type: AttendanceEventType::ScheduleRejected,
                        similarity_score: Some(matched.similarity),
                        threshold_used: Some(threshold),
                        model_version: Some(extracted.model_version.clone()),
                        captured_at,
                        proof_image_path: Option::<String>::None,
                        request_metadata: Some(json!({ "schedule": schedule.code })),
                        message: msg.clone(),
                    })
                    .await?;

                    return Ok(AttendanceProcessResult {
                        http_status: StatusCode::UNPROCESSABLE_ENTITY,
                        body: DeviceAttendanceResponse {
                            success: false,
                            status: "outside_schedule".to_owned(),
                            message: msg,
                            data: None,
                        },
                    });
                }

                let proof_path = format!(
                    "attendance/{}/user_{}_out_{}.jpg",
                    attendance_date,
                    user.id,
                    captured_at.as_second()
                );
                storage::put(&proof_path, image_bytes.clone()).await?;

                update!(existing_row {
                    check_out_at: Some(captured_at),
                    check_out_confidence: Some(matched.similarity),
                    check_out_photo_path: Some(proof_path.clone()),
                })
                .await?;

                create!(AttendanceLog {
                    idempotency_key: idempotency_key.clone(),
                    device_id: Some(device.id),
                    user_id: Some(user.id),
                    attendance_id: Some(existing_row.id),
                    event_type: AttendanceEventType::CheckOut,
                    similarity_score: Some(matched.similarity),
                    threshold_used: Some(threshold),
                    model_version: Some(extracted.model_version.clone()),
                    captured_at,
                    proof_image_path: Some(proof_path),
                    request_metadata: Some(json!({
                        "ip": client_ip,
                        "schedule": schedule.code,
                    })),
                    message: "Check-out berhasil.".to_owned(),
                })
                .await?;

                Ok(AttendanceProcessResult {
                    http_status: StatusCode::OK,
                    body: DeviceAttendanceResponse {
                        success: true,
                        status: format_status(existing_row.status),
                        message: "Attendance successful".to_owned(),
                        data: Some(DeviceAttendanceData {
                            user_name: display_name.clone(),
                            attendance_type: "check_out".to_owned(),
                            timestamp: formatted_ts.clone(),
                            late_minutes: Some(existing_row.late_minutes),
                            similarity: Some((matched.similarity * 10000.0).round() / 10000.0),
                        }),
                    },
                })
            }
            Some(completed) => {
                let msg = "Pengguna sudah melakukan check-in dan check-out hari ini.".to_owned();
                create!(AttendanceLog {
                    idempotency_key: idempotency_key.clone(),
                    device_id: Some(device.id),
                    user_id: Some(user.id),
                    attendance_id: Some(completed.id),
                    event_type: AttendanceEventType::DuplicateBlocked,
                    similarity_score: Some(matched.similarity),
                    threshold_used: Some(threshold),
                    model_version: Some(extracted.model_version.clone()),
                    captured_at,
                    proof_image_path: Option::<String>::None,
                    request_metadata: Some(json!({ "reason": "already_checked_out" })),
                    message: msg.clone(),
                })
                .await?;

                Ok(AttendanceProcessResult {
                    http_status: StatusCode::CONFLICT,
                    body: DeviceAttendanceResponse {
                        success: false,
                        status: "duplicate".to_owned(),
                        message: msg,
                        data: None,
                    },
                })
            }
        }
    })
    .await?;

    Ok(outcome)
}

fn to_zoned(ts: Timestamp, tz_name: &str) -> ZonedDateTime {
    ts.in_tz(tz_name).unwrap_or_else(|_| {
        ts.in_tz("UTC").expect("UTC timezone available")
    })
}

fn format_status(status: AttendanceStatus) -> String {
    match status {
        AttendanceStatus::Present => "present",
        AttendanceStatus::Late => "late",
        AttendanceStatus::Absent => "absent",
        AttendanceStatus::Holiday => "holiday",
        AttendanceStatus::Leave => "leave",
    }
    .to_owned()
}
