use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("face_profiles", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("model_name").length(64);
            table.string("model_version").length(64);
            table.integer("embedding_dim");
            table.text("centroid_embedding");
            table.integer("sample_count").default(0);
            table.boolean("is_active").default(true);
            table.timestamp_tz("registered_at");
            table.timestamps();

            table.index(["model_version", "is_active"]);
        })
        .await
}
