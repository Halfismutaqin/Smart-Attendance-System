use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    attendance, auth, dashboard, device_keys, devices, face_registrations, holidays, kiosk,
    reports, schedules, settings, users,
};
use crate::http::middleware::ensure_active_user;

pub fn routes(route: &mut Router) {
    route.get("/", async || Redirect::to("/dashboard"));

    // Standalone public Tablet Kiosk (no login required, auto face detection)
    route.get("/kiosk", kiosk::index);
    route
        .post("/kiosk/scan", kiosk::scan)
        .middleware((
            Throttle::per_minute(60).bucket("kiosk-scan"),
            LimitUploads::megabytes(6),
        ));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
    });

    route
        .middleware((Authenticate, ensure_active_user))
        .group(|route| {
            route.post("/logout", auth::logout);
            route.get("/dashboard", dashboard::index);

            // Users
            route.get("/users", users::index);
            route.post("/users", users::store);
            route.put("/users/{user}", users::update);
            route.delete("/users/{user}", users::destroy);

            // Face Registration
            route.get("/face-registration", face_registrations::index);
            route.post("/face-registration/{user}", face_registrations::store);
            route.delete("/face-registration/{user}", face_registrations::destroy);

            // Attendance, Manual Attendance & Private Proof Photos
            route.get("/attendance", attendance::index);
            route.post("/attendance/manual", kiosk::manual_store);
            route.get("/attendance/{attendance}/photo/{kind}", attendance::proof_photo);

            // Schedules & Holidays
            route.get("/schedules", schedules::index);
            route.post("/schedules", schedules::store);
            route.put("/schedules/{attendance_schedule}", schedules::update);
            route.delete("/schedules/{attendance_schedule}", schedules::destroy);
            route.post("/schedule-assignments", schedules::assign);
            route.delete(
                "/schedule-assignments/{attendance_schedule_assignment}",
                schedules::unassign,
            );
            route.post("/holidays", holidays::store);
            route.delete("/holidays/{holiday}", holidays::destroy);

            // Devices & API Keys
            route.get("/devices", devices::index);
            route.post("/devices", devices::store);
            route.put("/devices/{device}", devices::update);
            route.delete("/devices/{device}", devices::destroy);
            route.post("/devices/{device}/keys", device_keys::store);
            route.delete("/device-keys/{device_api_key}", device_keys::destroy);

            // Reports & CSV Export
            route.get("/reports", reports::index);
            route.get("/reports/export", reports::export);

            // Settings
            route.get("/settings", settings::index);
            route.put("/settings", settings::update);
        });

    route.fallback(async || laravel::abort(404));
}
