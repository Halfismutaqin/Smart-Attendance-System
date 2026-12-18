use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{
    Attendance, AttendanceLog, AttendanceStatus, Device, DeviceStatus, Setting, User,
};

#[derive(Serialize)]
struct DailyTrendPoint {
    date: String,
    present: usize,
    late: usize,
    absent: usize,
}

#[laravel::auth::page(home)]
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let tz_name = Setting::get_string("attendance_timezone", "Asia/Jakarta").await?;
    let offline_after = Setting::get_i64("device_offline_after_seconds", 180).await?;
    let now = laravel::now();
    let local_now = now
        .in_tz(&tz_name)
        .unwrap_or_else(|_| now.clone());
    let today = local_now.date();

    let total_users = User::query().filter(User::is_active.eq(true)).count().await? as usize;

    let today_rows = Attendance::query()
        .filter(Attendance::attendance_date.eq(today))
        .get()
        .await?;

    let today_present = today_rows
        .iter()
        .filter(|a| a.status == AttendanceStatus::Present)
        .count();
    let today_late = today_rows
        .iter()
        .filter(|a| a.status == AttendanceStatus::Late)
        .count();
    let attended_today = today_present + today_late;
    let today_absent = total_users.saturating_sub(attended_today);

    let now_ts = now.timestamp();
    let devices = Device::query().filter(Device::is_active.eq(true)).get().await?;
    let active_devices = devices
        .iter()
        .filter(|d| {
            d.status != DeviceStatus::Maintenance
                && d.last_heartbeat_at
                    .is_some_and(|hb| hb.diff_in_seconds(&now_ts) <= offline_after)
        })
        .count();
    let total_devices = devices.len();

    // 7-day trend
    let start_date = today.minus(6.days());
    let week_rows = Attendance::query()
        .filter(Attendance::attendance_date.ge(start_date))
        .filter(Attendance::attendance_date.le(today))
        .get()
        .await?;

    let mut chart = Vec::with_capacity(7);
    for offset in (0..7).rev() {
        let day = today.minus(offset.days());
        let p = week_rows
            .iter()
            .filter(|a| a.attendance_date == day && a.status == AttendanceStatus::Present)
            .count();
        let l = week_rows
            .iter()
            .filter(|a| a.attendance_date == day && a.status == AttendanceStatus::Late)
            .count();
        let ab = total_users.saturating_sub(p + l);
        chart.push(DailyTrendPoint {
            date: day.to_string(),
            present: p,
            late: l,
            absent: ab,
        });
    }

    let recent_activity = AttendanceLog::query()
        .with((AttendanceLog::user, AttendanceLog::device))
        .order_by(AttendanceLog::created_at.desc())
        .limit(15)
        .get()
        .await?;

    Ok(inertia::render(
        "Dashboard",
        props! {
            user,
            stats => serde_json::json!({
                "total_users": total_users,
                "today_present": today_present,
                "today_late": today_late,
                "today_absent": today_absent,
                "active_devices": active_devices,
                "total_devices": total_devices,
                "today": today.to_string(),
            }),
            chart,
            recent_activity,
        },
    ))
}
