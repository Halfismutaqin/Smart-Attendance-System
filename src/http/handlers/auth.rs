use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", props! {})
}

pub async fn login(auth: Auth<User>, input: ValidRequest<LoginInput>) -> laravel::Result<Redirect> {
    let key = format!("login:{}|{}", input.email, input.request().ip());
    rate_limit::attempt(&key, Limit::per_minute(5)).await??;

    let Some(user) = auth.validate(&input.email, &input.password).await? else {
        invalid!(email => "Email atau kata sandi tidak sesuai.");
    };

    if !user.is_active {
        invalid!(email => "Akun ini sedang dinonaktifkan. Hubungi administrator.");
    }

    rate_limit::clear(&key).await?;
    auth.login(&user).remember(input.remember).await?;

    Ok(Redirect::intended(dashboard::index, ()))
}

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(show_login))
}
