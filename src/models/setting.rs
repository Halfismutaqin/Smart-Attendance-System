use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Setting {
    pub id: i64,
    pub key: String,
    pub value: String,
    #[default]
    pub value_type: String,
    #[default]
    pub group: String,
    pub description: Option<String>,
    pub updated_by: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "updated_by")]
    pub updater: BelongsTo<Option<User>>,
}

impl Setting {
    pub async fn get_string(key: &str, default: &str) -> laravel::Result<String> {
        let value = Self::query()
            .filter(Self::key.eq(key))
            .value(Self::value)
            .await?;

        Ok(value.unwrap_or_else(|| default.to_owned()))
    }

    pub async fn get_f64(key: &str, default: f64) -> laravel::Result<f64> {
        let value = Self::query()
            .filter(Self::key.eq(key))
            .value(Self::value)
            .await?;

        Ok(value.and_then(|v| v.parse::<f64>().ok()).unwrap_or(default))
    }

    pub async fn get_i64(key: &str, default: i64) -> laravel::Result<i64> {
        let value = Self::query()
            .filter(Self::key.eq(key))
            .value(Self::value)
            .await?;

        Ok(value.and_then(|v| v.parse::<i64>().ok()).unwrap_or(default))
    }

    pub async fn get_bool(key: &str, default: bool) -> laravel::Result<bool> {
        let value = Self::query()
            .filter(Self::key.eq(key))
            .value(Self::value)
            .await?;

        Ok(value.and_then(|v| v.parse::<bool>().ok()).unwrap_or(default))
    }
}
