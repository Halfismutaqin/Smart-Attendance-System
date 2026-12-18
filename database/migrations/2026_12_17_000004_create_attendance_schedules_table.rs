use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attendance_schedules", |table| {
            table.id();
            table.string("code").length(64).unique();
            table.string("name").length(120);
            table.integer("work_days").default(31);
            table.time("check_in_start");
            table.time("check_in_time");
            table.integer("late_tolerance_minutes").default(15);
            table.time("check_out_start");
            table.time("check_out_time");
            table.time("check_out_end");
            table.integer("duplicate_cooldown_seconds").default(300);
            table.boolean("is_default").default(false);
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await
}
