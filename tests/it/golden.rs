//! Expected output for the schemas in `tests/fixtures/*.graphql`, kept as
//! `tests/fixtures/*.json`. After a deliberate output change, rewrite them
//! with `BLESS=1 cargo test` and review the diff.
//!
//! `scripts/check-against-ts/run.sh` checks the TypeScript library
//! (@azerothian/graphql-jtd 4.x) gives the same JSON for the same cases.

use graphql_jtd::*;
use serde::Serialize;

use crate::{fixture, schema};

fn full_resolver(
    _: &str,
    ty: &apollo_compiler::schema::Type,
    _: &CurrentObject<'_>,
) -> Option<JtdType> {
    matches!(ty.inner_named_type().as_str(), "GQLTDate" | "DateTime").then_some(JtdType::Timestamp)
}

fn min_resolver(
    _: &str,
    ty: &apollo_compiler::schema::Type,
    _: &CurrentObject<'_>,
) -> Option<JtdMinType> {
    matches!(ty.inner_named_type().as_str(), "GQLTDate" | "DateTime")
        .then_some(JtdMinType::Timestamp)
}

fn check(case: &str, actual: &impl Serialize) {
    let actual = serde_json::to_string(actual).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{case}.json"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = fixture(&format!("{case}.json"));
    if actual != expected {
        let pretty = |s: &str| {
            serde_json::to_string_pretty(&serde_json::from_str::<serde_json::Value>(s).unwrap())
                .unwrap()
        };
        assert_eq!(pretty(&actual), pretty(&expected), "{case}: JSON differs");
        panic!("{case}: same JSON value, different key order");
    }
}

#[test]
fn without_options() {
    for name in ["demo", "custom", "relay", "required_input", "edge_cases"] {
        let s = schema(name);
        check(
            &format!("{name}.full"),
            &generate_jtd_from_schema(&s, &JtdOptions::new()),
        );
        check(
            &format!("{name}.min"),
            &generate_jtd_min_from_schema(&s, &JtdMinOptions::new()),
        );
    }
}

#[test]
fn custom_scalar_resolver() {
    for name in ["custom", "edge_cases"] {
        let s = schema(name);
        let full = JtdOptions::new().custom_scalar_resolver(full_resolver);
        let min = JtdMinOptions::new().custom_scalar_resolver(min_resolver);
        check(
            &format!("{name}.full.resolver"),
            &generate_jtd_from_schema(&s, &full),
        );
        check(
            &format!("{name}.min.resolver"),
            &generate_jtd_min_from_schema(&s, &min),
        );
    }
}

#[test]
fn post_processor_changes_in_place() {
    let s = schema("relay");
    let full = JtdOptions::new().scalar_post_processor(|def, name, _, _, _| {
        if name == "parentId" {
            if let Some(md) = &mut def.metadata {
                md.name = Some("parent".into());
            }
        }
        None
    });
    check("relay.full.post", &generate_jtd_from_schema(&s, &full));
    let min = JtdMinOptions::new().scalar_post_processor(|def, name, _, _, _| {
        if name == "parentId" {
            if let Some(md) = &mut def.md {
                md.n = Some("parent".into());
            }
        }
        None
    });
    check("relay.min.post", &generate_jtd_min_from_schema(&s, &min));
}

#[test]
fn post_processor_replaces() {
    let s = schema("edge_cases");
    let full = JtdOptions::new().scalar_post_processor(|def, name, _, current, is_scalar| {
        if !(is_scalar && name == "id") {
            return None;
        }
        let mut out = def.clone();
        let md = out.metadata.get_or_insert_with(Default::default);
        md.extra.insert("owner".into(), current.name.into());
        md.extra
            .insert("kind".into(), current.kind.type_tag().into());
        Some(out)
    });
    check("edge_cases.full.post", &generate_jtd_from_schema(&s, &full));
    let min = JtdMinOptions::new().scalar_post_processor(|def, name, _, current, is_scalar| {
        if !(is_scalar && name == "id") {
            return None;
        }
        let mut out = def.clone();
        let md = out.md.get_or_insert_with(Default::default);
        md.extra.insert("owner".into(), current.name.into());
        md.extra
            .insert("kind".into(), current.kind.type_tag().into());
        Some(out)
    });
    check(
        "edge_cases.min.post",
        &generate_jtd_min_from_schema(&s, &min),
    );
}

#[test]
fn round_trips_through_serde() {
    let s = schema("edge_cases");
    let root = generate_jtd_from_schema(&s, &JtdOptions::new());
    let back: JtdRoot = serde_json::from_str(&serde_json::to_string(&root).unwrap()).unwrap();
    assert_eq!(back, root);
    let root = generate_jtd_min_from_schema(&s, &JtdMinOptions::new());
    let back: JtdMinRoot = serde_json::from_str(&serde_json::to_string(&root).unwrap()).unwrap();
    assert_eq!(back, root);
}
