//! `HasTags`: the PHP package's trait for taggable models.

use laravel::db::{self, Builder, Condition, Values, col};
use laravel::model::Model;

use crate::config;
use crate::tag::Tag;

/// A tag given by name, or a tag model: the strings and `Tag`s PHP's methods accept.
#[derive(Debug, Clone)]
pub enum TagValue {
    /// A tag's name or slug.
    Name(String),
    /// A tag.
    Tag(Box<Tag>),
}

impl From<&str> for TagValue {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

impl From<String> for TagValue {
    fn from(name: String) -> Self {
        Self::Name(name)
    }
}

impl From<&String> for TagValue {
    fn from(name: &String) -> Self {
        Self::Name(name.clone())
    }
}

impl From<Tag> for TagValue {
    fn from(tag: Tag) -> Self {
        Self::Tag(Box::new(tag))
    }
}

impl From<&Tag> for TagValue {
    fn from(tag: &Tag) -> Self {
        Self::Tag(Box::new(tag.clone()))
    }
}

/// Values that name tags: a name, a tag, or a list of either.
pub trait IntoTagValues {
    /// The tag values.
    fn into_tag_values(self) -> Vec<TagValue>;
}

impl IntoTagValues for &str {
    fn into_tag_values(self) -> Vec<TagValue> {
        vec![self.into()]
    }
}

impl IntoTagValues for String {
    fn into_tag_values(self) -> Vec<TagValue> {
        vec![self.into()]
    }
}

impl IntoTagValues for Tag {
    fn into_tag_values(self) -> Vec<TagValue> {
        vec![self.into()]
    }
}

impl IntoTagValues for &Tag {
    fn into_tag_values(self) -> Vec<TagValue> {
        vec![self.into()]
    }
}

impl<T: Into<TagValue>> IntoTagValues for Vec<T> {
    fn into_tag_values(self) -> Vec<TagValue> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<T: Into<TagValue>, const N: usize> IntoTagValues for [T; N] {
    fn into_tag_values(self) -> Vec<TagValue> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<T: Into<TagValue> + Clone> IntoTagValues for &[T] {
    fn into_tag_values(self) -> Vec<TagValue> {
        self.iter().cloned().map(Into::into).collect()
    }
}

/// A tag passed with a type it doesn't have: PHP's `InvalidArgumentException`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Type was set to {expected} but tag is of type {}", .actual.as_deref().unwrap_or(""))]
pub struct TagTypeMismatch {
    /// The type that was asked for.
    pub expected: String,
    /// The tag's type.
    pub actual: Option<String>,
}

fn names() -> (String, String, String) {
    let config = config::current();
    let morph = config.taggable_morph_name;
    (
        config.taggable_table_name,
        format!("{morph}_id"),
        format!("{morph}_type"),
    )
}

/// `convertToTags`: finds each name's tag of `tag_type`; a missing tag is `None`.
async fn convert_to_tags(values: Vec<TagValue>, tag_type: Option<&str>) -> laravel::Result<Vec<Option<Tag>>> {
    let mut tags = Vec::with_capacity(values.len());
    for value in values {
        tags.push(match value {
            TagValue::Tag(tag) => {
                let tag = *tag;
                if let Some(expected) = tag_type
                    && tag.tag_type.as_deref() != Some(expected)
                {
                    return Err(TagTypeMismatch {
                        expected: expected.to_owned(),
                        actual: tag.tag_type,
                    }
                    .into());
                }
                Some(tag)
            }
            TagValue::Name(name) => Tag::find_from_string(&name, tag_type, None).await?,
        });
    }
    Ok(tags)
}

/// `convertToTagsOfAnyType`: every tag of any type each name matches.
async fn convert_to_tags_of_any_type(values: Vec<TagValue>) -> laravel::Result<Vec<Tag>> {
    let mut tags = Vec::new();
    for value in values {
        match value {
            TagValue::Tag(tag) => tags.push(*tag),
            TagValue::Name(name) => tags.extend(Tag::find_from_string_of_any_type(&name, None).await?),
        }
    }
    Ok(tags)
}

/// A taggable model: the PHP package's `HasTags` trait. Implement it with an empty
/// `impl HasTags for Post {}`.
///
/// The links are stored in the `taggables` table with the model's morph name and key, so any
/// model can have tags. Remove a model's links when it's deleted by calling
/// [`detach_all_tags`](Self::detach_all_tags) from its `Hooks::deleting`, as PHP does on
/// `deleted`.
pub trait HasTags: Model {
    /// The links of this model: `taggable_type` and `taggable_id`.
    #[doc(hidden)]
    fn links(&self) -> Builder {
        let (table, id, morph_type) = names();
        db::table(table)
            .filter(col(&morph_type).eq(Self::META.morph))
            .filter(col(&id).eq(Self::META.key.get(self).clone()))
    }

    /// The model's tags, in order: `tags`.
    fn tags(&self) -> Builder<Tag> {
        Tag::ordered().filter(Tag::id.is_in(self.links().select([col("tag_id")])))
    }

    /// The model's tags of `tag_type`: `tagsWithType`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    fn tags_with_type(&self, tag_type: Option<&str>) -> impl Future<Output = laravel::Result<Vec<Tag>>> + Send {
        let query = self.tags();
        let tag_type = tag_type.map(str::to_owned);
        async move {
            Ok(query
                .get()
                .await?
                .into_iter()
                .filter(|tag| tag.tag_type == tag_type)
                .collect())
        }
    }

    /// Attaches tags, creating missing ones of `tag_type`: `attachTags`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn attach_tags(
        &self,
        tags: impl IntoTagValues + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<&Self>> + Send {
        async move {
            let tags = Tag::find_or_create(tags, tag_type, None).await?;
            let ids: Vec<i64> = tags.iter().map(|tag| tag.id).collect();
            self.attach_ids(&ids).await?;
            Ok(self)
        }
    }

    /// Attaches one tag: `attachTag`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn attach_tag(
        &self,
        tag: impl Into<TagValue> + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<&Self>> + Send {
        self.attach_tags(vec![tag.into()], tag_type)
    }

    /// Detaches tags of `tag_type`: `detachTags`. Names without a tag are ignored.
    ///
    /// # Errors
    ///
    /// Fails with [`TagTypeMismatch`] when a passed tag has another type, and when a query fails.
    fn detach_tags(
        &self,
        tags: impl IntoTagValues + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<&Self>> + Send {
        let values = tags.into_tag_values();
        let tag_type = tag_type.map(str::to_owned);
        async move {
            let tags = convert_to_tags(values, tag_type.as_deref()).await?;
            let ids: Vec<i64> = tags.into_iter().flatten().map(|tag| tag.id).collect();
            self.detach_ids(&ids).await?;
            Ok(self)
        }
    }

    /// Detaches one tag: `detachTag`.
    ///
    /// # Errors
    ///
    /// As [`detach_tags`](Self::detach_tags).
    fn detach_tag(
        &self,
        tag: impl Into<TagValue> + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<&Self>> + Send {
        self.detach_tags(vec![tag.into()], tag_type)
    }

    /// Detaches every tag, as PHP does when the model is deleted.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    fn detach_all_tags(&self) -> impl Future<Output = laravel::Result<u64>> + Send {
        let links = self.links();
        async move { links.delete().await }
    }

    /// Makes `tags` the model's only tags, creating missing untyped ones: `syncTags`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn sync_tags(&self, tags: impl IntoTagValues + Send) -> impl Future<Output = laravel::Result<&Self>> + Send {
        async move {
            let tags = Tag::find_or_create(tags, None, None).await?;
            let ids: Vec<i64> = tags.iter().map(|tag| tag.id).collect();
            let current: Vec<i64> = self.links().pluck("tag_id").await?;
            let detach: Vec<i64> = current.iter().copied().filter(|id| !ids.contains(id)).collect();
            self.detach_ids(&detach).await?;
            self.attach_ids(&ids).await?;
            Ok(self)
        }
    }

    /// Makes `tags` the model's only tags of `tag_type`, keeping tags of other types:
    /// `syncTagsWithType`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn sync_tags_with_type(
        &self,
        tags: impl IntoTagValues + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<&Self>> + Send {
        async move {
            let tags = Tag::find_or_create(tags, tag_type, None).await?;
            let ids: Vec<i64> = tags.iter().map(|tag| tag.id).collect();
            self.sync_tag_ids(&ids, tag_type, true).await?;
            Ok(self)
        }
    }

    /// Syncs the tags of `tag_type` to `ids`: `syncTagIds`. Without `detaching`, it only attaches.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn sync_tag_ids(
        &self,
        ids: &[i64],
        tag_type: Option<&str>,
        detaching: bool,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        let ids = ids.to_vec();
        let of_type = Tag::query().filter(Tag::type_is(tag_type)).select_column(Tag::id);
        let current = self.links().filter(col("tag_id").is_in(of_type)).pluck::<i64>("tag_id");
        async move {
            let current = current.await?;
            if detaching {
                let detach: Vec<i64> = current.iter().copied().filter(|id| !ids.contains(id)).collect();
                self.detach_ids(&detach).await?;
            }
            let mut attach: Vec<i64> = ids.iter().copied().filter(|id| !current.contains(id)).collect();
            attach.dedup();
            self.attach_ids(&attach).await
        }
    }

    /// Whether the model has a tag named `tag` (in the current locale), of `tag_type` when given:
    /// `hasTag` with a name.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    fn has_tag(&self, tag: &str, tag_type: Option<&str>) -> impl Future<Output = laravel::Result<bool>> + Send {
        let query = self.tags();
        let tag = tag.to_owned();
        let tag_type = tag_type.map(str::to_owned);
        async move {
            Ok(query.get().await?.iter().any(|model_tag| {
                tag_type
                    .as_ref()
                    .is_none_or(|tag_type| model_tag.tag_type.as_ref() == Some(tag_type))
                    && model_tag.name_translated().as_deref() == Some(tag.as_str())
            }))
        }
    }

    /// Whether the model has the tag with key `id`: `hasTag` with an id.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    fn has_tag_id(&self, id: i64, tag_type: Option<&str>) -> impl Future<Output = laravel::Result<bool>> + Send {
        let query = self.tags();
        let tag_type = tag_type.map(str::to_owned);
        async move {
            Ok(query.get().await?.iter().any(|model_tag| {
                tag_type
                    .as_ref()
                    .is_none_or(|tag_type| model_tag.tag_type.as_ref() == Some(tag_type))
                    && model_tag.id == id
            }))
        }
    }

    /// Links tag `ids` that aren't linked yet: `syncWithoutDetaching`.
    #[doc(hidden)]
    fn attach_ids(&self, ids: &[i64]) -> impl Future<Output = laravel::Result<()>> + Send {
        let current = self.links().pluck::<i64>("tag_id");
        let ids = ids.to_vec();
        let key = Self::META.key.get(self).clone();
        async move {
            let current = current.await?;
            let (table, id, morph_type) = names();
            let mut rows = Vec::new();
            for tag_id in ids {
                if current.contains(&tag_id) || rows.iter().any(|(existing, _)| *existing == tag_id) {
                    continue;
                }
                rows.push((tag_id, ()));
            }
            if rows.is_empty() {
                return Ok(());
            }
            let rows: Vec<Values> = rows
                .into_iter()
                .map(|(tag_id, ())| {
                    Values::new()
                        .set("tag_id", tag_id)
                        .set(&id, key.clone())
                        .set(&morph_type, Self::META.morph)
                })
                .collect();
            db::table(table).insert(rows).await?;
            Ok(())
        }
    }

    /// Unlinks tag `ids`: `detach`.
    #[doc(hidden)]
    fn detach_ids(&self, ids: &[i64]) -> impl Future<Output = laravel::Result<()>> + Send {
        let delete = (!ids.is_empty()).then(|| self.links().filter(col("tag_id").is_in(ids.to_vec())));
        async move {
            if let Some(delete) = delete {
                delete.delete().await?;
            }
            Ok(())
        }
    }
}

/// The models linked to the tag ids of `tags`.
fn tagged<M: Model>(tags: Builder) -> Builder {
    let (table, id, morph_type) = names();
    db::table(table)
        .filter(col(&morph_type).eq(M::META.morph))
        .filter(col("tag_id").is_in(tags))
        .select([col(id)])
}

fn tag_ids(ids: Vec<i64>) -> Builder {
    Tag::query().filter(Tag::id.is_in(ids)).select_column(Tag::id)
}

fn has_tag_condition<M: Model>(id: Option<i64>) -> Condition {
    M::META.key.is_in(tagged::<M>(tag_ids(vec![id.unwrap_or(0)])))
}

/// The query scopes of `HasTags`. They look the tags up first, as PHP does, so they are async
/// and return the filtered query:
///
/// ```ignore
/// let posts = Post::with_any_tags(Post::query(), ["news", "rust"], None).await?.get().await?;
/// ```
pub trait HasTagsScopes: HasTags {
    /// Models with every one of `tags` of `tag_type`: `scopeWithAllTags`.
    ///
    /// # Errors
    ///
    /// Fails with [`TagTypeMismatch`] when a passed tag has another type, and when a query fails.
    fn with_all_tags(
        query: Builder<Self>,
        tags: impl IntoTagValues + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<Builder<Self>>> + Send {
        let values = tags.into_tag_values();
        let tag_type = tag_type.map(str::to_owned);
        async move {
            let tags = convert_to_tags(values, tag_type.as_deref()).await?;
            Ok(tags.into_iter().fold(query, |query, tag| {
                query.filter(has_tag_condition::<Self>(tag.map(|tag| tag.id)))
            }))
        }
    }

    /// Models with any of `tags` of `tag_type`: `scopeWithAnyTags`.
    ///
    /// # Errors
    ///
    /// As [`with_all_tags`](Self::with_all_tags).
    fn with_any_tags(
        query: Builder<Self>,
        tags: impl IntoTagValues + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<Builder<Self>>> + Send {
        let values = tags.into_tag_values();
        let tag_type = tag_type.map(str::to_owned);
        async move {
            let ids = convert_to_tags(values, tag_type.as_deref())
                .await?
                .into_iter()
                .flatten()
                .map(|tag| tag.id)
                .collect();
            Ok(query.filter(Self::META.key.is_in(tagged::<Self>(tag_ids(ids)))))
        }
    }

    /// Models with none of `tags` of `tag_type`: `scopeWithoutTags`.
    ///
    /// # Errors
    ///
    /// As [`with_all_tags`](Self::with_all_tags).
    fn without_tags(
        query: Builder<Self>,
        tags: impl IntoTagValues + Send,
        tag_type: Option<&str>,
    ) -> impl Future<Output = laravel::Result<Builder<Self>>> + Send {
        let values = tags.into_tag_values();
        let tag_type = tag_type.map(str::to_owned);
        async move {
            let ids = convert_to_tags(values, tag_type.as_deref())
                .await?
                .into_iter()
                .flatten()
                .map(|tag| tag.id)
                .collect();
            Ok(query.filter(Self::META.key.is_not_in(tagged::<Self>(tag_ids(ids)))))
        }
    }

    /// Models with every tag of any type that `tags` match: `scopeWithAllTagsOfAnyType`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn with_all_tags_of_any_type(
        query: Builder<Self>,
        tags: impl IntoTagValues + Send,
    ) -> impl Future<Output = laravel::Result<Builder<Self>>> + Send {
        let values = tags.into_tag_values();
        async move {
            let tags = convert_to_tags_of_any_type(values).await?;
            Ok(tags.into_iter().fold(query, |query, tag| {
                query.filter(has_tag_condition::<Self>(Some(tag.id)))
            }))
        }
    }

    /// Models with any tag of any type that `tags` match: `scopeWithAnyTagsOfAnyType`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    fn with_any_tags_of_any_type(
        query: Builder<Self>,
        tags: impl IntoTagValues + Send,
    ) -> impl Future<Output = laravel::Result<Builder<Self>>> + Send {
        let values = tags.into_tag_values();
        async move {
            let ids = convert_to_tags_of_any_type(values)
                .await?
                .into_iter()
                .map(|tag| tag.id)
                .collect();
            Ok(query.filter(Self::META.key.is_in(tagged::<Self>(tag_ids(ids)))))
        }
    }

    /// Models with any tag of one of `types`: `scopeWithAnyTagsOfType`.
    fn with_any_tags_of_type(query: Builder<Self>, types: &[&str]) -> Builder<Self> {
        let types: Vec<Option<String>> = types.iter().map(|tag_type| Some((*tag_type).to_owned())).collect();
        let of_type = Tag::query().filter(Tag::tag_type.is_in(types)).select_column(Tag::id);
        query.filter(Self::META.key.is_in(tagged::<Self>(of_type)))
    }
}

impl<M: HasTags> HasTagsScopes for M {}
