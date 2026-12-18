use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("devices", |table| {
            table.id();
            table.string("device_id").length(64).unique();
            table.string("name").length(120);
            table.string("location").length(191);
            table.string("status").length(24).default("offline");
            table.timestamp_tz("last_heartbeat_at").nullable();
            table.string("firmware_version").length(64).nullable();
            table.string("ip_address").length(64).nullable();
            table.boolean("is_active").default(true);
            table.timestamps();

            table.index(["status", "is_active"]);
        })
        .await
}
