//! What the generators know about a field while they map it, shared by the
//! full and minified forms.

use apollo_compiler::schema::{ExtendedType, Type};
use apollo_compiler::Schema;

/// Which kind of GraphQL type holds the field being mapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectKind {
    /// An output object type.
    Object,
    /// An input object type.
    InputObject,
    /// An interface type.
    Interface,
}

impl ObjectKind {
    /// The graphql-js class tag the TypeScript library reports as
    /// `currentObject.type`: `GraphQLObjectType`, `GraphQLInputObjectType`
    /// or `GraphQLInterfaceType`.
    pub fn type_tag(self) -> &'static str {
        match self {
            Self::Object => "GraphQLObjectType",
            Self::InputObject => "GraphQLInputObjectType",
            Self::Interface => "GraphQLInterfaceType",
        }
    }
}

/// The object, input object or interface whose field (or field argument) is being
/// mapped (`JtdCurrentObject`).
///
/// `field` tells a field from an argument: it is `None` while a field
/// (object, input object or interface field) is mapped, and names the field
/// while one of that field's arguments is mapped.
#[derive(Clone, Copy, Debug)]
pub struct CurrentObject<'a> {
    /// Object, input object or interface.
    pub kind: ObjectKind,
    /// The type's name.
    pub name: &'a str,
    /// The type's definition.
    pub definition: &'a ExtendedType,
    /// The whole schema, to look up other types.
    pub schema: &'a Schema,
    /// The field whose argument is being mapped; `None` when the field
    /// itself is being mapped.
    pub field: Option<&'a str>,
}

/// Maps a custom scalar to a type keyword: called with the field (or
/// argument) name, its innermost named type (all non-null and list wrappers
/// removed), and the object that holds it. `None` leaves it `unknown`.
pub type CustomScalarResolver<'a, T> = dyn Fn(&str, &Type, &CurrentObject<'_>) -> Option<T> + 'a;

/// Runs once on every field and every field argument, whatever its type
/// (not only scalars), after its definition is complete: called with the
/// definition (which it may change in place), the field or argument name,
/// its innermost named type, the object that holds it (with
/// [`CurrentObject::field`] set for an argument), and whether that type is
/// a scalar.
///
/// The definition is the outermost level (for a list, the leaf is inside
/// `elements` / `el`), and for an object or interface field it already
/// holds the field's mapped arguments (`arguments` / `args`). A field's
/// arguments are post-processed before the field. Returning `Some` replaces
/// the whole definition, arguments included; returning `None` keeps it as
/// changed in place. Either way the result is final: the generator only
/// reads its `nullable` to place the field (full form).
pub type ScalarPostProcessor<'a, J> =
    dyn Fn(&mut J, &str, &Type, &CurrentObject<'_>, bool) -> Option<J> + 'a;

/// Options for the generators (`generateJTDOptions` / `generateJTDMinOptions`).
///
/// Use [`JtdOptions`](crate::JtdOptions) for the full form and
/// [`JtdMinOptions`](crate::JtdMinOptions) for the minified form.
pub struct Options<'a, J, T> {
    /// See [`CustomScalarResolver`].
    pub custom_scalar_resolver: Option<Box<CustomScalarResolver<'a, T>>>,
    /// See [`ScalarPostProcessor`].
    pub scalar_post_processor: Option<Box<ScalarPostProcessor<'a, J>>>,
}

impl<J, T> Default for Options<'_, J, T> {
    fn default() -> Self {
        Self {
            custom_scalar_resolver: None,
            scalar_post_processor: None,
        }
    }
}

impl<'a, J, T> Options<'a, J, T> {
    /// No resolver and no post-processor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the custom scalar resolver.
    pub fn custom_scalar_resolver(
        mut self,
        f: impl Fn(&str, &Type, &CurrentObject<'_>) -> Option<T> + 'a,
    ) -> Self {
        self.custom_scalar_resolver = Some(Box::new(f));
        self
    }

    /// Sets the scalar post-processor.
    pub fn scalar_post_processor(
        mut self,
        f: impl Fn(&mut J, &str, &Type, &CurrentObject<'_>, bool) -> Option<J> + 'a,
    ) -> Self {
        self.scalar_post_processor = Some(Box::new(f));
        self
    }
}

impl<J, T> std::fmt::Debug for Options<'_, J, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Options")
            .field(
                "custom_scalar_resolver",
                &self.custom_scalar_resolver.is_some(),
            )
            .field(
                "scalar_post_processor",
                &self.scalar_post_processor.is_some(),
            )
            .finish()
    }
}

/// What a field's innermost named type maps to, before it is written in
/// either form.
pub(crate) enum Target {
    /// A scalar, by name.
    Scalar(String),
    /// An object, input object, interface, union or enum: written as a `ref`.
    Ref(String),
    /// A name the schema doesn't define.
    Unknown,
}

pub(crate) fn target(schema: &Schema, ty: &Type) -> Target {
    let name = ty.inner_named_type();
    match schema.types.get(name) {
        Some(ExtendedType::Scalar(_)) => Target::Scalar(name.to_string()),
        Some(_) => Target::Ref(name.to_string()),
        None => Target::Unknown,
    }
}

/// The schema's user types in definition order, by kind, without
/// introspection types.
pub(crate) struct SchemaTypes<'a> {
    pub inputs: Vec<(&'a str, &'a ExtendedType)>,
    pub objects: Vec<(&'a str, &'a ExtendedType)>,
    pub interfaces: Vec<(&'a str, &'a ExtendedType)>,
    pub unions: Vec<(&'a str, &'a ExtendedType)>,
    pub enums: Vec<(&'a str, &'a ExtendedType)>,
}

pub(crate) fn schema_types(schema: &Schema) -> SchemaTypes<'_> {
    let mut out = SchemaTypes {
        inputs: Vec::new(),
        objects: Vec::new(),
        interfaces: Vec::new(),
        unions: Vec::new(),
        enums: Vec::new(),
    };
    for (name, ty) in &schema.types {
        if name.starts_with("__") {
            continue;
        }
        let entry = (name.as_str(), ty);
        match ty {
            ExtendedType::InputObject(_) => out.inputs.push(entry),
            ExtendedType::Object(_) => out.objects.push(entry),
            ExtendedType::Interface(_) => out.interfaces.push(entry),
            ExtendedType::Union(_) => out.unions.push(entry),
            ExtendedType::Enum(_) => out.enums.push(entry),
            ExtendedType::Scalar(_) => {}
        }
    }
    out
}

/// The object types that implement an interface, in definition order.
pub(crate) fn implementations(schema: &Schema, interface: &str) -> Vec<String> {
    schema
        .types
        .iter()
        .filter_map(|(name, ty)| match ty {
            ExtendedType::Object(obj)
                if obj
                    .implements_interfaces
                    .iter()
                    .any(|i| i.name == interface) =>
            {
                Some(name.to_string())
            }
            _ => None,
        })
        .collect()
}

/// The member types of a union, in declaration order.
pub(crate) fn union_members(ty: &ExtendedType) -> Vec<String> {
    match ty {
        ExtendedType::Union(u) => u.members.iter().map(|m| m.name.to_string()).collect(),
        _ => Vec::new(),
    }
}

/// The kind of an object-like type, for [`CurrentObject`].
pub(crate) fn object_kind(ty: &ExtendedType) -> ObjectKind {
    match ty {
        ExtendedType::InputObject(_) => ObjectKind::InputObject,
        ExtendedType::Interface(_) => ObjectKind::Interface,
        _ => ObjectKind::Object,
    }
}

pub(crate) fn is_root(schema: &Schema, name: &str) -> bool {
    let def = &schema.schema_definition;
    [&def.query, &def.mutation, &def.subscription]
        .into_iter()
        .flatten()
        .any(|root| root.name == name)
}

pub(crate) fn root_names(schema: &Schema) -> crate::RootMetadata {
    let def = &schema.schema_definition;
    let name =
        |n: &Option<apollo_compiler::schema::ComponentName>| n.as_ref().map(|n| n.name.to_string());
    crate::RootMetadata {
        mutation: name(&def.mutation),
        query: name(&def.query),
        subscription: name(&def.subscription),
        extra: Default::default(),
    }
}
