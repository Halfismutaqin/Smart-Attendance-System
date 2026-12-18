mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn ensure_active_user(
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && !user.is_active
    {
        auth.logout().await?;
        laravel::abort!(403, "Akun ini telah dinonaktifkan.");
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_admin(
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(401);
    };

    if !user.is_admin() {
        laravel::abort!(403, "Akses khusus administrator.");
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_manager(
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(401);
    };

    if !user.can_manage_attendance() {
        laravel::abort!(403, "Akses ditolak untuk peran ini.");
    }

    Ok(next.run(request).await)
}
