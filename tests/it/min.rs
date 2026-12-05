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

fn json(def: &JtdMin) -> String {
    serde_json::to_string(def).unwrap()
}

const SHAPES: &str = r#"
    interface Node { id: ID! }
    type User implements Node { id: ID! }
    union SearchResult = User
    enum Level { LOW HIGH }
    type Query {
      tags: [String]
      matrix: [[Int!]]!
      node: Node
      search: SearchResult
      level: Level
    }
    type Subscription { userAdded: User! }
"#;

#[test]
fn lists_keep_their_item_type_at_every_level() {
    let root = generate_jtd_min_from_sdl(SHAPES, &JtdMinOptions::new()).unwrap();
    let query = &root.p["Query"];
    assert_eq!(json(p(query, "tags")), r#"{"el":{"t":"st"}}"#);
    assert_eq!(
        json(p(query, "matrix")),
        r#"{"el":{"el":{"t":"i32","rq":true}},"rq":true}"#
    );
}

#[test]
fn interfaces_and_unions_are_refs_with_definitions() {
    let root = generate_jtd_min_from_sdl(SHAPES, &JtdMinOptions::new()).unwrap();
    let query = &root.p["Query"];
    assert_eq!(p(query, "node").ref_.as_deref(), Some("Node"));
    assert_eq!(p(query, "search").ref_.as_deref(), Some("SearchResult"));
    assert_eq!(
        json(&root.def["Node"]),
        r#"{"md":{"n":"Node","if":true,"im":["User"]},"p":{"id":{"t":"st","md":{"id":true},"rq":true}}}"#
    );
    assert_eq!(
        json(&root.def["SearchResult"]),
        r#"{"md":{"n":"SearchResult","un":true},"d":"__typename","mp":{"User":{"ref":"User"}}}"#
    );
}

#[test]
fn enum_values_are_written_as_em() {
    let root = generate_jtd_min_from_sdl(SHAPES, &JtdMinOptions::new()).unwrap();
    assert_eq!(
        json(&root.def["Level"]),
        r#"{"md":{"n":"Level"},"em":["LOW","HIGH"]}"#
    );
}

#[test]
fn root_metadata_names_subscription() {
    let root = generate_jtd_min_from_sdl(SHAPES, &JtdMinOptions::new()).unwrap();
    assert_eq!(root.md.subscription.as_deref(), Some("Subscription"));
}
