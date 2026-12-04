# Tags for Laravel Rust

`laravel-tags` is a port of [spatie/laravel-tags](https://github.com/spatie/laravel-tags) to [Laravel Rust](https://crates.io/crates/laravel-rust). It adds tags to any model: translatable tag names, automatic slugs, tag types, ordering, and scopes to find models by their tags.

> [!NOTE]
> This is a community port maintained by [Rivervo](https://github.com/rivervo). It is not an official Spatie package. It follows spatie/laravel-tags **4.12.0**: the same `tags` and `taggables` tables, the same JSON name and slug format, types, ordering and scopes, with Rust naming. It uses [laravel-translatable](https://crates.io/crates/laravel-translatable) for the translatable names, as the PHP package uses spatie/laravel-translatable. All credit for the design goes to [Spatie](https://spatie.be) and the package's contributors.

- [Installation](#installation)
- [Making a model taggable](#making-a-model-taggable)
- [Attaching and detaching tags](#attaching-and-detaching-tags)
- [Finding models by tags](#finding-models-by-tags)
- [Working with tags](#working-with-tags)
- [Tag types](#tag-types)
- [Translations](#translations)
- [Settings](#settings)
- [Testing](#testing)
- [Differences from PHP](#differences-from-php)
- [Not yet ported (planned for a later release)](#not-yet-ported-planned-for-a-later-release)
- [License](#license)

## Installation

```shell
cargo add laravel-tags
```

Register the service provider in `src/app.rs`. It adds the migration of the `tags` and `taggables` tables:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_tags::TagsServiceProvider);
    })
```

Then run your migrations.

## Making a model taggable

```rust
use laravel_tags::HasTags;

impl HasTags for NewsItem {}
```

Any model can have tags: the links are stored with the model's morph name and key. PHP removes a model's links when it's deleted; do the same from the model's hooks:

```rust
impl Hooks for NewsItem {
    async fn deleting(&self) -> laravel::Result<()> {
        self.detach_all_tags().await?;
        Ok(())
    }
}
```

## Attaching and detaching tags

Tags are given by name or as `Tag` models, alone or in a list. Missing tags are created.

```rust
news_item.attach_tag("first tag", None).await?;
news_item.attach_tags(["first tag", "second tag"], None).await?;

news_item.detach_tag("first tag", None).await?;
news_item.detach_tags(["first tag", "second tag"], None).await?;

// Only these tags remain
news_item.sync_tags(["first tag", "second tag"]).await?;

// Only these tags of a type remain; other types are kept
news_item.sync_tags_with_type(["category 1"], Some("categories")).await?;

let tags = news_item.tags().get().await?;           // in order
let categories = news_item.tags_with_type(Some("categories")).await?;
news_item.has_tag("first tag", None).await?;
```

## Finding models by tags

The scopes look the tags up first, as PHP does, so they are async and return the query:

```rust
use laravel_tags::HasTagsScopes;

let any = NewsItem::with_any_tags(NewsItem::query(), ["first tag", "second tag"], None).await?.get().await?;
let all = NewsItem::with_all_tags(NewsItem::query(), ["first tag", "second tag"], None).await?.get().await?;
let without = NewsItem::without_tags(NewsItem::query(), ["first tag"], None).await?.get().await?;

let of_any_type = NewsItem::with_all_tags_of_any_type(NewsItem::query(), ["first tag"]).await?.get().await?;
let any_of_any_type = NewsItem::with_any_tags_of_any_type(NewsItem::query(), ["first tag"]).await?.get().await?;
let of_type = NewsItem::with_any_tags_of_type(NewsItem::query(), &["categories"]).get().await?;
```

## Working with tags

```rust
use laravel_tags::Tag;

let tag = Tag::find_or_create_one("yet another tag", None, None).await?;
let tags = Tag::find_or_create(["tag a", "tag b"], None, None).await?;
let tag = Tag::find_from_string("tag a", None, None).await?;
let tags = Tag::find_from_string_of_any_type("tag a", None).await?;
let tags = Tag::containing("tag", None).get().await?;   // name contains, ignoring case
let types = Tag::get_types().await?;
```

New tags get the next `order_column`, as PHP's sortable tags, and `Tag::ordered()` lists them in order.

## Tag types

```rust
let tag = Tag::find_or_create_one("tag 1", Some("my type"), None).await?;
let tags = Tag::with_type(Some("my type")).get().await?;
let tags = Tag::get_with_type("my type").await?;
```

## Translations

A tag's `name` and `slug` are `Translations`, stored as JSON by locale. Tags are created in the current locale (`laravel_translatable::locale()`); pass a locale to create or find them in another one. `name_translated()` and `slug_translated()` read them in the current locale, and the `HasTranslations` methods of laravel-translatable work on tags:

```rust
update!(tag { name: Translations::from([("en", "my tag"), ("fr", "mon tag")]) }).await?;
tag.get_translation("slug", "fr", false)?; // "mon-tag"
```

The slug of every locale is made from the name when the tag is saved.

## Settings

The `TagsConfig` section is PHP's `config/tags.php`:

| Field | PHP setting | Default |
| --- | --- | --- |
| `slugger` | `slugger` | `None` (Laravel's `Str::slug`) |
| `taggable_table_name` | `taggable.table_name` | `taggables` |
| `taggable_morph_name` | `taggable.morph_name` | `taggable` |

```rust
config.section_mut::<TagsConfig>().slugger = Some(Slugger::new(|name| name.to_uppercase()));
```

## Testing

```shell
cargo test --all-features
```

The tests port the PHP package's `TagTest`, `HasTagsTest` and `HasTagsScopesTest` where they map.

## Differences from PHP

- The tag's `type` column is the `tag_type` field (`type` is a Rust keyword).
- `taggable_type` stores the model's morph name (snake case struct name by default, or `#[model(morph = "..")]`). PHP stores the class name unless a morph map is set, so set the morph names to the PHP class names when sharing a database.
- The scopes are async functions taking and returning the query.
- `find_or_create` with one string is `find_or_create_one`; `has_tag` with an id is `has_tag_id`.
- Changing a tag's name: set the whole `Translations` with `update!`. PHP also lets you assign a string to `$tag->name`.

## Not yet ported (planned for a later release)

- Assigning tags while creating a model (`'tags' => [...]` in `create`, the `tags` mutator): attach them after `create!`.
- `tagsTranslated()` (`name_translated` / `slug_translated` columns in the query): use `name_translated()` on each tag.
- A custom tag model (`tag_model`) and pivot class (`taggable.class_name`).
- Touching the parent model after syncing (`touchIfTouching`).

## License

MIT. See [LICENSE.md](LICENSE.md).
