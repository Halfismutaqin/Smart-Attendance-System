use std::io::Cursor;
use std::sync::Arc;

use app::actions::devices as device_actions;
use app::models::{
    Attendance, AttendanceEventType, AttendanceLog, AttendanceSchedule, AttendanceStatus, Device,
    FaceProfile, Holiday, User, UserProfile,
};
use app::services::face_recognition::{
    BoundingBox, DetectedFace, ExtractedFace, ExtractionOptions, FaceExtractorBackend,
    FaceRecognitionError, FaceRecognitionService, QualityMetrics, l2_normalize,
    validate_and_decode_image,
};
use image::{ImageFormat, Rgb, RgbImage};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::{self, Time};

struct TestBackend {
    mode: TestMode,
}

#[derive(Clone)]
enum TestMode {
    Match(Vec<f32>),
    NoFace,
    MultipleFaces,
}

impl FaceExtractorBackend for TestBackend {
    fn model_name(&self) -> String {
        "yunet+sface".to_owned()
    }

    fn model_version(&self) -> String {
        "yunet_2023mar+sface_2021dec:v1".to_owned()
    }

    fn extract_sync(
        &self,
        image_bytes: &[u8],
        _options: &ExtractionOptions,
    ) -> Result<ExtractedFace, FaceRecognitionError> {
        let _ = validate_and_decode_image(image_bytes)?;
        match &self.mode {
            TestMode::NoFace => Err(FaceRecognitionError::NoFaceDetected),
            TestMode::MultipleFaces => Err(FaceRecognitionError::MultipleFacesDetected(2)),
            TestMode::Match(vec) => Ok(ExtractedFace {
                face: DetectedFace {
                    bbox: BoundingBox {
                        x: 20.0,
                        y: 20.0,
                        width: 120.0,
                        height: 120.0,
                    },
                    score: 0.99,
                    landmarks: [
                        (60.0, 60.0),
                        (100.0, 60.0),
                        (80.0, 85.0),
                        (65.0, 110.0),
                        (95.0, 110.0),
                    ],
                },
                embedding: l2_normalize(vec),
                quality: QualityMetrics {
                    sharpness: 95.0,
                    mean_luma: 128.0,
                    quality_score: 0.95,
                    passed_liveness: true,
                },
                model_name: self.model_name(),
                model_version: self.model_version(),
            }),
        }
    }
}

fn valid_jpeg_bytes() -> Vec<u8> {
    let mut img = RgbImage::new(240, 240);
    for y in 0..240 {
        for x in 0..240 {
            let v = if ((x / 4) + (y / 4)) % 2 == 0 { 190 } else { 60 };
            img.put_pixel(x, y, Rgb([v, v, v]));
        }
    }
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Jpeg).unwrap();
    buf.into_inner()
}

async fn setup_fixture(
    embedding: Vec<f32>,
) -> laravel::Result<(User, Device, String, AttendanceSchedule)> {
    let user = create!(User::factory() {
        name: "Andi",
        email: "andi.attendance@example.com",
    })
    .await?;

    create!(UserProfile {
        user_id: user.id,
        employee_number: "EMP-ANDI-01",
        full_name: "Andi",
        department: "Engineering",
        position: "Engineer",
        phone: Option::<String>::None,
        avatar_path: Option::<String>::None,
    })
    .await?;

    create!(FaceProfile {
        user_id: user.id,
        model_name: "yunet+sface",
        model_version: "yunet_2023mar+sface_2021dec:v1",
        embedding_dim: embedding.len() as i32,
        centroid_embedding: l2_normalize(&embedding),
        sample_count: 3,
        is_active: true,
        registered_at: laravel::now().timestamp(),
    })
    .await?;

    let schedule = create!(AttendanceSchedule {
        code: "STD-OFFICE",
        name: "Standard Office",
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

    let device = Device::factory().create().await?;
    let key = device_actions::generate_api_key(&device, "ESP32 Key").await?;

    Ok((user, device, key.plaintext, schedule))
}

#[laravel::test]
async fn full_attendance_lifecycle_checkin_duplicate_idempotency_and_checkout(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    // Thursday 2026-12-17 08:00:00+07:00 = 2026-12-17T01:00:00Z
    let check_in_instant = civil::date(2026, 12, 17)
        .at(8, 0, 0, 0)
        .in_tz("Asia/Jakarta")?;
    app.travel_to(check_in_instant);

    let embedding = vec![1.0, 0.2, 0.1, 0.0];
    let (user, device, api_key, _schedule) = setup_fixture(embedding.clone()).await?;
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(TestBackend {
            mode: TestMode::Match(embedding),
        }),
        2,
    ));

    // 1. Check-in on time -> present
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .header("x-idempotency-key", "idem-checkin-001")
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:00:00+07:00"),
        ])
        .await
        .assert_ok()
        .assert_json(json!({
            "success": true,
            "status": "present",
            "message": "Attendance successful",
            "data": {
                "user_name": "Andi",
                "attendance_type": "check_in",
                "timestamp": "2026-12-17T08:00:00+07:00"
            }
        }));

    // 2. Idempotent replay with same X-Idempotency-Key -> 200 without duplicating row
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .header("x-idempotency-key", "idem-checkin-001")
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:00:00+07:00"),
        ])
        .await
        .assert_ok()
        .assert_json(json!({ "success": true }));

    // 3. Duplicate scan within cooldown -> 409 conflict
    app.travel(60.seconds());
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .header("x-idempotency-key", "idem-dup-002")
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:01:00+07:00"),
        ])
        .await
        .assert_status(409)
        .assert_json(json!({
            "success": false,
            "status": "duplicate"
        }));

    // 4. Check-out at 17:05+07:00 -> check_out success
    let check_out_instant = civil::date(2026, 12, 17)
        .at(17, 5, 0, 0)
        .in_tz("Asia/Jakarta")?;
    app.travel_to(check_out_instant);

    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .header("x-idempotency-key", "idem-checkout-003")
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T17:05:00+07:00"),
        ])
        .await
        .assert_ok()
        .assert_json(json!({
            "success": true,
            "status": "present",
            "data": {
                "user_name": "Andi",
                "attendance_type": "check_out"
            }
        }));

    // 5. Third scan same day -> 409 duplicate
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .header("x-idempotency-key", "idem-third-004")
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T17:05:00+07:00"),
        ])
        .await
        .assert_status(409);

    let attendance = Attendance::first_where(Attendance::user_id.eq(user.id))
        .await?
        .expect("attendance persisted");
    assert_eq!(attendance.status, AttendanceStatus::Present);
    assert!(attendance.check_in_at.is_some());
    assert!(attendance.check_out_at.is_some());
    assert!(attendance.check_in_photo_path.is_some());

    // 6. Admin can fetch private proof photo & export CSV report
    let admin = User::factory().admin().create().await?;
    app.get(format!("/attendance/{}/photo/check_in", attendance.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_header_contains("content-type", "image/jpeg");

    let csv_res = app
        .get("/reports/export?period=daily&date=2026-12-17")
        .acting_as(&admin)
        .await;
    csv_res.assert_ok().assert_see("EMP-ANDI-01");

    Ok(())
}

#[laravel::test]
async fn late_checkin_unknown_face_no_face_multiple_faces_and_invalid_image(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    // 08:30+07:00 (30 minutes after 08:00, beyond 15m tolerance)
    let late_instant = civil::date(2026, 12, 17)
        .at(8, 30, 0, 0)
        .in_tz("Asia/Jakarta")?;
    app.travel_to(late_instant);

    let registered_emb = vec![1.0, 0.0, 0.0, 0.0];
    let (user, device, api_key, _schedule) = setup_fixture(registered_emb.clone()).await?;

    // Replay attack (timestamp 2 hours in past) -> rejected
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(TestBackend {
            mode: TestMode::Match(registered_emb.clone()),
        }),
        2,
    ));
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T06:00:00+07:00"),
        ])
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "replay_rejected" }));

    // Invalid image bytes -> invalid_image
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(b"garbage".to_vec(), "bad.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:30:00+07:00"),
        ])
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "invalid_image" }));

    // No face -> no_face
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(TestBackend {
            mode: TestMode::NoFace,
        }),
        2,
    ));
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:30:00+07:00"),
        ])
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "no_face" }));

    // Multiple faces -> multiple_faces
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(TestBackend {
            mode: TestMode::MultipleFaces,
        }),
        2,
    ));
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:30:00+07:00"),
        ])
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "multiple_faces" }));

    // Unknown face (orthogonal embedding) -> unknown_face
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(TestBackend {
            mode: TestMode::Match(vec![0.0, 1.0, 0.0, 0.0]),
        }),
        2,
    ));
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:30:00+07:00"),
        ])
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "unknown_face" }));

    let unknown_logs = AttendanceLog::query()
        .filter(AttendanceLog::event_type.eq(AttendanceEventType::UnknownFace))
        .count()
        .await?;
    assert_eq!(unknown_logs, 1);

    // Known face at 08:30 -> Late (30 minutes)
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(TestBackend {
            mode: TestMode::Match(registered_emb),
        }),
        2,
    ));
    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-17T08:30:00+07:00"),
        ])
        .await
        .assert_ok()
        .assert_json(json!({
            "success": true,
            "status": "late",
            "data": {
                "user_name": "Andi",
                "attendance_type": "check_in",
                "late_minutes": 30
            }
        }));

    let row = Attendance::first_where(Attendance::user_id.eq(user.id))
        .await?
        .expect("late record");
    assert_eq!(row.status, AttendanceStatus::Late);
    assert_eq!(row.late_minutes, 30);

    Ok(())
}

#[laravel::test]
async fn schedule_validation_rejects_holidays_and_non_workdays(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    // Sunday 2026-12-20 is non-workday for Mon-Fri schedule
    let sunday = civil::date(2026, 12, 20)
        .at(8, 0, 0, 0)
        .in_tz("Asia/Jakarta")?;
    app.travel_to(sunday);

    let embedding = vec![0.3, 0.7, 0.1, 0.0];
    let (_user, device, api_key, _schedule) = setup_fixture(embedding.clone()).await?;
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(TestBackend {
            mode: TestMode::Match(embedding),
        }),
        2,
    ));

    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-20T08:00:00+07:00"),
        ])
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "non_workday" }));

    // Friday 2026-12-25 holiday
    let holiday_instant = civil::date(2026, 12, 25)
        .at(8, 0, 0, 0)
        .in_tz("Asia/Jakarta")?;
    app.travel_to(holiday_instant);

    create!(Holiday {
        holiday_date: civil::date(2026, 12, 25),
        name: "Hari Raya Natal",
        description: Option::<String>::None,
        is_national: true,
    })
    .await?;

    app.post("/api/v1/device/attendance")
        .header("x-device-key", &api_key)
        .attach("image", Attachment::from_data(valid_jpeg_bytes(), "capture.jpg"))
        .form([
            ("device_id", device.device_id.as_str()),
            ("timestamp", "2026-12-25T08:00:00+07:00"),
        ])
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "holiday" }));

    Ok(())
}
