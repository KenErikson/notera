use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE reading_positions (
        score_id INTEGER NOT NULL REFERENCES scores(id) ON DELETE CASCADE,
        revision INTEGER NOT NULL,
        page INTEGER NOT NULL,
        note INTEGER,
        PRIMARY KEY (score_id, revision)
    )",
    )
    .statement()
    .await?;
    Ok(())
}
