use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("test_models", |table| {
            table.id();
            table.string("name").nullable();
        })
        .await
}
