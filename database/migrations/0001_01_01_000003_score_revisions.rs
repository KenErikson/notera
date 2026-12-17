use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Zero denotes the immutable original in private storage, including old imports.
    tx.query("ALTER TABLE scores ADD COLUMN active_revision INTEGER NOT NULL DEFAULT 0")
        .statement().await?;
    tx.query("CREATE TABLE revisions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        score_id INTEGER NOT NULL REFERENCES scores(id) ON DELETE CASCADE,
        parent_id INTEGER NOT NULL,
        operation TEXT NOT NULL,
        snapshot TEXT NOT NULL,
        format_version INTEGER NOT NULL DEFAULT 1,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    )").statement().await?;
    tx.query("CREATE INDEX revisions_score ON revisions(score_id, id)").statement().await?;
    Ok(())
}
