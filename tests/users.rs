use app::models::{User, UserProfile, UserRole};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admin_can_create_update_and_delete_users(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let create_res = app
        .post("/users")
        .acting_as(&admin)
        .form([
            ("employee_number", "EMP-2026-001"),
            ("full_name", "Andi Pratama"),
            ("email", "andi@example.com"),
            ("password", "secret1234"),
            ("department", "Engineering"),
            ("position", "Backend Engineer"),
            ("phone", "08123456789"),
            ("role", "employee"),
            ("is_active", "true"),
        ])
        .await;

    create_res.assert_redirect_to("/users");

    let created = User::first_where(User::email.eq("andi@example.com"))
        .await?
        .expect("created user");
    let profile = UserProfile::first_where(UserProfile::user_id.eq(created.id))
        .await?
        .expect("created profile");
    assert_eq!(profile.employee_number, "EMP-2026-001");
    assert_eq!(profile.department, "Engineering");

    app.put(format!("/users/{}", created.id))
        .acting_as(&admin)
        .form([
            ("employee_number", "EMP-2026-001"),
            ("full_name", "Andi Pratama Updated"),
            ("email", "andi@example.com"),
            ("department", "Platform"),
            ("position", "Senior Engineer"),
            ("role", "operator"),
            ("is_active", "true"),
        ])
        .await
        .assert_redirect_to("/users");

    let refreshed = User::find_or_fail(created.id).await?;
    assert_eq!(refreshed.role, UserRole::Operator);
    let refreshed_profile = UserProfile::first_where(UserProfile::user_id.eq(created.id))
        .await?
        .expect("profile");
    assert_eq!(refreshed_profile.department, "Platform");

    app.delete(format!("/users/{}", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/users");

    assert!(User::find(created.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn non_admin_employees_cannot_create_users(app: Application) -> laravel::Result<()> {
    let employee = User::factory().create().await?;

    app.post("/users")
        .acting_as(&employee)
        .form([
            ("employee_number", "EMP-999"),
            ("full_name", "Blocked User"),
            ("email", "blocked@example.com"),
            ("password", "secret1234"),
            ("department", "Ops"),
            ("position", "Staff"),
            ("role", "employee"),
            ("is_active", "true"),
        ])
        .await
        .assert_forbidden();

    assert!(
        User::first_where(User::email.eq("blocked@example.com"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn duplicate_employee_number_is_rejected(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let existing = User::factory().create().await?;
    create!(UserProfile {
        user_id: existing.id,
        employee_number: "DUP-001",
        full_name: "Existing",
        department: "HR",
        position: "Staff",
        phone: Option::<String>::None,
        avatar_path: Option::<String>::None,
    })
    .await?;

    app.post("/users")
        .acting_as(&admin)
        .form([
            ("employee_number", "DUP-001"),
            ("full_name", "Second Person"),
            ("email", "second@example.com"),
            ("password", "secret1234"),
            ("department", "HR"),
            ("position", "Staff"),
            ("role", "employee"),
            ("is_active", "true"),
        ])
        .await
        .assert_invalid(&["employee_number"]);

    Ok(())
}
