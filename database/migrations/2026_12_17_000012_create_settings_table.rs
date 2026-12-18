use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("settings", |table| {
            table.id();
            table.string("key").length(120).unique();
            table.text("value");
            table.string("value_type").length(24).default("string");
            table.string("group").length(64).default("general");
            table.text("description").nullable();
            table.foreign_id("updated_by").nullable().references("users").null_on_delete();
            table.timestamps();
        })
        .await
}
