use laravel::auth::Authenticated;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::http::handlers::schedules;
use crate::models::{Holiday, User, UserPolicy};

#[laravel::input]
#[validate(authorize(UserPolicy::manage_schedules))]
pub struct StoreHoliday {
    #[validate(unique(Holiday::holiday_date))]
    pub holiday_date: Date,
    #[validate(required, max_length(150))]
    pub name: String,
    #[validate(max_length(500))]
    pub description: Option<String>,
    #[serde(default = "default_true")]
    pub is_national: bool,
}

fn default_true() -> bool {
    true
}

pub async fn store(Valid(form): Valid<StoreHoliday>) -> laravel::Result<Redirect> {
    create!(Holiday {
        holiday_date: form.holiday_date,
        name: &form.name,
        description: form.description.clone(),
        is_national: form.is_national,
    })
    .await?;

    Ok(redirect!(schedules::index).with("status", "Hari libur berhasil ditambahkan."))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    holiday: Holiday,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::manage_schedules, ()).await?;
    holiday.delete().await?;

    Ok(redirect!(schedules::index).with("status", "Hari libur berhasil dihapus."))
}
