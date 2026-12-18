use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attendance_logs", |table| {
            table.id();
            table.string("idempotency_key").length(128).nullable().unique();
            table.foreign_id("device_id").nullable().references("devices").null_on_delete();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table
                .foreign_id("attendance_id")
                .nullable()
                .references("attendance")
                .null_on_delete();
            table.string("event_type").length(40);
            table.float("similarity_score").nullable();
            table.float("threshold_used").nullable();
            table.string("model_version").length(64).nullable();
            table.timestamp_tz("captured_at");
            table.string("proof_image_path").length(512).nullable();
            table.jsonb("request_metadata").nullable();
            table.text("message");
            table.timestamps();

            table.index(["created_at"]);
            table.index(["device_id", "event_type"]);
        })
        .await
}
