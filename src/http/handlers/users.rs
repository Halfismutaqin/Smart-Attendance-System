use laravel::auth::Authenticated;
use laravel::db;
use laravel::hash::Password;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;

use crate::models::{FaceSample, User, UserPolicy, UserProfile, UserRole};

#[laravel::query]
pub struct UserFilters {
    pub search: Option<String>,
    pub department: Option<String>,
    pub status: Option<String>,
}

#[laravel::input]
#[validate(authorize(UserPolicy::create))]
pub struct StoreUser {
    #[validate(required, max_length(64), unique(UserProfile::employee_number))]
    pub employee_number: String,
    #[validate(required, max_length(150))]
    pub full_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(191), unique(User::email))]
    pub email: String,
    #[validate(required, min_length(8))]
    pub password: Password,
    #[validate(required, max_length(120))]
    pub department: String,
    #[validate(required, max_length(120))]
    pub position: String,
    #[validate(max_length(32))]
    pub phone: Option<String>,
    pub role: UserRole,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[validate(image, max_kilobytes(4096))]
    pub avatar: Option<UploadedFile>,
}

#[laravel::input]
#[validate(authorize(UserPolicy::update, route))]
pub struct UpdateUser {
    #[validate(required, max_length(64))]
    pub employee_number: String,
    #[validate(required, max_length(150))]
    pub full_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(191))]
    pub email: String,
    #[validate(min_length(8))]
    pub password: Option<Password>,
    #[validate(required, max_length(120))]
    pub department: String,
    #[validate(required, max_length(120))]
    pub position: String,
    #[validate(max_length(32))]
    pub phone: Option<String>,
    pub role: UserRole,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[validate(image, max_kilobytes(4096))]
    pub avatar: Option<UploadedFile>,
}

fn default_true() -> bool {
    true
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    Query(filters): Query<UserFilters>,
) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::view_any, ()).await?;

    let mut query = User::query()
        .with((User::profile, User::face_profile))
        .order_by(User::id.desc());

    if let Some(status) = filters.status.as_deref() {
        match status {
            "active" => query = query.filter(User::is_active.eq(true)),
            "inactive" => query = query.filter(User::is_active.eq(false)),
            _ => {}
        }
    }

    let mut users = query.get().await?;

    if let Some(search) = filters.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let needle = search.to_lowercase();
        users.retain(|u| {
            let matches_user =
                u.name.to_lowercase().contains(&needle) || u.email.to_lowercase().contains(&needle);
            let matches_profile = u.profile.as_ref().is_some_and(|p| {
                p.full_name.to_lowercase().contains(&needle)
                    || p.employee_number.to_lowercase().contains(&needle)
                    || p.department.to_lowercase().contains(&needle)
                    || p.position.to_lowercase().contains(&needle)
            });
            matches_user || matches_profile
        });
    }

    if let Some(dept) = filters.department.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let dept_lower = dept.to_lowercase();
        users.retain(|u| {
            u.profile
                .as_ref()
                .is_some_and(|p| p.department.to_lowercase() == dept_lower)
        });
    }

    let departments = UserProfile::query()
        .order_by(UserProfile::department)
        .pluck(UserProfile::department)
        .await?
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "Users/Index",
        props! {
            users,
            departments,
            filters => serde_json::json!({
                "search": filters.search.unwrap_or_default(),
                "department": filters.department.unwrap_or_default(),
                "status": filters.status.unwrap_or_default(),
            }),
        },
    ))
}

pub async fn store(Valid(form): Valid<StoreUser>) -> laravel::Result<Redirect> {
    let avatar_path = match form.avatar {
        Some(file) => Some(file.store("avatars").disk("public").await?),
        None => None,
    };

    db::transaction(async |_| {
        let user = create!(User {
            name: &form.full_name,
            email: &form.email,
            role: form.role,
            is_active: form.is_active,
            email_verified_at: Some(laravel::now().timestamp()),
            password: &form.password,
        })
        .await?;

        create!(UserProfile {
            user_id: user.id,
            employee_number: &form.employee_number,
            full_name: &form.full_name,
            department: &form.department,
            position: &form.position,
            phone: form.phone.clone(),
            avatar_path: avatar_path.clone(),
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(redirect!(index).with("status", "Pengguna berhasil ditambahkan."))
}

pub async fn update(mut user: User, Valid(form): Valid<UpdateUser>) -> laravel::Result<Redirect> {
    if let Some(existing_email) = User::first_where(User::email.eq(&form.email)).await?
        && existing_email.id != user.id
    {
        laravel::validation::invalid!(email => "Email sudah digunakan pengguna lain.");
    }

    if let Some(existing_emp) =
        UserProfile::first_where(UserProfile::employee_number.eq(&form.employee_number)).await?
        && existing_emp.user_id != user.id
    {
        laravel::validation::invalid!(employee_number => "Nomor induk sudah digunakan pengguna lain.");
    }

    let new_avatar = match form.avatar {
        Some(file) => Some(file.store("avatars").disk("public").await?),
        None => None,
    };

    db::transaction(async |_| {
        update!(user {
            name: &form.full_name,
            email: &form.email,
            role: form.role,
            is_active: form.is_active,
        })
        .await?;

        if let Some(password) = &form.password {
            update!(user { password }).await?;
        }

        if let Some(mut profile) = UserProfile::first_where(UserProfile::user_id.eq(user.id)).await?
        {
            let avatar_path = new_avatar.clone().or_else(|| profile.avatar_path.clone());
            update!(profile {
                employee_number: &form.employee_number,
                full_name: &form.full_name,
                department: &form.department,
                position: &form.position,
                phone: form.phone.clone(),
                avatar_path,
            })
            .await?;
        } else {
            create!(UserProfile {
                user_id: user.id,
                employee_number: &form.employee_number,
                full_name: &form.full_name,
                department: &form.department,
                position: &form.position,
                phone: form.phone.clone(),
                avatar_path: new_avatar.clone(),
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    Ok(redirect!(index).with("status", "Data pengguna berhasil diperbarui."))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    user: User,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::delete, &user).await?;

    let sample_paths = FaceSample::query()
        .filter(FaceSample::user_id.eq(user.id))
        .pluck(FaceSample::image_path)
        .await?;

    user.delete().await?;

    for path in sample_paths {
        let _ = storage::delete(&path).await;
    }

    Ok(redirect!(index).with("status", "Pengguna berhasil dihapus."))
}
