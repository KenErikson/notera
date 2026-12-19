use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("users", |table| {
        table.id();
        table.string("email").unique();
        table.string("password");
        table.remember_token();
        table.timestamps();
    }).await?;
    tx.schema().create("pieces", |table| {
        table.id();
        table.foreign_id("user_id").constrained();
        table.string("title");
        table.string("composer");
        table.string("collection");
        table.text("tags").default("");
        table.big_integer("activity").default(0);
        table.foreign_id("last_score_id").nullable().references("scores").null_on_delete();
        table.timestamps();
    }).await?;
    tx.schema().create("scores", |table| {
        table.id();
        table.foreign_id("user_id").constrained();
        table.foreign_id("piece_id").constrained();
        table.big_integer("active_revision").default(0);
        table.string("filename");
        table.string("checksum");
        table.string("status");
        table.string("path").unique();
        table.timestamps();
    }).await?;
    tx.schema().create("revisions", |table| {
        table.id();
        table.foreign_id("score_id").constrained().cascade_on_delete();
        table.big_integer("parent_id");
        table.text("operation");
        table.text("snapshot");
        table.integer("format_version").default(1);
        table.timestamps();
        table.index(["score_id", "id"]);
    }).await?;
    tx.schema().create("reading_positions", |table| {
        table.foreign_id("score_id").constrained().cascade_on_delete();
        table.big_integer("revision");
        table.integer("page");
        table.integer("note").nullable();
        table.primary(["score_id", "revision"]);
    }).await
}
