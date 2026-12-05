//! The minified form: `t`, `rq`, `p`, `def`.

use apollo_compiler::schema::{ExtendedType, InputValueDefinition, Type};
use apollo_compiler::{Node, Schema};

use crate::context::{
    implementations, is_root, object_kind, root_names, schema_types, target, union_members,
    CurrentObject, Target,
};
use crate::{
    check_names, Error, JtdMin, JtdMinDict, JtdMinMetadata, JtdMinOptions, JtdMinRoot, JtdMinType,
    RootMetadata,
};

/// The definition of a field's innermost named type.
fn named_def(
    field_type: &Type,
    name: &str,
    current: &CurrentObject<'_>,
    options: &JtdMinOptions<'_>,
) -> JtdMin {
    let named = Type::Named(field_type.inner_named_type().clone());
    match target(current.schema, field_type) {
        Target::Scalar(scalar) => match scalar.as_str() {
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
            _ => match options
                .custom_scalar_resolver
                .as_ref()
                .and_then(|f| f(name, &named, current))
            {
                Some(t) => leaf(t),
                None => {
                    tracing::error!(target: "graphql_jtd", "no scalar type found for {scalar}");
                    leaf(JtdMinType::Unknown)
                }
            },
        },
        Target::Ref(r) => JtdMin {
            ref_: Some(r),
            ..Default::default()
        },
        Target::Unknown => {
            tracing::error!(target: "graphql_jtd", "unknown gql type {named}");
            leaf(JtdMinType::Unknown)
        }
    }
}

/// Wraps the named type's definition in `el` for each list level, with
/// `rq` at every non-null level.
fn wrap(ty: &Type, named: &JtdMin) -> JtdMin {
    let mut def = match ty {
        Type::Named(_) | Type::NonNullNamed(_) => named.clone(),
        Type::List(item) | Type::NonNullList(item) => JtdMin {
            el: Some(Box::new(wrap(item, named))),
            ..Default::default()
        },
    };
    if ty.is_non_null() {
        def.rq = Some(true);
    }
    def
}

/// Builds a field's or argument's definition: the named type's definition,
/// wrapped for lists and nullability, with the field's mapped arguments,
/// then post-processed.
fn create_type(
    field_type: &Type,
    name: &str,
    arguments: Option<JtdMinDict>,
    current: &CurrentObject<'_>,
    options: &JtdMinOptions<'_>,
) -> JtdMin {
    let named = named_def(field_type, name, current, options);
    let mut type_def = wrap(field_type, &named);
    type_def.args = arguments;
    if let Some(post) = &options.scalar_post_processor {
        let inner = Type::Named(field_type.inner_named_type().clone());
        let is_scalar = matches!(target(current.schema, field_type), Target::Scalar(_));
        if let Some(replacement) = post(&mut type_def, name, &inner, current, is_scalar) {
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

/// Maps a field's arguments, each post-processed; `None` when there are
/// none (`createArguments`). `current` is the object that holds the field;
/// set its [`CurrentObject::field`] to the field's name so the
/// post-processor can tell arguments from fields.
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
                    create_type(&a.ty, &a.name, None, current, options),
                )
            })
            .collect(),
    )
}

/// Maps an object, input object or interface to a properties form.
fn object_mapper(
    name: &str,
    ty: &ExtendedType,
    schema: &Schema,
    options: &JtdMinOptions<'_>,
) -> JtdMin {
    let current = CurrentObject {
        kind: object_kind(ty),
        name,
        definition: ty,
        schema,
        field: None,
    };
    let mut props = JtdMinDict::new();
    let fields = match ty {
        ExtendedType::Object(obj) => Some(&obj.fields),
        ExtendedType::Interface(i) => Some(&i.fields),
        _ => None,
    };
    if let Some(fields) = fields {
        for (field_name, field) in fields {
            let field_scope = CurrentObject {
                field: Some(field_name.as_str()),
                ..current
            };
            let arguments = create_arguments(&field.arguments, &field_scope, options);
            let type_def = create_type(&field.ty, field_name, arguments, &current, options);
            props.insert(field_name.to_string(), type_def);
        }
    }
    if let ExtendedType::InputObject(obj) = ty {
        for (field_name, field) in &obj.fields {
            props.insert(
                field_name.to_string(),
                create_type(&field.ty, field_name, None, &current, options),
            );
        }
    }
    let is_interface = matches!(ty, ExtendedType::Interface(_));
    JtdMin {
        md: Some(JtdMinMetadata {
            n: Some(name.to_owned()),
            re: is_root(schema, name).then_some(true),
            interface: is_interface.then_some(true),
            im: is_interface.then(|| implementations(schema, name)),
            ..Default::default()
        }),
        p: Some(props),
        ..Default::default()
    }
}

fn union_mapper(name: &str, ty: &ExtendedType) -> JtdMin {
    JtdMin {
        md: Some(JtdMinMetadata {
            n: Some(name.to_owned()),
            un: Some(true),
            ..Default::default()
        }),
        d: Some("__typename".to_owned()),
        mp: Some(
            union_members(ty)
                .into_iter()
                .map(|m| {
                    let def = JtdMin {
                        ref_: Some(m.clone()),
                        ..Default::default()
                    };
                    (m, def)
                })
                .collect(),
        ),
        ..Default::default()
    }
}

/// Maps every input object, object, interface, union and enum in the
/// schema, in that order, skipping introspection types (`createTypes`).
pub fn create_types(schema: &Schema, options: &JtdMinOptions<'_>) -> Vec<JtdMin> {
    let types = schema_types(schema);
    let mut out = Vec::new();
    for (name, ty) in types
        .inputs
        .iter()
        .chain(&types.objects)
        .chain(&types.interfaces)
    {
        out.push(object_mapper(name, ty, schema, options));
    }
    for (name, ty) in &types.unions {
        out.push(union_mapper(name, ty));
    }
    for (name, ty) in &types.enums {
        let ExtendedType::Enum(e) = ty else { continue };
        out.push(JtdMin {
            md: Some(JtdMinMetadata {
                n: Some((*name).to_owned()),
                ..Default::default()
            }),
            em: Some(e.values.keys().map(|v| v.to_string()).collect()),
            ..Default::default()
        });
    }
    out
}

/// Puts root types in `p` and everything else in `def`, keyed by `md.n`,
/// in list order (`generateJTDMinFromTypes`).
///
/// Every definition must have an `md.n`, and no two may share one:
/// otherwise this returns [`Error::Unnamed`] or [`Error::DuplicateName`]
/// instead of dropping or overwriting a definition.
pub fn generate_jtd_min_from_types(
    types: Vec<JtdMin>,
    metadata: RootMetadata,
) -> Result<JtdMinRoot, Error> {
    check_names(
        types
            .iter()
            .map(|t| t.md.as_ref().and_then(|md| md.n.as_deref())),
    )?;
    Ok(assemble(types, metadata))
}

/// Places definitions whose names are known to be present and unique.
fn assemble(types: Vec<JtdMin>, metadata: RootMetadata) -> JtdMinRoot {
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
    // Type names are unique in a schema, so nothing is dropped or overwritten.
    assemble(create_types(schema, options), root_names(schema))
}
