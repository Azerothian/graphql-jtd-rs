//! Schema validation, name collisions in `generate_*_from_types`, and the
//! post-processor's scope and order.

use std::cell::RefCell;

use graphql_jtd::*;

fn invalid(sdl: &str) -> String {
    match parse_schema(sdl) {
        Err(Error::Invalid(message)) => message,
        other => panic!("expected Error::Invalid, got {other:?}"),
    }
}

#[test]
fn undefined_types_are_rejected() {
    let message = invalid("type Query { post: Post }");
    assert!(message.contains("Post"), "{message}");
    let err = generate_jtd_from_sdl("type Query { post: Post }", &JtdOptions::new()).unwrap_err();
    assert!(
        err.to_string().starts_with("invalid GraphQL schema:\n"),
        "{err}"
    );
    assert!(matches!(
        generate_jtd_min_from_sdl("type Query { post: Post }", &JtdMinOptions::new()),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn other_invalid_schemas_are_rejected() {
    // An input type used as an output type.
    invalid("input In { a: Int } type Query { a: In }");
    // An output type used as an argument.
    invalid("type Out { a: Int } type Query { a(o: Out): Int }");
    // An object type with no fields.
    invalid("type Empty type Query { a: Empty }");
    // A union member that is not an object type.
    invalid("enum E { A } union U = E type Query { u: U }");
    // An object that does not implement its interface's fields.
    invalid("interface Node { id: ID! } type User implements Node { name: String } type Query { u: User }");
    // A root type that is not an object type.
    invalid("schema { query: Q } input Q { a: Int }");
}

#[test]
fn every_problem_is_reported() {
    let message = invalid("type Query { a: A b: B }");
    assert!(message.contains("cannot find type `A`"), "{message}");
    assert!(message.contains("cannot find type `B`"), "{message}");
    assert!(message.contains("schema.graphql"), "{message}");
}

#[test]
fn syntax_and_build_errors_are_parse_errors() {
    assert!(matches!(parse_schema("type Query {"), Err(Error::Parse(_))));
    let err = parse_schema("type Query { a: Int } type Query { b: Int }").unwrap_err();
    assert!(matches!(err, Error::Parse(_)), "{err:?}");
    assert!(err
        .to_string()
        .starts_with("cannot parse the GraphQL schema:\n"));
}

#[test]
fn a_schema_without_a_query_type_is_accepted() {
    let root =
        generate_jtd_from_sdl("type Mutation { ping: Boolean }", &JtdOptions::new()).unwrap();
    assert_eq!(root.metadata.query, None);
    assert_eq!(root.metadata.mutation.as_deref(), Some("Mutation"));
    // But not when something else is wrong with it too.
    invalid("type Mutation { ping: Missing }");
}

#[test]
fn validate_schema_checks_a_schema_built_elsewhere() {
    let schema = apollo_compiler::Schema::parse("type Query { post: Post }", "s.graphql").unwrap();
    assert!(matches!(validate_schema(&schema), Err(Error::Invalid(_))));
    // The schema generators do not validate: an undefined type maps to
    // `unknown` (and is logged).
    let root = generate_jtd_from_schema(&schema, &JtdOptions::new());
    let post = &root.optional_properties["Query"]
        .optional_properties
        .as_ref()
        .unwrap()["post"];
    assert_eq!(post.type_, Some(JtdType::Unknown));
    assert!(validate_schema(&crate::schema("edge_cases")).is_ok());
}

fn named(name: &str, root: bool) -> Jtd {
    Jtd {
        metadata: Some(JtdMetadata {
            name: Some(name.into()),
            root_element: root.then_some(true),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn named_min(name: &str, root: bool) -> JtdMin {
    JtdMin {
        md: Some(JtdMinMetadata {
            n: Some(name.into()),
            re: root.then_some(true),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn from_types_places_unique_names() {
    let root = generate_jtd_from_types(
        vec![named("A", false), named("Query", true), named("B", false)],
        RootMetadata::default(),
    )
    .unwrap();
    assert_eq!(root.definitions.keys().collect::<Vec<_>>(), ["A", "B"]);
    assert_eq!(
        root.optional_properties.keys().collect::<Vec<_>>(),
        ["Query"]
    );
    let root = generate_jtd_min_from_types(
        vec![named_min("A", false), named_min("Query", true)],
        RootMetadata::default(),
    )
    .unwrap();
    assert_eq!(root.def.keys().collect::<Vec<_>>(), ["A"]);
    assert_eq!(root.p.keys().collect::<Vec<_>>(), ["Query"]);
}

#[test]
fn from_types_rejects_duplicate_names() {
    let dup = |a, b| Error::DuplicateName {
        name: "A".into(),
        indices: (a, b),
    };
    let err = generate_jtd_from_types(
        vec![named("A", false), named("B", false), named("A", false)],
        RootMetadata::default(),
    )
    .unwrap_err();
    assert_eq!(err, dup(0, 2));
    assert_eq!(
        err.to_string(),
        "duplicate definition name `A` (definitions 0 and 2)"
    );
    // A root and a non-root with the same name collide too.
    assert_eq!(
        generate_jtd_from_types(
            vec![named("A", true), named("A", false)],
            Default::default()
        )
        .unwrap_err(),
        dup(0, 1)
    );
    assert_eq!(
        generate_jtd_min_from_types(
            vec![named_min("A", false), named_min("A", true)],
            Default::default()
        )
        .unwrap_err(),
        dup(0, 1)
    );
}

#[test]
fn from_types_rejects_unnamed_definitions() {
    assert_eq!(
        generate_jtd_from_types(vec![named("A", false), Jtd::default()], Default::default())
            .unwrap_err(),
        Error::Unnamed { index: 1 }
    );
    let mut no_name = named("A", false);
    no_name.metadata.as_mut().unwrap().name = None;
    assert_eq!(
        generate_jtd_from_types(vec![no_name], Default::default()).unwrap_err(),
        Error::Unnamed { index: 0 }
    );
    assert_eq!(
        generate_jtd_min_from_types(vec![JtdMin::default()], Default::default()).unwrap_err(),
        Error::Unnamed { index: 0 }
    );
}

#[test]
fn from_schema_equals_from_types() {
    let s = crate::schema("edge_cases");
    let roots = RootMetadata {
        query: Some("RootQuery".into()),
        mutation: Some("RootMutation".into()),
        subscription: Some("RootSubscription".into()),
        ..Default::default()
    };
    assert_eq!(
        generate_jtd_from_types(full::create_types(&s, &JtdOptions::new()), roots.clone()).unwrap(),
        generate_jtd_from_schema(&s, &JtdOptions::new())
    );
    assert_eq!(
        generate_jtd_min_from_types(min::create_types(&s, &JtdMinOptions::new()), roots).unwrap(),
        generate_jtd_min_from_schema(&s, &JtdMinOptions::new())
    );
}

const ARGS: &str = "
  type Query {
    id: ID
    item(id: ID!, tags: [String]): Item
  }
  type Item { id: ID! }
";

#[test]
fn post_processor_sees_arguments_after_they_are_processed() {
    let calls = RefCell::new(Vec::new());
    let options = JtdOptions::new().scalar_post_processor(|def, name, _, current, _| {
        calls.borrow_mut().push(format!(
            "{}.{}{}",
            current.name,
            current.field.map(|f| format!("{f}(")).unwrap_or_default(),
            name
        ));
        if current.field.is_none() && name == "item" {
            // The arguments are already there, post-processed.
            let args = def.arguments.as_ref().expect("arguments attached");
            assert_eq!(
                args["id"].metadata.as_ref().unwrap().extra["arg"],
                serde_json::json!(true)
            );
        }
        if current.field.is_some() {
            def.metadata
                .get_or_insert_with(Default::default)
                .extra
                .insert("arg".into(), true.into());
        }
        None
    });
    let root = generate_jtd_from_sdl(ARGS, &options).unwrap();
    assert_eq!(
        *calls.borrow(),
        [
            "Query.id",
            "Query.item(id",
            "Query.item(tags",
            "Query.item",
            "Item.id",
        ]
    );
    // A field named like an argument is told apart by `current.field`.
    let query = &root.optional_properties["Query"];
    let id = &query.optional_properties.as_ref().unwrap()["id"];
    assert!(id.metadata.as_ref().unwrap().extra.is_empty());
}

#[test]
fn post_processor_has_the_last_word_on_arguments() {
    // Changing them in place.
    let options = JtdOptions::new().scalar_post_processor(|def, name, _, current, _| {
        if current.field.is_none() && name == "item" {
            def.arguments.as_mut().unwrap().shift_remove("tags");
        }
        None
    });
    let root = generate_jtd_from_sdl(ARGS, &options).unwrap();
    let item = &root.optional_properties["Query"]
        .optional_properties
        .as_ref()
        .unwrap()["item"];
    assert_eq!(
        item.arguments.as_ref().unwrap().keys().collect::<Vec<_>>(),
        ["id"]
    );

    // A replacement is used as it is: no arguments are added back.
    let options = JtdMinOptions::new().scalar_post_processor(|_, name, _, current, _| {
        (current.field.is_none() && name == "item").then(|| JtdMin {
            ref_: Some("Item".into()),
            ..Default::default()
        })
    });
    let root = generate_jtd_min_from_sdl(ARGS, &options).unwrap();
    let item = &root.p["Query"].p.as_ref().unwrap()["item"];
    assert_eq!(serde_json::to_string(item).unwrap(), r#"{"ref":"Item"}"#);
}

#[test]
fn post_processor_nullable_decides_placement() {
    let options = JtdOptions::new().scalar_post_processor(|def, name, _, current, _| {
        if current.field.is_none() && name == "item" {
            def.nullable = Some(false);
        }
        if name == "id" && current.name == "Query" && current.field.is_none() {
            def.nullable = None;
        }
        None
    });
    let root = generate_jtd_from_sdl(ARGS, &options).unwrap();
    let query = &root.optional_properties["Query"];
    let props = query.properties.as_ref().unwrap();
    assert!(props.contains_key("item") && props.contains_key("id"));
    assert!(query.optional_properties.as_ref().unwrap().is_empty());
}
