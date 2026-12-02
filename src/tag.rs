//! `Tag`: the PHP package's model.

use laravel::db::{self, Builder, Condition, col};
use laravel::model::{__query, Changes, Draft, Hooks, create, model};
use laravel::str::Str;
use laravel::time::Timestamp;
use laravel_translatable::{HasTranslations, Translations, translatable};
use serde_json::Value;

use crate::config;

/// A tag: the PHP package's `Tag` model. Its `name` and `slug` are translatable, stored as JSON
/// by locale, and tags are kept in `order_column` order.
#[model(table = "tags", hooks)]
pub struct Tag {
    /// The key.
    pub id: i64,
    /// The name, by locale.
    pub name: Translations,
    /// The slug, by locale, made from the name when the tag is saved.
    pub slug: Translations,
    /// The tag's type, the `type` column.
    #[column("type")]
    pub tag_type: Option<String>,
    /// The tag's position: `order_column`, set when the tag is created.
    pub order_column: Option<i32>,
    /// `created_at`.
    pub created_at: Option<Timestamp>,
    /// `updated_at`.
    pub updated_at: Option<Timestamp>,
}

translatable!(Tag { name, slug });

impl Hooks for Tag {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        // `HasSlug`: a slug for each locale of the name.
        let name = draft.get(Tag::name).cloned().unwrap_or_default();
        let slug = draft.get(Tag::slug).cloned().unwrap_or_default();
        draft.set(Tag::slug, slugs(&name, &slug));

        // `SortableTrait`: the highest order number plus one.
        let highest: Option<i32> = Tag::query().max(Tag::order_column).await?.flatten();
        draft.set(Tag::order_column, Some(highest.unwrap_or(0) + 1));
        Ok(())
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        self.slug = slugs(&self.name, &self.slug);
        Ok(())
    }
}

/// `HasSlug`: sets the slug of every locale the name has, keeping the slug's other locales.
fn slugs(name: &Translations, slug: &Translations) -> Translations {
    let slugger = config::current().slugger;
    let mut slugs = slug.as_map().clone();
    for (locale, value) in name.as_map() {
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let generated = slugger
            .as_ref()
            .map_or_else(|| text.slug(), |slugger| slugger.call(&text));
        slugs.insert(locale.clone(), Value::String(generated));
    }
    slugs.into_iter().collect()
}

/// The current locale: PHP's `Tag::getLocale()`, the application locale.
#[must_use]
pub fn locale() -> String {
    laravel_translatable::locale()
}

fn type_is(tag_type: Option<&str>) -> Condition {
    match tag_type {
        Some(tag_type) => Tag::tag_type.eq(Some(tag_type.to_owned())),
        None => Tag::tag_type.is_null(),
    }
}

impl Tag {
    /// Tags of `tag_type`, in order, or every tag for `None`: `scopeWithType`.
    pub fn with_type(tag_type: Option<&str>) -> Builder<Self> {
        let query = __query::<Self>();
        match tag_type {
            None => query,
            Some(tag_type) => query
                .filter(Tag::tag_type.eq(Some(tag_type.to_owned())))
                .order_by(Tag::order_column.asc()),
        }
    }

    /// Tags whose name in `locale` (the current locale by default) contains `name`, ignoring case:
    /// `scopeContaining`.
    pub fn containing(name: &str, locale: Option<&str>) -> Builder<Self> {
        let locale = locale.map_or_else(self::locale, str::to_owned);
        __query::<Self>().filter(col(format!("name->{locale}")).like(format!("%{}%", name.to_lowercase())))
    }

    /// Tags in order: the `ordered()` scope of `SortableTrait`.
    pub fn ordered() -> Builder<Self> {
        __query::<Self>().order_by(Tag::order_column.asc())
    }

    /// Finds each name's tag of `tag_type`, creating the missing ones with the name in `locale`:
    /// `findOrCreate` with an array. Tags you pass are kept as they are.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn find_or_create(
        values: impl crate::IntoTagValues,
        tag_type: Option<&str>,
        locale: Option<&str>,
    ) -> laravel::Result<Vec<Self>> {
        let locale = locale.map_or_else(self::locale, str::to_owned);
        let values = values.into_tag_values();
        let names: Vec<String> = values
            .iter()
            .filter_map(|value| match value {
                crate::TagValue::Name(name) => Some(name.clone()),
                crate::TagValue::Tag(_) => None,
            })
            .collect();
        let mut existing = Self::find_many_from_string(&names, tag_type, Some(&locale)).await?;

        let mut tags = Vec::with_capacity(values.len());
        for value in values {
            let tag = match value {
                crate::TagValue::Tag(tag) => *tag,
                crate::TagValue::Name(name) => {
                    if let Some(tag) = existing.iter().find(|tag| tag.matches_string(&name, Some(&locale))) {
                        tag.clone()
                    } else {
                        let tag = create!(Tag {
                            name: Translations::from([(locale.clone(), name)]),
                            slug: Translations::new(),
                            tag_type: tag_type.map(str::to_owned),
                        })
                        .await?;
                        existing.push(tag.clone());
                        tag
                    }
                }
            };
            tags.push(tag);
        }
        Ok(tags)
    }

    /// Finds or creates one tag: `findOrCreate` with a string.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn find_or_create_one(name: &str, tag_type: Option<&str>, locale: Option<&str>) -> laravel::Result<Self> {
        let mut tags = Self::find_or_create(name, tag_type, locale).await?;
        Ok(tags.remove(0))
    }

    /// The tags of `tag_type`, in order: `getWithType`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn get_with_type(tag_type: &str) -> laravel::Result<Vec<Self>> {
        Self::with_type(Some(tag_type)).get().await
    }

    /// The tag of `tag_type` whose name or slug in `locale` is `name`: `findFromString`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn find_from_string(
        name: &str,
        tag_type: Option<&str>,
        locale: Option<&str>,
    ) -> laravel::Result<Option<Self>> {
        Ok(Self::find_many_from_string(&[name.to_owned()], tag_type, locale)
            .await?
            .into_iter()
            .next())
    }

    /// The tags of `tag_type` whose name or slug in `locale` is one of `names`:
    /// `findManyFromString`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn find_many_from_string(
        names: &[String],
        tag_type: Option<&str>,
        locale: Option<&str>,
    ) -> laravel::Result<Vec<Self>> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let locale = locale.map_or_else(self::locale, str::to_owned);
        __query::<Self>()
            .filter(type_is(tag_type))
            .filter(Self::name_or_slug_in(names, &locale))
            .get()
            .await
    }

    pub(crate) fn name_or_slug_in(names: &[String], locale: &str) -> Condition {
        db::any([
            col(format!("name->{locale}")).is_in(names.to_vec()),
            col(format!("slug->{locale}")).is_in(names.to_vec()),
        ])
    }

    pub(crate) fn type_is(tag_type: Option<&str>) -> Condition {
        type_is(tag_type)
    }

    /// Whether the tag's name or slug in `locale` is `name`: `matchesString`.
    #[must_use]
    pub fn matches_string(&self, name: &str, locale: Option<&str>) -> bool {
        let locale = locale.map_or_else(self::locale, str::to_owned);
        let matches = |key: &str| {
            self.get_translation(key, &locale, false)
                .ok()
                .is_some_and(|value| value.as_str() == Some(name))
        };
        matches("name") || matches("slug")
    }

    /// The tags of any type whose name or slug in `locale` is `name`: `findFromStringOfAnyType`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn find_from_string_of_any_type(name: &str, locale: Option<&str>) -> laravel::Result<Vec<Self>> {
        let locale = locale.map_or_else(self::locale, str::to_owned);
        __query::<Self>()
            .filter(Self::name_or_slug_in(&[name.to_owned()], &locale))
            .get()
            .await
    }

    /// The tag of `tag_type` named `name` in `locale`, created when missing:
    /// `findOrCreateFromString`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn find_or_create_from_string(
        name: &str,
        tag_type: Option<&str>,
        locale: Option<&str>,
    ) -> laravel::Result<Self> {
        let locale = locale.map_or_else(self::locale, str::to_owned);
        if let Some(tag) = Self::find_from_string(name, tag_type, Some(&locale)).await? {
            return Ok(tag);
        }
        create!(Tag {
            name: Translations::from([(locale, name.to_owned())]),
            slug: Translations::new(),
            tag_type: tag_type.map(str::to_owned),
        })
        .await
    }

    /// Every tag type in use, sorted, with `None` for untyped tags: `getTypes`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn get_types() -> laravel::Result<Vec<Option<String>>> {
        __query::<Self>()
            .group_by([Tag::tag_type])
            .order_by(Tag::tag_type.asc())
            .pluck(Tag::tag_type)
            .await
    }

    /// The name in the current locale, as reading `$tag->name` in PHP.
    #[must_use]
    pub fn name_translated(&self) -> Option<String> {
        self.translated("name")
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
    }

    /// The slug in the current locale, as reading `$tag->slug` in PHP.
    #[must_use]
    pub fn slug_translated(&self) -> Option<String> {
        self.translated("slug")
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
    }
}
