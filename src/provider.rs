//! The service provider: `TagsServiceProvider`.

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

/// Registers the [`TagsConfig`](crate::TagsConfig) section and the `tags` and `taggables`
/// migration:
///
/// ```ignore
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(laravel_tags::TagsServiceProvider);
///     })
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct TagsServiceProvider;

laravel::db::migrations!(fn migrations = "database/migrations");

impl ServiceProvider for TagsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
    }
}
