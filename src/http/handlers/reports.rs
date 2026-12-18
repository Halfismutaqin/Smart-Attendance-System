use laravel::auth::Authenticated;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::{self, Date};
use serde::Serialize;

use crate::models::{Attendance, AttendanceStatus, Setting, User, UserPolicy};

#[laravel::query]
pub struct ReportFilters {
    pub period: Option<String>, // "daily" or "monthly"
    pub date: Option<Date>,
    pub month: Option<String>, // "YYYY-MM"
    pub department: Option<String>,
}

#[derive(Serialize)]
pub struct UserAttendanceRecap {
    pub user_id: i64,
    pub employee_number: String,
    pub full_name: String,
    pub department: String,
    pub position: String,
    pub present_days: usize,
    pub late_days: usize,
    pub absent_days: usize,
    pub total_late_minutes: i32,
}

async fn resolve_date_range(filters: &ReportFilters) -> laravel::Result<(String, Date, Date)> {
    let tz_name = Setting::get_string("attendance_timezone", "Asia/Jakarta").await?;
    let today = laravel::now()
        .in_tz(&tz_name)
        .map(|z| z.date())
        .unwrap_or_else(|_| laravel::time::today());

    let period = filters.period.as_deref().unwrap_or("monthly");
    if period == "daily" {
        let day = filters.date.unwrap_or(today);
        return Ok(("daily".to_owned(), day, day));
    }

    let (year, month) = filters
        .month
        .as_deref()
        .and_then(|m| {
            let (y, mo) = m.split_once('-')?;
            Some((y.parse::<i16>().ok()?, mo.parse::<i8>().ok()?))
        })
        .unwrap_or((today.year(), today.month()));

    let start = civil::date(year, month.clamp(1, 12), 1);
    let end = start.last_of_month();
    Ok(("monthly".to_owned(), start, end))
}

async fn build_recap(
    start: Date,
    end: Date,
    department: Option<&str>,
) -> laravel::Result<Vec<UserAttendanceRecap>> {
    let mut users = User::query()
        .with(User::profile)
        .filter(User::is_active.eq(true))
        .order_by(User::name)
        .get()
        .await?;

    if let Some(dept) = department.map(str::trim).filter(|s| !s.is_empty()) {
        let dept_lower = dept.to_lowercase();
        users.retain(|u| {
            u.profile
                .as_ref()
                .is_some_and(|p| p.department.to_lowercase() == dept_lower)
        });
    }

    let attendances = Attendance::query()
        .filter(Attendance::attendance_date.ge(start))
        .filter(Attendance::attendance_date.le(end))
        .get()
        .await?;

    let total_days = (start.diff_in_days(&end) + 1).max(1) as usize;

    let mut recaps = Vec::with_capacity(users.len());
    for user in users {
        let user_rows: Vec<&Attendance> = attendances
            .iter()
            .filter(|a| a.user_id == user.id)
            .collect();

        let present_days = user_rows
            .iter()
            .filter(|a| a.status == AttendanceStatus::Present)
            .count();
        let late_days = user_rows
            .iter()
            .filter(|a| a.status == AttendanceStatus::Late)
            .count();
        let total_late_minutes: i32 = user_rows.iter().map(|a| a.late_minutes).sum();
        let absent_days = total_days.saturating_sub(present_days + late_days);

        let (emp_no, full_name, dept, pos) = match user.profile.as_ref() {
            Some(p) => (
                p.employee_number.clone(),
                p.full_name.clone(),
                p.department.clone(),
                p.position.clone(),
            ),
            None => (
                format!("USR-{}", user.id),
                user.name.clone(),
                "-".to_owned(),
                "-".to_owned(),
            ),
        };

        recaps.push(UserAttendanceRecap {
            user_id: user.id,
            employee_number: emp_no,
            full_name,
            department: dept,
            position: pos,
            present_days,
            late_days,
            absent_days,
            total_late_minutes,
        });
    }

    Ok(recaps)
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    Query(filters): Query<ReportFilters>,
) -> laravel::Result<Page> {
    actor.authorize(UserPolicy::view_any, ()).await?;

    let (period, start, end) = resolve_date_range(&filters).await?;
    let recaps = build_recap(start, end, filters.department.as_deref()).await?;

    Ok(inertia::render(
        "Reports/Index",
        props! {
            recaps,
            filters => serde_json::json!({
                "period": period,
                "date": start.to_string(),
                "month": format!("{:04}-{:02}", start.year(), start.month()),
                "department": filters.department.unwrap_or_default(),
                "start": start.to_string(),
                "end": end.to_string(),
            }),
        },
    ))
}

pub async fn export(
    Authenticated(actor): Authenticated<User>,
    Query(filters): Query<ReportFilters>,
) -> laravel::Result<Download> {
    actor.authorize(UserPolicy::view_any, ()).await?;

    let (period, start, end) = resolve_date_range(&filters).await?;
    let recaps = build_recap(start, end, filters.department.as_deref()).await?;

    let mut csv = String::from(
        "Nomor Induk,Nama Lengkap,Departemen,Jabatan,Hadir,Terlambat,Tidak Hadir,Total Menit Terlambat\n",
    );

    for row in recaps {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            escape_csv(&row.employee_number),
            escape_csv(&row.full_name),
            escape_csv(&row.department),
            escape_csv(&row.position),
            row.present_days,
            row.late_days,
            row.absent_days,
            row.total_late_minutes
        ));
    }

    let filename = format!("laporan-absensi-{}-{}-sd-{}.csv", period, start, end);
    Ok(Download::new(filename, csv))
}

fn escape_csv(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}
