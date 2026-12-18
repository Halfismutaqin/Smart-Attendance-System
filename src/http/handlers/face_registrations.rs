use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{FaceProfile, FaceSample, Setting, User, UserPolicy};
use crate::services::face_recognition::{
    ExtractionOptions, FaceRecognitionService, compute_centroid,
};

#[laravel::input]
#[validate(authorize(UserPolicy::manage_biometrics))]
pub struct StoreFaceRegistration {
    pub samples: Option<Vec<UploadedFile>>,
    pub samples_base64: Option<Vec<String>>,
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    face_service: Inject<FaceRecognitionService>,
) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::manage_biometrics, ()).await?;

    let users = User::query()
        .with((User::profile, User::face_profile))
        .filter(User::is_active.eq(true))
        .order_by(User::name)
        .get()
        .await?;

    let active_model_version =
        Setting::get_string("face_model_version", &face_service.model_version()).await?;

    Ok(inertia::render(
        "FaceRegistration/Index",
        props! {
            users,
            active_model_name => face_service.model_name(),
            active_model_version,
        },
    ))
}

pub async fn store(
    user: User,
    face_service: Inject<FaceRecognitionService>,
    Valid(form): Valid<StoreFaceRegistration>,
) -> laravel::Result<Redirect> {
    let mut raw_samples: Vec<Vec<u8>> = Vec::new();

    if let Some(files) = form.samples {
        for file in files {
            raw_samples.push(file.bytes().await?.to_vec());
        }
    }

    if let Some(encoded_list) = form.samples_base64 {
        for item in encoded_list {
            let trimmed = item.trim();
            if trimmed.is_empty() {
                continue;
            }
            let payload = trimmed
                .split_once(",")
                .map(|(_, b64)| b64)
                .unwrap_or(trimmed);
            let Ok(decoded) = BASE64.decode(payload) else {
                invalid!(samples_base64 => "Format gambar base64 tidak valid.");
            };
            raw_samples.push(decoded);
        }
    }

    if raw_samples.is_empty() {
        invalid!(samples => "Minimal 1 sampel wajah harus dikirimkan.");
    }

    if raw_samples.len() > 5 {
        invalid!(samples => "Maksimal 5 sampel wajah dalam satu registrasi.");
    }

    let options = ExtractionOptions {
        detection_threshold: Setting::get_f64("face_detection_threshold", 0.65).await? as f32,
        reject_multiple_faces: Setting::get_bool("reject_multiple_faces", true).await?,
        liveness_check_enabled: Setting::get_bool("liveness_check_enabled", true).await?,
        liveness_min_sharpness: Setting::get_f64("liveness_min_sharpness", 15.0).await?,
    };

    let mut extracted_samples = Vec::with_capacity(raw_samples.len());
    for (idx, bytes) in raw_samples.into_iter().enumerate() {
        let extracted = match face_service
            .extract_face(bytes.clone(), options.clone())
            .await
        {
            Ok(ext) => ext,
            Err(err) => {
                let message = format!("Sampel #{}: {err}", idx + 1);
                invalid!(samples => message);
            }
        };
        extracted_samples.push((bytes, extracted));
    }

    let embeddings: Vec<Vec<f32>> = extracted_samples
        .iter()
        .map(|(_, ext)| ext.embedding.clone())
        .collect();

    let Some(centroid) = compute_centroid(&embeddings) else {
        invalid!(samples => "Gagal menghitung rata-rata embedding wajah.");
    };

    let model_name = extracted_samples[0].1.model_name.clone();
    let model_version = extracted_samples[0].1.model_version.clone();
    let embedding_dim = centroid.len() as i32;

    // Delete previous private biometric sample files after replacing DB rows
    let previous_paths = FaceSample::query()
        .filter(FaceSample::user_id.eq(user.id))
        .pluck(FaceSample::image_path)
        .await?;

    let mut stored_paths = Vec::with_capacity(extracted_samples.len());
    let now = laravel::now().timestamp();
    let stamp = now.as_second();

    for (idx, (bytes, _)) in extracted_samples.iter().enumerate() {
        let path = format!("faces/user_{}/sample_{}_{}.jpg", user.id, stamp, idx + 1);
        storage::put(&path, bytes.clone()).await?;
        stored_paths.push(path);
    }

    db::transaction(async |_| {
        if let Some(existing) = FaceProfile::first_where(FaceProfile::user_id.eq(user.id)).await? {
            existing.delete().await?;
        }

        let profile = create!(FaceProfile {
            user_id: user.id,
            model_name: &model_name,
            model_version: &model_version,
            embedding_dim,
            centroid_embedding: centroid.clone(),
            sample_count: extracted_samples.len() as i32,
            is_active: true,
            registered_at: now,
        })
        .await?;

        for (idx, (_, ext)) in extracted_samples.iter().enumerate() {
            create!(FaceSample {
                face_profile_id: profile.id,
                user_id: user.id,
                image_path: &stored_paths[idx],
                embedding: ext.embedding.clone(),
                model_version: &ext.model_version,
                quality_score: ext.quality.quality_score,
                bbox_json: Some(json!(ext.face)),
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    for old_path in previous_paths {
        let _ = storage::delete(&old_path).await;
    }

    Ok(redirect!(index).with(
        "status",
        format!(
            "Registrasi wajah berhasil ({} sampel disimpan, versi model {}).",
            extracted_samples.len(),
            model_version
        ),
    ))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    user: User,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::manage_biometrics, ()).await?;

    let sample_paths = FaceSample::query()
        .filter(FaceSample::user_id.eq(user.id))
        .pluck(FaceSample::image_path)
        .await?;

    if let Some(profile) = FaceProfile::first_where(FaceProfile::user_id.eq(user.id)).await? {
        profile.delete().await?;
    }

    for path in sample_paths {
        let _ = storage::delete(&path).await;
    }

    Ok(redirect!(index).with("status", "Data biometrik wajah berhasil dihapus."))
}
