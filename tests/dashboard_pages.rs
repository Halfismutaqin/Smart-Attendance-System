use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admin_can_open_all_eight_dashboard_menu_pages(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let pages = [
        ("/dashboard", "Dashboard"),
        ("/users", "Users/Index"),
        ("/face-registration", "FaceRegistration/Index"),
        ("/attendance", "Attendance/Index"),
        ("/schedules", "Schedules/Index"),
        ("/devices", "Devices/Index"),
        ("/reports", "Reports/Index"),
        ("/settings", "Settings/Index"),
    ];

    for (path, component) in pages {
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component);
    }

    Ok(())
}

#[laravel::test]
async fn regular_employee_is_forbidden_from_admin_pages(app: Application) -> laravel::Result<()> {
    let employee = User::factory().create().await?;

    app.get("/dashboard").acting_as(&employee).await.assert_ok();
    app.get("/attendance").acting_as(&employee).await.assert_ok();

    for restricted in [
        "/users",
        "/face-registration",
        "/schedules",
        "/devices",
        "/reports",
        "/settings",
    ] {
        app.get(restricted).acting_as(&employee).await.assert_forbidden();
    }

    Ok(())
}
