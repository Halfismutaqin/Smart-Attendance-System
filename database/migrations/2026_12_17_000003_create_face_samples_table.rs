use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("face_samples", |table| {
            table.id();
            table.foreign_id("face_profile_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("image_path").length(512);
            table.text("embedding");
            table.string("model_version").length(64);
            table.float("quality_score").default(0.0);
            table.jsonb("bbox_json").nullable();
            table.timestamps();

            table.index(["face_profile_id"]);
            table.index(["user_id"]);
        })
        .await
}
