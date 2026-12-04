#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::model::{Hooks, model};
use laravel::prelude::*;
use laravel_tags::{HasTags, TagsConfig, TagsServiceProvider};

/// The PHP package's `TestModel`.
#[model(hooks)]
pub struct TestModel {
    pub id: i64,
    pub name: Option<String>,
}

impl HasTags for TestModel {}

impl Hooks for TestModel {
    async fn deleting(&self) -> laravel::Result<()> {
        self.detach_all_tags().await?;
        Ok(())
    }
}

laravel::db::migrations!(fn migrations = "tests/database/migrations");

pub fn configure(config: impl Fn(&mut TagsConfig) + Send + Sync + 'static) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DATABASE_URL", "sqlite::memory:"), ("APP_LOCALE", "en")])
        .with_providers(|providers| {
            providers.add(TagsServiceProvider);
        })
        .with_config(move |settings, _| config(settings.section_mut::<TagsConfig>()))
        .with_migrations(migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure(|_| {}).create()
}
