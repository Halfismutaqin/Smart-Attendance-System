use laravel::auth::{Authenticatable, RememberToken, policy};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Attendance, AttendanceScheduleAssignment, FaceProfile, UserProfile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    Admin,
    Operator,
    Employee,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[default]
    pub role: UserRole,
    #[default]
    pub is_active: bool,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_one]
    pub profile: HasOne<Option<UserProfile>>,
    #[has_one]
    pub face_profile: HasOne<Option<FaceProfile>>,
    #[has_many]
    pub attendances: HasMany<Attendance>,
    #[has_many]
    pub schedule_assignments: HasMany<AttendanceScheduleAssignment>,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role == UserRole::Admin
    }

    pub fn can_manage_attendance(&self) -> bool {
        matches!(self.role, UserRole::Admin | UserRole::Operator)
    }
}

pub struct UserPolicy;

#[policy]
impl UserPolicy {
    pub fn view_any(user: &User) -> bool {
        user.can_manage_attendance()
    }

    pub fn create(user: &User) -> bool {
        user.is_admin()
    }

    pub fn update(user: &User, target: &User) -> bool {
        user.is_admin() || user.id == target.id
    }

    pub fn delete(user: &User, target: &User) -> bool {
        user.is_admin() && user.id != target.id
    }

    pub fn manage_biometrics(user: &User) -> bool {
        user.can_manage_attendance()
    }

    pub fn manage_devices(user: &User) -> bool {
        user.is_admin()
    }

    pub fn manage_schedules(user: &User) -> bool {
        user.can_manage_attendance()
    }

    pub fn manage_settings(user: &User) -> bool {
        user.is_admin()
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            role: UserRole::Employee,
            is_active: true,
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(UserRole::Admin))
    }

    pub fn operator(self) -> Self {
        self.state(|user, _| user.role(UserRole::Operator))
    }

    pub fn inactive(self) -> Self {
        self.state(|user, _| user.is_active(false))
    }
}
