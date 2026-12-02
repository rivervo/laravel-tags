//! A port of the PHP package's `TagTest`, `HasTagsTest` and `HasTagsScopesTest`, where they map.

mod common;

use common::{TestModel, configure, create};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel_tags::{HasTags, HasTagsScopes, Slugger, Tag};
use laravel_translatable::{HasTranslations, Translations};

fn names(tags: &[Tag]) -> Vec<String> {
    tags.iter().filter_map(Tag::name_translated).collect()
}

async fn model(name: &str) -> TestModel {
    create!(TestModel { name: name.to_owned() })
        .await
        .expect("a test model")
}

async fn all_tags() -> Vec<Tag> {
    Tag::query().get().await.expect("the tags")
}

// TagTest

#[laravel::test(app = create)]
async fn it_can_create_a_tag(_app: Application) -> laravel::Result<()> {
    let tag = Tag::find_or_create_from_string("string", None, None).await?;
    assert_eq!(all_tags().await.len(), 1);
    assert_eq!(tag.get_translation("name", "en", true)?, "string");
    assert_eq!(tag.tag_type, None);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_creates_sortable_tags(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        Tag::find_or_create_from_string("string", None, None)
            .await?
            .order_column,
        Some(1)
    );
    assert_eq!(
        Tag::find_or_create_from_string("string2", None, None)
            .await?
            .order_column,
        Some(2)
    );
    let mut tag = Tag::find_or_create_from_string("string3", None, None).await?;
    update!(tag { order_column: Some(10) }).await?;
    assert_eq!(tag.order_column, Some(10));
    Ok(())
}

#[laravel::test(app = create)]
async fn it_automatically_generates_a_slug(_app: Application) -> laravel::Result<()> {
    let tag = Tag::find_or_create_from_string("this is a tag", None, None).await?;
    assert_eq!(tag.slug_translated().as_deref(), Some("this-is-a-tag"));
    Ok(())
}

fn with_custom_slugger() -> Application {
    configure(|config| config.slugger = Some(Slugger::new(str::to_uppercase))).create()
}

#[laravel::test(app = with_custom_slugger)]
async fn it_can_use_a_custom_slugger(_app: Application) -> laravel::Result<()> {
    let tag = Tag::find_or_create_from_string("this is a tag", None, None).await?;
    assert_eq!(tag.slug_translated().as_deref(), Some("THIS IS A TAG"));
    Ok(())
}

#[laravel::test(app = create)]
async fn it_provides_scopes_for_types_and_containing(_app: Application) -> laravel::Result<()> {
    Tag::find_or_create_one("tagA", Some("firstType"), None).await?;
    Tag::find_or_create_one("tagB", Some("firstType"), None).await?;
    Tag::find_or_create_one("tagC", Some("secondType"), None).await?;
    assert_eq!(names(&Tag::with_type(Some("firstType")).get().await?), ["tagA", "tagB"]);
    assert_eq!(names(&Tag::get_with_type("secondType").await?), ["tagC"]);
    assert_eq!(
        Tag::find_or_create_one("string", Some("myType"), None)
            .await?
            .tag_type
            .as_deref(),
        Some("myType")
    );

    Tag::find_or_create(
        ["one", "another-one", "another-ONE-with-different-casing", "two"],
        None,
        None,
    )
    .await?;
    assert_eq!(
        names(&Tag::containing("on", None).get().await?),
        ["one", "another-one", "another-ONE-with-different-casing"]
    );
    assert_eq!(names(&Tag::containing("tw", None).get().await?), ["two"]);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_finds_or_creates_without_duplicates(_app: Application) -> laravel::Result<()> {
    Tag::find_or_create_one("string", None, None).await?;
    Tag::find_or_create_one("string", None, None).await?;
    assert_eq!(all_tags().await.len(), 1);
    Tag::find_or_create_one("string", Some("myType"), None).await?;
    assert_eq!(all_tags().await.len(), 2);

    let existing = Tag::find_or_create(["tag1", "tag2"], None, None).await?;
    let tags = Tag::find_or_create(["tag1", "tag2", "tag3"], None, None).await?;
    assert_eq!(all_tags().await.len(), 5);
    assert_eq!(tags[0].id, existing[0].id);
    assert_eq!(tags[1].id, existing[1].id);

    let repeated = Tag::find_or_create(["tag4", "tag4"], None, None).await?;
    assert_eq!(repeated[0].id, repeated[1].id);
    assert_eq!(all_tags().await.len(), 6);

    let mixed = Tag::find_or_create(
        vec![laravel_tags::TagValue::from(&existing[0]), "tag5".into()],
        None,
        None,
    )
    .await?;
    assert_eq!(mixed[0].id, existing[0].id);
    assert_eq!(mixed[1].name_translated().as_deref(), Some("tag5"));
    Ok(())
}

#[laravel::test(app = create)]
async fn it_matches_an_existing_tag_by_its_slug(_app: Application) -> laravel::Result<()> {
    let tag = Tag::find_or_create_one("Some Tag", None, None).await?;
    assert_eq!(tag.slug_translated().as_deref(), Some("some-tag"));
    let tags = Tag::find_or_create(["some-tag"], None, None).await?;
    assert_eq!(all_tags().await.len(), 1);
    assert_eq!(tags[0].id, tag.id);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_store_translations_and_rename(_app: Application) -> laravel::Result<()> {
    let mut tag = Tag::find_or_create_one("my tag", None, None).await?;
    let name = Translations::from([("en", "my tag"), ("fr", "mon tag"), ("nl", "mijn tag")]);
    update!(tag { name }).await?;
    assert_eq!(tag.get_translation("name", "fr", false)?, "mon tag");
    assert_eq!(tag.get_translation("slug", "nl", false)?, "mijn-tag");

    update!(tag {
        name: Translations::from([("en", "new name")])
    })
    .await?;
    assert_eq!(tag.name_translated().as_deref(), Some("new name"));
    assert_eq!(tag.slug_translated().as_deref(), Some("new-name"));
    Ok(())
}

#[laravel::test(app = create)]
async fn it_finds_tags_of_any_type_and_gets_types(_app: Application) -> laravel::Result<()> {
    Tag::find_or_create_one("tag1", None, None).await?;
    Tag::find_or_create_one("tag1", Some("type1"), None).await?;
    Tag::find_or_create_one("tag1", Some("type2"), None).await?;
    Tag::find_or_create_one("bar", Some("type2"), None).await?;
    assert_eq!(Tag::find_from_string_of_any_type("tag1", None).await?.len(), 3);
    assert_eq!(
        Tag::get_types().await?,
        [None, Some("type1".to_owned()), Some("type2".to_owned())]
    );
    Ok(())
}

// HasTagsTest

#[laravel::test(app = create)]
async fn it_can_attach_tags(_app: Application) -> laravel::Result<()> {
    let model = model("default").await;
    model.attach_tag("tagName", None).await?;
    model.attach_tag("tagName", None).await?;
    assert_eq!(names(&model.tags().get().await?), ["tagName"]);

    model.attach_tag("typed", Some("testType")).await?;
    let typed = model.tags_with_type(Some("testType")).await?;
    assert_eq!(names(&typed), ["typed"]);

    let tag = Tag::find_or_create_one("existing", None, None).await?;
    model.attach_tag(&tag, None).await?;
    model.attach_tags(["test1", "test2"], None).await?;
    assert_eq!(model.tags().get().await?.len(), 5);
    assert!(model.has_tag("test1", None).await?);
    assert!(model.has_tag_id(tag.id, None).await?);
    assert!(!model.has_tag("missing", None).await?);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_detach_tags(_app: Application) -> laravel::Result<()> {
    let model = model("default").await;
    model.attach_tags(["test1", "test2", "test3"], None).await?;
    model.detach_tag("test2", None).await?;
    assert_eq!(names(&model.tags().get().await?), ["test1", "test3"]);
    model.detach_tags(["test1", "test3"], None).await?;
    assert!(model.tags().get().await?.is_empty());

    model.attach_tag("test1", Some("testType")).await?;
    model.attach_tag("test1", None).await?;
    model.attach_tag("test1", Some("otherType")).await?;
    model.detach_tag("test1", Some("testType")).await?;
    let tags = model.tags().get().await?;
    assert_eq!(tags.len(), 2);
    assert!(tags.iter().all(|tag| tag.tag_type.as_deref() != Some("testType")));

    let wrong = Tag::find_or_create_one("x", Some("a"), None).await?;
    assert!(model.detach_tag(&wrong, Some("b")).await.is_err());
    Ok(())
}

#[laravel::test(app = create)]
async fn it_can_sync_tags(_app: Application) -> laravel::Result<()> {
    let model = model("default").await;
    model.sync_tags(["tag1", "tag2"]).await?;
    model.sync_tags(["tag2", "tag3", "tag4"]).await?;
    assert_eq!(names(&model.tags().get().await?), ["tag2", "tag3", "tag4"]);

    model.attach_tag("typed1", Some("type1")).await?;
    model.sync_tags_with_type(["typed2", "typed3"], Some("type1")).await?;
    assert_eq!(names(&model.tags_with_type(Some("type1")).await?), ["typed2", "typed3"]);
    assert_eq!(model.tags_with_type(None).await?.len(), 3);
    Ok(())
}

#[laravel::test(app = create)]
async fn deleting_a_model_detaches_its_tags(_app: Application) -> laravel::Result<()> {
    let model = model("default").await;
    model.attach_tags(["tag1", "tag2"], None).await?;
    model.delete().await?;
    let links: Vec<i64> = laravel::db::table("taggables").pluck("tag_id").await?;
    assert!(links.is_empty());
    Ok(())
}

// HasTagsScopesTest

async fn seed_scopes() -> laravel::Result<()> {
    model("model1").await.attach_tags(["tagA"], None).await?;
    model("model2").await.attach_tags(["tagA", "tagB"], None).await?;
    model("model3")
        .await
        .attach_tags(["tagA", "tagB", "tagC"], None)
        .await?;
    model("model4").await.attach_tags(["tagD"], None).await?;
    let typed = Tag::find_or_create_one("tagE", Some("typedTag"), None).await?;
    let another = Tag::find_or_create_one("tagF", Some("typedTag"), None).await?;
    let second = Tag::find_or_create_one("tagG", Some("secondType"), None).await?;
    model("model5").await.attach_tags(vec![&typed, &another], None).await?;
    model("model6").await.attach_tags(vec![&typed], None).await?;
    model("model7").await.attach_tags(vec![&typed, &second], None).await?;
    Ok(())
}

async fn model_names(query: laravel::db::Builder<TestModel>) -> Vec<String> {
    query
        .get()
        .await
        .expect("models")
        .into_iter()
        .filter_map(|model| model.name)
        .collect()
}

#[laravel::test(app = create)]
async fn scopes_find_models_by_tags(_app: Application) -> laravel::Result<()> {
    seed_scopes().await?;

    let query = TestModel::with_any_tags_of_type(TestModel::query(), &["typedTag"]);
    assert_eq!(model_names(query).await, ["model5", "model6", "model7"]);
    let query = TestModel::with_any_tags_of_type(TestModel::query(), &["secondType"]);
    assert_eq!(model_names(query).await, ["model7"]);

    let query = TestModel::with_any_tags(TestModel::query(), ["tagC", "tagD"], None).await?;
    assert_eq!(model_names(query).await, ["model3", "model4"]);
    let query = TestModel::with_any_tags(TestModel::query(), ["tagB", "tagC", "nonExistingTag"], None).await?;
    assert_eq!(model_names(query).await, ["model2", "model3"]);

    let query = TestModel::with_all_tags(TestModel::query(), ["tagA", "tagB"], None).await?;
    assert_eq!(model_names(query).await, ["model2", "model3"]);
    let query = TestModel::with_all_tags(TestModel::query(), ["tagB", "nonExistingTag"], None).await?;
    assert!(model_names(query).await.is_empty());

    let query = TestModel::without_tags(TestModel::query(), ["tagB", "tagE"], None).await?;
    assert_eq!(
        model_names(query).await,
        ["model1", "model4", "model5", "model6", "model7"]
    );
    let query = TestModel::without_tags(TestModel::query(), ["tagE"], Some("typedTag")).await?;
    assert_eq!(model_names(query).await, ["model1", "model2", "model3", "model4"]);

    let query = TestModel::with_all_tags(TestModel::query(), ["tagE", "tagF"], Some("typedTag")).await?;
    assert_eq!(model_names(query).await, ["model5"]);
    let query = TestModel::with_all_tags_of_any_type(TestModel::query(), ["tagE", "tagG"]).await?;
    assert_eq!(model_names(query).await, ["model7"]);
    let query = TestModel::with_any_tags_of_any_type(TestModel::query(), ["tagF", "tagG"]).await?;
    assert_eq!(model_names(query).await, ["model5", "model7"]);
    Ok(())
}
