use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tags", |table| {
            table.id();
            table.json("name");
            table.json("slug");
            table.string("type").nullable();
            table.integer("order_column").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("taggables", |table| {
            table.foreign_id("tag_id").constrained().cascade_on_delete();
            table.morphs("taggable");
            table.unique(["tag_id", "taggable_id", "taggable_type"]);
        })
        .await
}
