use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attendance", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("device_id").nullable().references("devices").null_on_delete();
            table
                .foreign_id("schedule_id")
                .nullable()
                .references("attendance_schedules")
                .null_on_delete();
            table.date("attendance_date");
            table.timestamp_tz("check_in_at").nullable();
            table.timestamp_tz("check_out_at").nullable();
            table.string("status").length(24).default("present");
            table.integer("late_minutes").default(0);
            table.float("check_in_confidence").nullable();
            table.float("check_out_confidence").nullable();
            table.string("check_in_photo_path").length(512).nullable();
            table.string("check_out_photo_path").length(512).nullable();
            table.text("notes").nullable();
            table.timestamps();

            table.unique(["user_id", "attendance_date"]);
            table.index(["attendance_date", "status"]);
            table.index(["user_id", "attendance_date"]);
        })
        .await
}
