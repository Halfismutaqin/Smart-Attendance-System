use std::io::Cursor;
use std::sync::Arc;

use app::models::{FaceProfile, FaceSample, User};
use app::services::face_recognition::{
    BoundingBox, DetectedFace, ExtractedFace, ExtractionOptions, FaceExtractorBackend, FaceRecognitionError,
    FaceRecognitionService, MatchCandidate, QualityMetrics, align_face_112x112, compute_centroid, cosine_similarity,
    evaluate_passive_quality, find_best_match, l2_normalize, validate_and_decode_image,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use image::{ImageFormat, Rgb, RgbImage};
use laravel::storage;
use laravel::testing::prelude::*;

struct StubFaceBackend {
    embedding: Vec<f32>,
    model_version: String,
    fail_with: Option<fn() -> FaceRecognitionError>,
}

impl FaceExtractorBackend for StubFaceBackend {
    fn model_name(&self) -> String {
        "yunet+sface".to_owned()
    }

    fn model_version(&self) -> String {
        self.model_version.clone()
    }

    fn extract_sync(
        &self,
        image_bytes: &[u8],
        _options: &ExtractionOptions,
    ) -> Result<ExtractedFace, FaceRecognitionError> {
        let _ = validate_and_decode_image(image_bytes)?;
        if let Some(err_fn) = self.fail_with {
            return Err(err_fn());
        }
        Ok(ExtractedFace {
            face: DetectedFace {
                bbox: BoundingBox {
                    x: 40.0,
                    y: 40.0,
                    width: 120.0,
                    height: 120.0,
                },
                score: 0.98,
                landmarks: [
                    (75.0, 80.0),
                    (125.0, 80.0),
                    (100.0, 105.0),
                    (80.0, 130.0),
                    (120.0, 130.0),
                ],
            },
            embedding: l2_normalize(&self.embedding),
            quality: QualityMetrics {
                sharpness: 85.0,
                mean_luma: 120.0,
                quality_score: 0.92,
                passed_liveness: true,
            },
            model_name: self.model_name(),
            model_version: self.model_version(),
        })
    }
}

fn make_textured_jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut img = RgbImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let v = if ((x / 4) + (y / 4)) % 2 == 0 { 180 } else { 70 };
            img.put_pixel(x, y, Rgb([v, v.saturating_sub(10), v.saturating_add(10)]));
        }
    }
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Jpeg).unwrap();
    buf.into_inner()
}

#[laravel::test]
fn image_validation_rejects_invalid_bytes_and_small_dimensions() {
    assert!(matches!(
        validate_and_decode_image(b""),
        Err(FaceRecognitionError::InvalidImageSize)
    ));
    assert!(matches!(
        validate_and_decode_image(b"not-an-image-at-all"),
        Err(FaceRecognitionError::UnsupportedImageFormat)
    ));

    let tiny = make_textured_jpeg(64, 64);
    assert!(matches!(
        validate_and_decode_image(&tiny),
        Err(FaceRecognitionError::InvalidImageDimensions)
    ));

    let valid = make_textured_jpeg(240, 240);
    let decoded = validate_and_decode_image(&valid).expect("valid jpeg");
    assert_eq!(decoded.dimensions(), (240, 240));
}

#[laravel::test]
fn passive_quality_distinguishes_blurry_flat_frame_from_sharp_frame() {
    let bbox = BoundingBox {
        x: 20.0,
        y: 20.0,
        width: 120.0,
        height: 120.0,
    };

    let flat = RgbImage::from_pixel(200, 200, Rgb([128, 128, 128]));
    let flat_metrics = evaluate_passive_quality(&flat, &bbox, 15.0);
    assert!(!flat_metrics.passed_liveness);

    let sharp = validate_and_decode_image(&make_textured_jpeg(200, 200)).unwrap();
    let sharp_metrics = evaluate_passive_quality(&sharp, &bbox, 15.0);
    assert!(sharp_metrics.passed_liveness);
    assert!(sharp_metrics.sharpness > 15.0);
}

#[laravel::test]
fn alignment_produces_canonical_112x112_image() {
    let src = validate_and_decode_image(&make_textured_jpeg(240, 240)).unwrap();
    let aligned = align_face_112x112(
        &src,
        &[
            (80.0, 90.0),
            (150.0, 90.0),
            (115.0, 125.0),
            (88.0, 160.0),
            (142.0, 160.0),
        ],
    );
    assert_eq!(aligned.dimensions(), (112, 112));
}

#[laravel::test]
fn cosine_similarity_centroid_and_model_version_matching_work() {
    let e1 = l2_normalize(&[1.0, 0.0, 0.0, 0.0]);
    let e2 = l2_normalize(&[0.98, 0.1, 0.0, 0.0]);
    let other = l2_normalize(&[0.0, 1.0, 0.0, 0.0]);

    let centroid = compute_centroid(&[e1.clone(), e2.clone()]).expect("centroid");
    assert!(cosine_similarity(&centroid, &e1) > 0.99);
    assert!(cosine_similarity(&centroid, &other).abs() < 0.2);

    let candidates = [
        MatchCandidate {
            user_id: 10,
            model_version: "yunet+sface:v1",
            embedding: &centroid,
        },
        MatchCandidate {
            user_id: 20,
            model_version: "scrfd+arcface:v1",
            embedding: &e1,
        },
    ];

    let matched = find_best_match(&e1, "yunet+sface:v1", &candidates, 0.40).expect("matched");
    assert_eq!(matched.user_id, 10);

    // Unknown face below threshold returns None
    assert!(find_best_match(&other, "yunet+sface:v1", &candidates, 0.40).is_none());

    // Model version mismatch is isolated
    assert!(find_best_match(&e1, "unknown:v9", &candidates, 0.40).is_none());
}

#[laravel::test]
async fn admin_can_register_reregister_and_delete_user_face_biometrics(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let admin = User::factory().admin().create().await?;
    let employee = User::factory().create().await?;

    let stub = StubFaceBackend {
        embedding: vec![0.5, 0.5, 0.5, 0.5],
        model_version: "yunet_2023mar+sface_2021dec:v1".to_owned(),
        fail_with: None,
    };
    app.swap(FaceRecognitionService::with_backend(Arc::new(stub), 2));

    let sample_b64 = format!("data:image/jpeg;base64,{}", BASE64.encode(make_textured_jpeg(240, 240)));

    // Register with 2 webcam samples
    app.post(format!("/face-registration/{}", employee.id))
        .acting_as(&admin)
        .json(json!({
            "samples_base64": [sample_b64, sample_b64]
        }))
        .await
        .assert_redirect_to("/face-registration");

    let profile = FaceProfile::first_where(FaceProfile::user_id.eq(employee.id))
        .await?
        .expect("face profile created");
    assert_eq!(profile.sample_count, 2);
    assert_eq!(profile.embedding_dim, 4);
    assert_eq!(profile.centroid_embedding.len(), 4);

    let samples = FaceSample::query()
        .filter(FaceSample::user_id.eq(employee.id))
        .get()
        .await?;
    assert_eq!(samples.len(), 2);

    // Re-register with 3 samples replaces previous profile
    app.post(format!("/face-registration/{}", employee.id))
        .acting_as(&admin)
        .json(json!({
            "samples_base64": [sample_b64, sample_b64, sample_b64]
        }))
        .await
        .assert_redirect_to("/face-registration");

    let updated = FaceProfile::first_where(FaceProfile::user_id.eq(employee.id))
        .await?
        .expect("face profile re-registered");
    assert_eq!(updated.sample_count, 3);

    // Delete biometric data
    app.delete(format!("/face-registration/{}", employee.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/face-registration");

    assert!(
        FaceProfile::first_where(FaceProfile::user_id.eq(employee.id))
            .await?
            .is_none()
    );
    assert_eq!(
        FaceSample::query()
            .filter(FaceSample::user_id.eq(employee.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
fn real_onnx_yunet_and_sface_models_load_and_run_inference() {
    use app::services::face_recognition::{ModelBackend, OnnxFaceEngine};
    use std::path::PathBuf;

    let det = PathBuf::from("storage/models/face_detection_yunet_2023mar.onnx");
    let rec = PathBuf::from("storage/models/face_recognition_sface_2021dec.onnx");
    let dylib = PathBuf::from("storage/runtime/onnxruntime.dll");

    if !det.exists() || !rec.exists() || !dylib.exists() {
        return;
    }

    let engine = OnnxFaceEngine::new(
        ModelBackend::YunetSface,
        "yunet_2023mar+sface_2021dec:v1".to_owned(),
        det,
        rec,
        Some(dylib),
    );

    // Textured non-face image must load both ONNX models, run YuNet inference, and cleanly return NoFaceDetected
    let res = engine.extract_sync(&make_textured_jpeg(320, 320), &ExtractionOptions::default());
    assert!(
        matches!(res, Err(FaceRecognitionError::NoFaceDetected)),
        "expected clean NoFaceDetected from live ONNX YuNet inference, got: {res:?}"
    );
}
