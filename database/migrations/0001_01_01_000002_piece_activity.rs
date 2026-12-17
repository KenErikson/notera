use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE pieces ADD COLUMN tags TEXT NOT NULL DEFAULT ''").statement().await?;
    tx.query("ALTER TABLE pieces ADD COLUMN activity INTEGER NOT NULL DEFAULT 0").statement().await?;
    tx.query("UPDATE pieces SET activity = COALESCE(unixepoch(max(updated_at, COALESCE((SELECT max(created_at) FROM scores WHERE piece_id = pieces.id), updated_at))), 0) * 1000000").statement().await?;
    Ok(())
}
