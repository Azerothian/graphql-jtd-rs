//! The minified form: `t`, `rq`, `p`, `def` (the TypeScript `min.ts`).

use apollo_compiler::schema::{ExtendedType, InputValueDefinition, Type};
use apollo_compiler::{Node, Schema};

use crate::context::{
    is_root, root_names, schema_types, unwrap, CurrentObject, ObjectKind, Target,
};
use crate::{
    JtdMin, JtdMinDict, JtdMinMetadata, JtdMinOptions, JtdMinRoot, JtdMinType, RootMetadata,
};

fn create_type(
    field_type: &Type,
    name: &str,
    current: &CurrentObject<'_>,
    options: &JtdMinOptions<'_>,
) -> JtdMin {
    let u = unwrap(current.schema, field_type);
    let mut is_scalar = false;
    let mut type_def = match &u.target {
        Target::Scalar(scalar) => {
            is_scalar = true;
            match scalar.as_str() {
                "Int" => leaf(JtdMinType::Int32),
                "ID" => JtdMin {
                    t: Some(JtdMinType::String),
                    md: Some(JtdMinMetadata {
                        id: Some(true),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                "String" => leaf(JtdMinType::String),
                "Float" => leaf(JtdMinType::Float32),
                "Boolean" => leaf(JtdMinType::Boolean),
                _ => {
                    let custom = options
                        .custom_scalar_resolver
                        .as_ref()
                        .and_then(|f| f(name, &u.inner, current));
                    match custom {
                        Some(t) => leaf(t),
                        None => {
                            tracing::error!(target: "graphql_jtd", "no scalar type found for {}", u.inner);
                            leaf(JtdMinType::Unknown)
                        }
                    }
                }
            }
        }
        Target::Ref(r) => JtdMin {
            ref_: Some(r.clone()),
            ..Default::default()
        },
        Target::Unknown => {
            tracing::error!(target: "graphql_jtd", "unknown gql type {}", u.inner);
            JtdMin::default()
        }
    };
    if u.is_list {
        type_def = JtdMin {
            el: Some(Box::new(type_def)),
            ..Default::default()
        };
    }
    if u.required {
        type_def.rq = Some(true);
    }
    if let Some(post) = &options.scalar_post_processor {
        if let Some(replacement) = post(&mut type_def, name, &u.inner, current, is_scalar) {
            type_def = replacement;
        }
    }
    type_def
}

fn leaf(t: JtdMinType) -> JtdMin {
    JtdMin {
        t: Some(t),
        ..Default::default()
    }
}

/// Maps a field's arguments; `None` when there are none (`createArguments`).
pub fn create_arguments(
    args: &[Node<InputValueDefinition>],
    current: &CurrentObject<'_>,
    options: &JtdMinOptions<'_>,
) -> Option<JtdMinDict> {
    if args.is_empty() {
        return None;
    }
    Some(
        args.iter()
            .map(|a| {
                (
                    a.name.to_string(),
                    create_type(&a.ty, &a.name, current, options),
                )
            })
            .collect(),
    )
}

fn object_mapper(
    name: &str,
    ty: &ExtendedType,
    schema: &Schema,
    options: &JtdMinOptions<'_>,
) -> JtdMin {
    let kind = match ty {
        ExtendedType::InputObject(_) => ObjectKind::InputObject,
        _ => ObjectKind::Object,
    };
    let current = CurrentObject {
        kind,
        name,
        definition: ty,
        schema,
    };
    let mut props = JtdMinDict::new();
    match ty {
        ExtendedType::Object(obj) => {
            for (field_name, field) in &obj.fields {
                let mut type_def = create_type(&field.ty, field_name, &current, options);
                type_def.args = create_arguments(&field.arguments, &current, options);
                props.insert(field_name.to_string(), type_def);
            }
        }
        ExtendedType::InputObject(obj) => {
            for (field_name, field) in &obj.fields {
                props.insert(
                    field_name.to_string(),
                    create_type(&field.ty, field_name, &current, options),
                );
            }
        }
        _ => {}
    }
    JtdMin {
        md: Some(JtdMinMetadata {
            n: Some(name.to_owned()),
            re: is_root(schema, name).then_some(true),
            ..Default::default()
        }),
        p: Some(props),
        ..Default::default()
    }
}

/// Maps every input object, then every object, then every enum in the
/// schema, skipping introspection types (`createTypes`).
pub fn create_types(schema: &Schema, options: &JtdMinOptions<'_>) -> Vec<JtdMin> {
    let types = schema_types(schema);
    let mut out = Vec::new();
    for (name, ty) in types.inputs.iter().chain(&types.objects) {
        out.push(object_mapper(name, ty, schema, options));
    }
    for (name, ty) in &types.enums {
        let ExtendedType::Enum(e) = ty else { continue };
        out.push(JtdMin {
            md: Some(JtdMinMetadata {
                n: Some((*name).to_owned()),
                ..Default::default()
            }),
            enum_: Some(e.values.keys().map(|v| v.to_string()).collect()),
            ..Default::default()
        });
    }
    out
}

/// Puts root types in `p` and everything else in `def`, keyed by `md.n`
/// (`generateJTDMinFromTypes`).
pub fn generate_jtd_min_from_types(types: Vec<JtdMin>, metadata: RootMetadata) -> JtdMinRoot {
    let mut root = JtdMinRoot {
        md: metadata,
        ..Default::default()
    };
    for t in types {
        let Some(md) = &t.md else { continue };
        let Some(name) = md.n.clone() else { continue };
        if md.re == Some(true) {
            root.p.insert(name, t);
        } else {
            root.def.insert(name, t);
        }
    }
    root
}

/// Generates the minified document for a schema (`generateJDTMinFromSchema`).
pub fn generate_jtd_min_from_schema(schema: &Schema, options: &JtdMinOptions<'_>) -> JtdMinRoot {
    generate_jtd_min_from_types(create_types(schema, options), root_names(schema))
}
