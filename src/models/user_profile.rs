use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct UserProfile {
    pub id: i64,
    pub user_id: i64,
    pub employee_number: String,
    pub full_name: String,
    pub department: String,
    pub position: String,
    pub phone: Option<String>,
    pub avatar_path: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(UserProfile)]
pub struct UserProfileFactory;

impl UserProfileFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<UserProfile> {
        let code = format!("EMP-{:05}", fake.number(10000..99999));
        create!(UserProfile {
            user: User::factory(),
            employee_number: code,
            full_name: fake.name(),
            department: "Engineering",
            position: "Staff",
            phone: Option::<String>::None,
            avatar_path: Option::<String>::None,
        })
    }
}
