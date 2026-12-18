use laravel::testing::prelude::*;

#[laravel::test]
async fn root_redirects_to_dashboard(app: Application) {
    app.get("/").await.assert_redirect_to("/dashboard");
}
