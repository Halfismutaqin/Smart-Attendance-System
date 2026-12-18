use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_profiles", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("employee_number").length(64).unique();
            table.string("full_name").length(150);
            table.string("department").length(120);
            table.string("position").length(120);
            table.string("phone").length(32).nullable();
            table.string("avatar_path").length(512).nullable();
            table.timestamps();

            table.index(["department"]);
        })
        .await
}
