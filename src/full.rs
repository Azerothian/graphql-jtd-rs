//! The full form: `type`, `nullable`, `properties`/`optionalProperties`,
//! `definitions`.

use apollo_compiler::schema::{ExtendedType, InputValueDefinition, Type};
use apollo_compiler::{Node, Schema};

use crate::context::{
    implementations, is_root, object_kind, root_names, schema_types, target, union_members,
    CurrentObject, Target,
};
use crate::{
    check_names, Error, Jtd, JtdDict, JtdMetadata, JtdOptions, JtdRoot, JtdType, RootMetadata,
};

/// The definition of a field's innermost named type.
fn named_def(
    field_type: &Type,
    name: &str,
    current: &CurrentObject<'_>,
    options: &JtdOptions<'_>,
) -> Jtd {
    let named = Type::Named(field_type.inner_named_type().clone());
    match target(current.schema, field_type) {
        Target::Scalar(scalar) => match scalar.as_str() {
            "Int" => leaf(JtdType::Int32),
            "ID" => Jtd {
                type_: Some(JtdType::String),
                metadata: Some(JtdMetadata {
                    id: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            },
            "String" => leaf(JtdType::String),
            "Float" => leaf(JtdType::Float32),
            "Boolean" => leaf(JtdType::Boolean),
            _ => match options
                .custom_scalar_resolver
                .as_ref()
                .and_then(|f| f(name, &named, current))
            {
                Some(t) => leaf(t),
                None => {
                    tracing::error!(target: "graphql_jtd", "no scalar type found for {scalar}");
                    leaf(JtdType::Unknown)
                }
            },
        },
        Target::Ref(r) => Jtd {
            ref_: Some(r),
            ..Default::default()
        },
        Target::Unknown => {
            tracing::error!(target: "graphql_jtd", "unknown gql type {named}");
            leaf(JtdType::Unknown)
        }
    }
}

/// Wraps the named type's definition in `elements` for each list level,
/// with `nullable` at every level.
fn wrap(ty: &Type, named: &Jtd) -> Jtd {
    let mut def = match ty {
        Type::Named(_) | Type::NonNullNamed(_) => named.clone(),
        Type::List(item) | Type::NonNullList(item) => Jtd {
            elements: Some(Box::new(wrap(item, named))),
            ..Default::default()
        },
    };
    def.nullable = Some(!ty.is_non_null());
    def
}

/// Builds a field's or argument's definition: the named type's definition,
/// wrapped for lists and nullability, with the field's mapped arguments,
/// then post-processed.
fn create_type(
    field_type: &Type,
    name: &str,
    arguments: Option<JtdDict>,
    current: &CurrentObject<'_>,
    options: &JtdOptions<'_>,
) -> Jtd {
    let named = named_def(field_type, name, current, options);
    let mut type_def = wrap(field_type, &named);
    type_def.arguments = arguments;
    if let Some(post) = &options.scalar_post_processor {
        let inner = Type::Named(field_type.inner_named_type().clone());
        let is_scalar = matches!(target(current.schema, field_type), Target::Scalar(_));
        if let Some(replacement) = post(&mut type_def, name, &inner, current, is_scalar) {
            type_def = replacement;
        }
    }
    type_def
}

fn leaf(t: JtdType) -> Jtd {
    Jtd {
        type_: Some(t),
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
    options: &JtdOptions<'_>,
) -> Option<JtdDict> {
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
fn object_mapper(name: &str, ty: &ExtendedType, schema: &Schema, options: &JtdOptions<'_>) -> Jtd {
    let current = CurrentObject {
        kind: object_kind(ty),
        name,
        definition: ty,
        schema,
        field: None,
    };
    let is_interface = matches!(ty, ExtendedType::Interface(_));
    let mut out = Jtd {
        metadata: Some(JtdMetadata {
            name: Some(name.to_owned()),
            root_element: is_root(schema, name).then_some(true),
            interface: is_interface.then_some(true),
            implementations: is_interface.then(|| implementations(schema, name)),
            ..Default::default()
        }),
        properties: Some(JtdDict::new()),
        optional_properties: Some(JtdDict::new()),
        ..Default::default()
    };
    let mut place = |field_name: &str, type_def: Jtd| {
        let dict = if type_def.nullable == Some(true) {
            &mut out.optional_properties
        } else {
            &mut out.properties
        };
        dict.get_or_insert_with(JtdDict::new)
            .insert(field_name.to_owned(), type_def);
    };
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
            place(field_name, type_def);
        }
    }
    if let ExtendedType::InputObject(obj) = ty {
        for (field_name, field) in &obj.fields {
            place(
                field_name,
                create_type(&field.ty, field_name, None, &current, options),
            );
        }
    }
    out
}

fn union_mapper(name: &str, ty: &ExtendedType) -> Jtd {
    Jtd {
        metadata: Some(JtdMetadata {
            name: Some(name.to_owned()),
            union: Some(true),
            ..Default::default()
        }),
        discriminator: Some("__typename".to_owned()),
        mapping: Some(
            union_members(ty)
                .into_iter()
                .map(|m| {
                    let def = Jtd {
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
pub fn create_types(schema: &Schema, options: &JtdOptions<'_>) -> Vec<Jtd> {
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
        out.push(Jtd {
            metadata: Some(JtdMetadata {
                name: Some((*name).to_owned()),
                ..Default::default()
            }),
            enum_: Some(e.values.keys().map(|v| v.to_string()).collect()),
            ..Default::default()
        });
    }
    out
}

/// Puts root types in `optionalProperties` and everything else in
/// `definitions`, keyed by `metadata.name`, in list order
/// (`generateJTDFromTypes`).
///
/// Every definition must have a `metadata.name`, and no two may share one:
/// otherwise this returns [`Error::Unnamed`] or [`Error::DuplicateName`]
/// instead of dropping or overwriting a definition.
pub fn generate_jtd_from_types(types: Vec<Jtd>, metadata: RootMetadata) -> Result<JtdRoot, Error> {
    check_names(
        types
            .iter()
            .map(|t| t.metadata.as_ref().and_then(|md| md.name.as_deref())),
    )?;
    Ok(assemble(types, metadata))
}

/// Places definitions whose names are known to be present and unique.
fn assemble(types: Vec<Jtd>, metadata: RootMetadata) -> JtdRoot {
    let mut root = JtdRoot {
        metadata,
        ..Default::default()
    };
    for t in types {
        let Some(md) = &t.metadata else { continue };
        let Some(name) = md.name.clone() else {
            continue;
        };
        if md.root_element == Some(true) {
            root.optional_properties.insert(name, t);
        } else {
            root.definitions.insert(name, t);
        }
    }
    root
}

/// Generates the full-form document for a schema (`generateJDTFromSchema`).
pub fn generate_jtd_from_schema(schema: &Schema, options: &JtdOptions<'_>) -> JtdRoot {
    // Type names are unique in a schema, so nothing is dropped or overwritten.
    assemble(create_types(schema, options), root_names(schema))
}
