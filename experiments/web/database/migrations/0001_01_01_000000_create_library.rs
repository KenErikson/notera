use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("users", |table| {
        table.id();
        table.string("email").unique();
        table.string("password");
        table.remember_token();
        table.timestamps();
    }).await?;
    tx.schema().create("scores", |table| {
        table.id();
        table.foreign_id("user_id").constrained();
        table.string("path").unique();
        table.timestamps();
    }).await
}
