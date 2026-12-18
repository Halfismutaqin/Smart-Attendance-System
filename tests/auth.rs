use app::models::{AttendanceSchedule, Device, Setting, User, UserProfile};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn active_users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        email: "admin@example.com",
        password: "secret-password",
    })
    .await?;

    let login = app
        .post("/login")
        .form([("email", "admin@example.com"), ("password", "secret-password")])
        .await;

    login.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    app.get("/dashboard")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard");

    let logout = app.post("/logout").with_cookies_from(&login).await;
    logout.assert_redirect_to("/login").assert_guest();

    Ok(())
}

#[laravel::test]
async fn inactive_users_cannot_log_in(app: Application) -> laravel::Result<()> {
    create!(User::factory().inactive() {
        email: "disabled@example.com",
        password: "secret-password",
    })
    .await?;

    app.post("/login")
        .form([("email", "disabled@example.com"), ("password", "secret-password")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn database_seeder_populates_baseline_records(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::database).await;

    assert!(
        User::first_where(User::email.eq("admin@smartattendance.local"))
            .await?
            .is_some()
    );
    assert!(
        UserProfile::first_where(UserProfile::employee_number.eq("ADM-001"))
            .await?
            .is_some()
    );
    assert!(
        AttendanceSchedule::first_where(AttendanceSchedule::code.eq("REG-01"))
            .await?
            .is_some()
    );
    assert!(
        Device::first_where(Device::device_id.eq("ESP32-CAM-001"))
            .await?
            .is_some()
    );
    assert!(Setting::get_f64("face_similarity_threshold", 0.0).await? > 0.0);

    Ok(())
}
