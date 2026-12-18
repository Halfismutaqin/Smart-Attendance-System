use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attendance_schedule_assignments", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table
                .foreign_id("schedule_id")
                .references("attendance_schedules")
                .restrict_on_delete();
            table.date("effective_from");
            table.date("effective_to").nullable();
            table.timestamps();

            table.unique(["user_id", "schedule_id", "effective_from"]);
            table.index(["user_id", "effective_from", "effective_to"]);
        })
        .await
}
