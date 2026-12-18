use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("device_api_keys", |table| {
            table.id();
            table.foreign_id("device_id").constrained().cascade_on_delete();
            table.string("name").length(120);
            table.string("key_prefix").length(16);
            table.string("key_hash").length(128).unique();
            table.timestamp_tz("last_used_at").nullable();
            table.timestamp_tz("expires_at").nullable();
            table.timestamp_tz("revoked_at").nullable();
            table.timestamps();

            table.index(["device_id", "revoked_at"]);
        })
        .await
}
