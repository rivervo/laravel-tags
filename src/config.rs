//! The package's settings: `config/tags.php`.

use std::fmt;
use std::sync::Arc;

use laravel::config::Section;

type SluggerFn = dyn Fn(&str) -> String + Send + Sync;

/// A custom slugger, the `slugger` setting: called with a tag's name, it returns the slug.
#[derive(Clone)]
pub struct Slugger(Arc<SluggerFn>);

impl Slugger {
    /// Wraps a closure `|name| slug`.
    pub fn new(slugger: impl Fn(&str) -> String + Send + Sync + 'static) -> Self {
        Self(Arc::new(slugger))
    }

    pub(crate) fn call(&self, name: &str) -> String {
        (self.0)(name)
    }
}

impl fmt::Debug for Slugger {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Slugger")
    }
}

/// The package's settings: `config/tags.php`.
///
/// ```ignore
/// Application::configure()
///     .with_config(|config, _| {
///         config.section_mut::<TagsConfig>().slugger = Some(Slugger::new(|name| name.to_lowercase()));
///     })
/// ```
#[derive(Debug, Clone, Section)]
pub struct TagsConfig {
    /// Makes a tag's slug from its name: `slugger`. `None` uses Laravel's `Str::slug`.
    pub slugger: Option<Slugger>,

    /// The table that links tags to models: `taggable.table_name`.
    #[section(default = "taggables".to_owned())]
    pub taggable_table_name: String,

    /// The name of the morph columns, `{name}_id` and `{name}_type`: `taggable.morph_name`.
    #[section(default = "taggable".to_owned())]
    pub taggable_morph_name: String,
}

/// The application's settings, or the defaults outside an application.
pub(crate) fn current() -> TagsConfig {
    if laravel::context::Context::current().is_none() {
        return TagsConfig::default();
    }

    laravel::config().get::<TagsConfig>().cloned().unwrap_or_default()
}
