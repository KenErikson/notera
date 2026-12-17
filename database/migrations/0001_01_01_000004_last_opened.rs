use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE pieces ADD COLUMN last_score_id INTEGER REFERENCES scores(id) ON DELETE SET NULL")
        .statement().await?;
    Ok(())
}
