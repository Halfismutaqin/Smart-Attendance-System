use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil::{Date, Time, Weekday};

use crate::models::User;

#[model]
pub struct AttendanceSchedule {
    pub id: i64,
    pub code: String,
    pub name: String,
    #[default]
    pub work_days: i32,
    pub check_in_start: Time,
    pub check_in_time: Time,
    #[default]
    pub late_tolerance_minutes: i32,
    pub check_out_start: Time,
    pub check_out_time: Time,
    pub check_out_end: Time,
    #[default]
    pub duplicate_cooldown_seconds: i32,
    #[default]
    pub is_default: bool,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many(foreign_key = "schedule_id")]
    pub assignments: HasMany<AttendanceScheduleAssignment>,
}

impl AttendanceSchedule {
    pub fn includes_weekday(&self, weekday: Weekday) -> bool {
        let bit = match weekday {
            Weekday::Monday => 1 << 0,
            Weekday::Tuesday => 1 << 1,
            Weekday::Wednesday => 1 << 2,
            Weekday::Thursday => 1 << 3,
            Weekday::Friday => 1 << 4,
            Weekday::Saturday => 1 << 5,
            Weekday::Sunday => 1 << 6,
        };
        (self.work_days & bit) != 0
    }
}

#[factory(AttendanceSchedule)]
pub struct AttendanceScheduleFactory;

impl AttendanceScheduleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AttendanceSchedule> {
        let code = format!("SCH-{}", fake.number(1000..9999));
        create!(AttendanceSchedule {
            code,
            name: "Regular Office Hours",
            work_days: 31, // Mon-Fri
            check_in_start: Time::constant(6, 0, 0, 0),
            check_in_time: Time::constant(8, 0, 0, 0),
            late_tolerance_minutes: 15,
            check_out_start: Time::constant(16, 0, 0, 0),
            check_out_time: Time::constant(17, 0, 0, 0),
            check_out_end: Time::constant(22, 0, 0, 0),
            duplicate_cooldown_seconds: 300,
            is_default: false,
            is_active: true,
        })
    }
}

#[model]
pub struct AttendanceScheduleAssignment {
    pub id: i64,
    pub user_id: i64,
    pub schedule_id: i64,
    pub effective_from: Date,
    pub effective_to: Option<Date>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "schedule_id")]
    pub schedule: BelongsTo<AttendanceSchedule>,
}

#[model]
pub struct Holiday {
    pub id: i64,
    pub holiday_date: Date,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub is_national: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
