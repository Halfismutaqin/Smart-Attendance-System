use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::civil::Date;

use crate::models::{Attendance, AttendanceStatus, Setting, User, UserPolicy};

#[laravel::query]
pub struct AttendanceFilters {
    pub date_from: Option<Date>,
    pub date_to: Option<Date>,
    pub status: Option<AttendanceStatus>,
    pub search: Option<String>,
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    Query(filters): Query<AttendanceFilters>,
) -> laravel::Result<Page> {
    let tz_name = Setting::get_string("attendance_timezone", "Asia/Jakarta").await?;
    let today = laravel::now()
        .in_tz(&tz_name)
        .map(|z| z.date())
        .unwrap_or_else(|_| laravel::time::today());

    let date_from = filters.date_from.unwrap_or_else(|| today.minus(7.days()));
    let date_to = filters.date_to.unwrap_or(today);

    let mut query = Attendance::query()
        .with((
            Attendance::user.with(User::profile),
            Attendance::device,
            Attendance::schedule,
        ))
        .filter(Attendance::attendance_date.ge(date_from))
        .filter(Attendance::attendance_date.le(date_to))
        .order_by(Attendance::attendance_date.desc())
        .order_by(Attendance::id.desc());

    if !actor.can_manage_attendance() {
        query = query.filter(Attendance::user_id.eq(actor.id));
    }

    if let Some(status) = filters.status {
        query = query.filter(Attendance::status.eq(status));
    }

    let mut records = query.limit(200).get().await?;

    if let Some(search) = filters.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let needle = search.to_lowercase();
        records.retain(|row| {
            let user = &*row.user;
            let name_match = user.name.to_lowercase().contains(&needle) || user.email.to_lowercase().contains(&needle);
            let profile_match = user.profile.as_ref().is_some_and(|p| {
                p.full_name.to_lowercase().contains(&needle)
                    || p.employee_number.to_lowercase().contains(&needle)
                    || p.department.to_lowercase().contains(&needle)
            });
            name_match || profile_match
        });
    }

    let users = if actor.can_manage_attendance() {
        User::query()
            .with(User::profile)
            .filter(User::is_active.eq(true))
            .order_by(User::name)
            .get()
            .await?
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Attendance/Index",
        props! {
            records,
            users,
            today => today.to_string(),
            can_manual => actor.can_manage_attendance(),
            filters => serde_json::json!({
                "date_from": date_from.to_string(),
                "date_to": date_to.to_string(),
                "status": filters.status,
                "search": filters.search.unwrap_or_default(),
            }),
        },
    ))
}

pub async fn proof_photo(
    Authenticated(actor): Authenticated<User>,
    attendance: Attendance,
    Params((_, kind)): Params<(i64, String)>,
) -> laravel::Result<Response> {
    if !actor.can_manage_attendance() && attendance.user_id != actor.id {
        actor.authorize(UserPolicy::view_any, ()).await?;
    }

    let path = match kind.as_str() {
        "check_in" => attendance.check_in_photo_path.as_deref(),
        "check_out" => attendance.check_out_photo_path.as_deref(),
        _ => None,
    };

    let Some(relative_path) = path else {
        laravel::abort!(404);
    };

    let bytes = storage::get(relative_path).await?;
    Ok(bytes
        .with_header("content-type", "image/jpeg")
        .with_header("cache-control", "private, max-age=300"))
}
