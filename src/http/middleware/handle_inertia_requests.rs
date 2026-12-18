use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{User, UserRole};

#[derive(Serialize)]
struct SharedUser {
    id: i64,
    name: String,
    email: String,
    role: UserRole,
    is_active: bool,
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let shared_user = user.map(|u| SharedUser {
            id: u.id,
            name: u.name,
            email: u.email,
            role: u.role,
            is_active: u.is_active,
        });

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => props! {
                user => shared_user,
            },
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
