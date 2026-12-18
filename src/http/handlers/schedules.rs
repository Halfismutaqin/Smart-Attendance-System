use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::{Date, Time};

use crate::models::{
    AttendanceSchedule, AttendanceScheduleAssignment, Holiday, User, UserPolicy,
};

#[laravel::input]
#[validate(authorize(UserPolicy::manage_schedules))]
pub struct StoreSchedule {
    #[validate(required, max_length(64), unique(AttendanceSchedule::code))]
    pub code: String,
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(min_value(1), max_value(127))]
    pub work_days: i32,
    pub check_in_start: Time,
    pub check_in_time: Time,
    #[validate(min_value(0), max_value(240))]
    pub late_tolerance_minutes: i32,
    pub check_out_start: Time,
    pub check_out_time: Time,
    pub check_out_end: Time,
    #[validate(min_value(0), max_value(7200))]
    pub duplicate_cooldown_seconds: i32,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[laravel::input]
#[validate(authorize(UserPolicy::manage_schedules))]
pub struct UpdateSchedule {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(min_value(1), max_value(127))]
    pub work_days: i32,
    pub check_in_start: Time,
    pub check_in_time: Time,
    #[validate(min_value(0), max_value(240))]
    pub late_tolerance_minutes: i32,
    pub check_out_start: Time,
    pub check_out_time: Time,
    pub check_out_end: Time,
    #[validate(min_value(0), max_value(7200))]
    pub duplicate_cooldown_seconds: i32,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[laravel::input]
#[validate(authorize(UserPolicy::manage_schedules))]
pub struct StoreScheduleAssignment {
    #[validate(exists(User::id))]
    pub user_id: i64,
    #[validate(exists(AttendanceSchedule::id))]
    pub schedule_id: i64,
    pub effective_from: Date,
    pub effective_to: Option<Date>,
}

fn default_true() -> bool {
    true
}

pub async fn index(Authenticated(actor): Authenticated<User>) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::manage_schedules, ()).await?;

    let schedules = AttendanceSchedule::query()
        .order_by(AttendanceSchedule::is_default.desc())
        .order_by(AttendanceSchedule::id.desc())
        .get()
        .await?;

    let assignments = AttendanceScheduleAssignment::query()
        .with((
            AttendanceScheduleAssignment::user,
            AttendanceScheduleAssignment::schedule,
        ))
        .order_by(AttendanceScheduleAssignment::effective_from.desc())
        .limit(100)
        .get()
        .await?;

    let holidays = Holiday::query()
        .order_by(Holiday::holiday_date.desc())
        .get()
        .await?;

    let users = User::query()
        .with(User::profile)
        .filter(User::is_active.eq(true))
        .order_by(User::name)
        .get()
        .await?;

    Ok(inertia::render(
        "Schedules/Index",
        props! {
            schedules,
            assignments,
            holidays,
            users,
        },
    ))
}

pub async fn store(Valid(form): Valid<StoreSchedule>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        if form.is_default {
            db::query!("UPDATE attendance_schedules SET is_default = false")
                .update()
                .await?;
        }

        create!(AttendanceSchedule {
            code: &form.code,
            name: &form.name,
            work_days: form.work_days,
            check_in_start: form.check_in_start,
            check_in_time: form.check_in_time,
            late_tolerance_minutes: form.late_tolerance_minutes,
            check_out_start: form.check_out_start,
            check_out_time: form.check_out_time,
            check_out_end: form.check_out_end,
            duplicate_cooldown_seconds: form.duplicate_cooldown_seconds,
            is_default: form.is_default,
            is_active: form.is_active,
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(redirect!(index).with("status", "Jadwal absensi berhasil ditambahkan."))
}

pub async fn update(
    mut schedule: AttendanceSchedule,
    Valid(form): Valid<UpdateSchedule>,
) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        if form.is_default {
            db::query!("UPDATE attendance_schedules SET is_default = false")
                .update()
                .await?;
        }

        update!(schedule {
            name: &form.name,
            work_days: form.work_days,
            check_in_start: form.check_in_start,
            check_in_time: form.check_in_time,
            late_tolerance_minutes: form.late_tolerance_minutes,
            check_out_start: form.check_out_start,
            check_out_time: form.check_out_time,
            check_out_end: form.check_out_end,
            duplicate_cooldown_seconds: form.duplicate_cooldown_seconds,
            is_default: form.is_default,
            is_active: form.is_active,
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(redirect!(index).with("status", "Jadwal absensi berhasil diperbarui."))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    schedule: AttendanceSchedule,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::manage_schedules, ()).await?;
    schedule.delete().await?;

    Ok(redirect!(index).with("status", "Jadwal absensi berhasil dihapus."))
}

pub async fn assign(Valid(form): Valid<StoreScheduleAssignment>) -> laravel::Result<Redirect> {
    if let Some(effective_to) = form.effective_to
        && effective_to < form.effective_from
    {
        laravel::validation::invalid!(effective_to => "Tanggal selesai harus setelah tanggal mulai.");
    }

    create!(AttendanceScheduleAssignment {
        user_id: form.user_id,
        schedule_id: form.schedule_id,
        effective_from: form.effective_from,
        effective_to: form.effective_to,
    })
    .await?;

    Ok(redirect!(index).with("status", "Penugasan jadwal berhasil disimpan."))
}

pub async fn unassign(
    Authenticated(actor): Authenticated<User>,
    assignment: AttendanceScheduleAssignment,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::manage_schedules, ()).await?;
    assignment.delete().await?;

    Ok(redirect!(index).with("status", "Penugasan jadwal berhasil dihapus."))
}
