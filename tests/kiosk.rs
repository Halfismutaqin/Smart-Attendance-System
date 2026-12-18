use std::io::Cursor;
use std::sync::Arc;

use app::models::{
    Attendance, AttendanceEventType, AttendanceLog, AttendanceSchedule, AttendanceStatus,
    FaceProfile, User, UserProfile,
};
use app::services::face_recognition::{
    BoundingBox, DetectedFace, ExtractedFace, ExtractionOptions, FaceExtractorBackend,
    FaceRecognitionError, FaceRecognitionService, QualityMetrics, l2_normalize,
    validate_and_decode_image,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use image::{ImageFormat, Rgb, RgbImage};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::{self, Time};

struct KioskTestBackend {
    embedding: Option<Vec<f32>>,
}

impl FaceExtractorBackend for KioskTestBackend {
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
        let Some(ref vec) = self.embedding else {
            return Err(FaceRecognitionError::NoFaceDetected);
        };
        Ok(ExtractedFace {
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
                sharpness: 90.0,
                mean_luma: 125.0,
                quality_score: 0.94,
                passed_liveness: true,
            },
            model_name: self.model_name(),
            model_version: self.model_version(),
        })
    }
}

fn make_jpeg() -> Vec<u8> {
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

#[laravel::test]
async fn tablet_kiosk_works_without_login_and_auto_detects_face(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let instant = civil::date(2026, 12, 17)
        .at(8, 0, 0, 0)
        .in_tz("Asia/Jakarta")?;
    app.travel_to(instant);

    let employee = create!(User::factory() {
        name: "Budi",
        email: "budi.kiosk@example.com",
    })
    .await?;
    create!(UserProfile {
        user_id: employee.id,
        employee_number: "EMP-BUDI-01",
        full_name: "Budi Santoso",
        department: "Ops",
        position: "Technician",
        phone: Option::<String>::None,
        avatar_path: Option::<String>::None,
    })
    .await?;

    let emb = vec![0.4, 0.8, 0.2, 0.1];
    create!(FaceProfile {
        user_id: employee.id,
        model_name: "yunet+sface",
        model_version: "yunet_2023mar+sface_2021dec:v1",
        embedding_dim: 4,
        centroid_embedding: l2_normalize(&emb),
        sample_count: 2,
        is_active: true,
        registered_at: laravel::now().timestamp(),
    })
    .await?;

    create!(AttendanceSchedule {
        code: "KIOSK-SCH",
        name: "Regular",
        work_days: 31,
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

    // 1. Tablet opens /kiosk WITHOUT login (guest access, no user list leaked)
    app.get("/kiosk")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Kiosk/Index")
        .missing("users");

    let b64 = format!("data:image/jpeg;base64,{}", BASE64.encode(make_jpeg()));

    // 2. Idle auto-scan with no face does NOT spam attendance_logs
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(KioskTestBackend { embedding: None }),
        2,
    ));
    app.post("/kiosk/scan")
        .json(json!({ "image_base64": b64, "auto_scan": true }))
        .await
        .assert_unprocessable()
        .assert_json(json!({ "status": "no_face" }));

    assert_eq!(
        AttendanceLog::query()
            .filter(AttendanceLog::event_type.eq(AttendanceEventType::NoFace))
            .count()
            .await?,
        0
    );

    // 3. Person steps in front of tablet camera -> automatically recognized & checked in (no login)
    app.swap(FaceRecognitionService::with_backend(
        Arc::new(KioskTestBackend {
            embedding: Some(emb),
        }),
        2,
    ));
    app.post("/kiosk/scan")
        .json(json!({ "image_base64": b64, "auto_scan": true }))
        .await
        .assert_ok()
        .assert_json(json!({
            "success": true,
            "status": "present",
            "data": {
                "user_name": "Budi Santoso",
                "attendance_type": "check_in"
            }
        }));

    // 4. Manual attendance requires Admin/Operator login
    app.post("/attendance/manual")
        .form([
            ("user_id", employee.id.to_string().as_str()),
            ("attendance_date", "2026-12-17"),
            ("action_type", "check_out"),
        ])
        .await
        .assert_redirect_to("/login");

    app.post("/attendance/manual")
        .acting_as(&employee)
        .form([
            ("user_id", employee.id.to_string().as_str()),
            ("attendance_date", "2026-12-17"),
            ("action_type", "check_out"),
        ])
        .await
        .assert_forbidden();

    let admin = User::factory().admin().create().await?;
    app.post("/attendance/manual")
        .acting_as(&admin)
        .form([
            ("user_id", employee.id.to_string().as_str()),
            ("attendance_date", "2026-12-17"),
            ("action_type", "check_out"),
            ("notes", "Pulang lebih awal dengan izin"),
        ])
        .await
        .assert_redirect_to("/attendance");

    let row = Attendance::first_where(Attendance::user_id.eq(employee.id))
        .await?
        .expect("attendance row");
    assert_eq!(row.status, AttendanceStatus::Present);
    assert!(row.check_in_at.is_some());
    assert!(row.check_out_at.is_some());

    Ok(())
}
