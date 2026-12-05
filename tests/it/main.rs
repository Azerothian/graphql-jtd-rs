#![allow(missing_docs)]

mod checks;
mod full;
mod golden;
mod min;

pub fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn schema(name: &str) -> graphql_jtd::apollo_compiler::Schema {
    graphql_jtd::parse_schema(&fixture(&format!("{name}.graphql"))).unwrap()
}
