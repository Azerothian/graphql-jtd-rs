//! Port of `__tests__/jtd.test.ts`.

use graphql_jtd::*;

use crate::schema;

fn gen(name: &str) -> JtdRoot {
    generate_jtd_from_schema(&schema(name), &JtdOptions::new())
}

fn opt<'a>(def: &'a Jtd, key: &str) -> &'a Jtd {
    &def.optional_properties.as_ref().unwrap()[key]
}

fn req<'a>(def: &'a Jtd, key: &str) -> &'a Jtd {
    &def.properties.as_ref().unwrap()[key]
}

#[test]
fn root_elements() {
    let root = gen("demo");
    assert!(root.optional_properties.contains_key("Mutation"));
    let md = root.optional_properties["Query"].metadata.as_ref().unwrap();
    assert_eq!(md.name.as_deref(), Some("Query"));
    assert_eq!(md.root_element, Some(true));
    assert_eq!(root.metadata.query.as_deref(), Some("Query"));
    assert_eq!(root.metadata.mutation.as_deref(), Some("Mutation"));
}

#[test]
fn arguments() {
    let root = gen("demo");
    let query_test1 = req(&root.optional_properties["Query"], "queryTest1");
    let args = query_test1.arguments.as_ref().unwrap();
    assert_eq!(args["arg1"].type_, Some(JtdType::String));
    assert_eq!(args["arg1"].nullable, Some(false));
    assert_eq!(
        args["arg2"].elements.as_ref().unwrap().ref_.as_deref(),
        Some("test1input1")
    );
}

#[test]
fn input_and_result() {
    let root = gen("demo");
    assert!(root.definitions.contains_key("test1Result"));
    assert!(root.definitions.contains_key("test1input1"));
    assert_eq!(
        root.definitions["testEnum1"].enum_.as_deref(),
        Some(&["option1".to_owned(), "option2".into(), "option3".into()][..])
    );
}

#[test]
fn boolean() {
    let root = gen("demo");
    assert_eq!(
        opt(&root.optional_properties["Query"], "testBoolean").type_,
        Some(JtdType::Boolean)
    );
}

#[test]
fn custom_scalar_without_resolver() {
    let root = gen("custom");
    let query = &root.optional_properties["Query"];
    assert_eq!(opt(query, "hello").type_, Some(JtdType::String));
    assert_eq!(opt(query, "date").type_, Some(JtdType::Unknown));
}

#[test]
fn custom_scalar_with_resolver() {
    let options = JtdOptions::new().custom_scalar_resolver(|_, ty, _| {
        (ty.to_string() == "GQLTDate").then_some(JtdType::Timestamp)
    });
    let root = generate_jtd_from_schema(&schema("custom"), &options);
    let query = &root.optional_properties["Query"];
    assert_eq!(opt(query, "hello").type_, Some(JtdType::String));
    assert_eq!(opt(query, "date").type_, Some(JtdType::Timestamp));
}

#[test]
fn id_type() {
    let root = gen("custom");
    let query = &root.optional_properties["Query"];
    assert_eq!(opt(query, "id").type_, Some(JtdType::String));
    assert_eq!(opt(query, "id").metadata.as_ref().unwrap().id, Some(true));
    assert!(opt(query, "hello").metadata.is_none());
}

#[test]
fn scalar_post_processor() {
    let options = JtdOptions::new().scalar_post_processor(|def, name, _, _, _| {
        if name == "parentId" {
            if let Some(md) = &mut def.metadata {
                md.name = Some("parent".into());
            }
        }
        None
    });
    let root = generate_jtd_from_schema(&schema("relay"), &options);
    let parent_id = opt(&root.definitions["Child"], "parentId");
    assert_eq!(
        parent_id.metadata.as_ref().unwrap().name.as_deref(),
        Some("parent")
    );
}

#[test]
fn required_input() {
    let root = gen("required_input");
    assert_eq!(
        req(&root.definitions["ChildInput"], "parentId").nullable,
        Some(false)
    );
    assert!(root.metadata.query.is_none());
}
