use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("holidays", |table| {
            table.id();
            table.date("holiday_date").unique();
            table.string("name").length(150);
            table.text("description").nullable();
            table.boolean("is_national").default(true);
            table.timestamps();
        })
        .await
}
