use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("device_logs", |table| {
            table.id();
            table.foreign_id("device_id").constrained().cascade_on_delete();
            table.string("level").length(16).default("info");
            table.string("event_type").length(64);
            table.text("message");
            table.jsonb("metadata").nullable();
            table.string("ip_address").length(64).nullable();
            table.timestamps();

            table.index(["device_id", "created_at"]);
        })
        .await
}
