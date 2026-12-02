//! Add tags and taggable behaviour to your Laravel Rust models: a port of
//! [spatie/laravel-tags](https://github.com/spatie/laravel-tags). See the
//! [README](https://github.com/rivervo/laravel-tags) for the guide.

mod config;
mod has_tags;
mod provider;
mod tag;

pub use crate::config::{Slugger, TagsConfig};
pub use crate::has_tags::{HasTags, HasTagsScopes, IntoTagValues, TagTypeMismatch, TagValue};
pub use crate::provider::TagsServiceProvider;
pub use crate::tag::{Tag, locale};
