use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::User;

#[model]
pub struct FaceProfile {
    pub id: i64,
    pub user_id: i64,
    pub model_name: String,
    pub model_version: String,
    pub embedding_dim: i32,
    #[serde(skip)]
    pub centroid_embedding: Encrypted<Vec<f32>>,
    #[default]
    pub sample_count: i32,
    #[default]
    pub is_active: bool,
    pub registered_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub samples: HasMany<FaceSample>,
}

#[model]
pub struct FaceSample {
    pub id: i64,
    pub face_profile_id: i64,
    pub user_id: i64,
    pub image_path: String,
    #[serde(skip)]
    pub embedding: Encrypted<Vec<f32>>,
    pub model_version: String,
    #[default]
    pub quality_score: f64,
    pub bbox_json: Option<Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub face_profile: BelongsTo<FaceProfile>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
