//! Port of `__tests__/min.test.ts`.

use graphql_jtd::*;

use crate::schema;

fn gen(name: &str) -> JtdMinRoot {
    generate_jtd_min_from_schema(&schema(name), &JtdMinOptions::new())
}

fn p<'a>(def: &'a JtdMin, key: &str) -> &'a JtdMin {
    &def.p.as_ref().unwrap()[key]
}

#[test]
fn root_elements() {
    let root = gen("demo");
    assert!(root.p.contains_key("Mutation"));
    let md = root.p["Query"].md.as_ref().unwrap();
    assert_eq!(md.n.as_deref(), Some("Query"));
    assert_eq!(md.re, Some(true));
}

#[test]
fn arguments() {
    let root = gen("demo");
    let args = p(&root.p["Query"], "queryTest1").args.as_ref().unwrap();
    assert_eq!(args["arg1"].t, Some(JtdMinType::String));
    assert_eq!(args["arg1"].rq, Some(true));
    assert_eq!(args["arg2"].rq, None);
}

#[test]
fn input_and_result() {
    let root = gen("demo");
    assert!(root.def.contains_key("test1Result"));
    assert!(root.def.contains_key("test1input1"));
}

#[test]
fn boolean() {
    let root = gen("demo");
    assert_eq!(
        p(&root.p["Query"], "testBoolean").t,
        Some(JtdMinType::Boolean)
    );
}

#[test]
fn custom_scalar_without_resolver() {
    let root = gen("custom");
    let query = &root.p["Query"];
    assert_eq!(p(query, "hello").t, Some(JtdMinType::String));
    assert_eq!(p(query, "date").t, Some(JtdMinType::Unknown));
}

#[test]
fn custom_scalar_with_resolver() {
    let options = JtdMinOptions::new().custom_scalar_resolver(|_, ty, _| {
        (ty.to_string() == "GQLTDate").then_some(JtdMinType::Timestamp)
    });
    let root = generate_jtd_min_from_schema(&schema("custom"), &options);
    let query = &root.p["Query"];
    assert_eq!(p(query, "hello").t, Some(JtdMinType::String));
    assert_eq!(p(query, "date").t, Some(JtdMinType::Timestamp));
}

#[test]
fn id_type() {
    let root = gen("custom");
    let query = &root.p["Query"];
    assert_eq!(p(query, "id").t, Some(JtdMinType::String));
    assert_eq!(p(query, "id").md.as_ref().unwrap().id, Some(true));
    assert!(p(query, "hello").md.is_none());
}

#[test]
fn scalar_post_processor() {
    let options = JtdMinOptions::new().scalar_post_processor(|def, name, _, _, _| {
        if name == "parentId" {
            if let Some(md) = &mut def.md {
                md.n = Some("parent".into());
            }
        }
        None
    });
    let root = generate_jtd_min_from_schema(&schema("relay"), &options);
    let parent_id = p(&root.def["Child"], "parentId");
    assert_eq!(parent_id.md.as_ref().unwrap().n.as_deref(), Some("parent"));
}

#[test]
fn required_input() {
    let root = gen("required_input");
    assert_eq!(p(&root.def["ChildInput"], "parentId").rq, Some(true));
}
