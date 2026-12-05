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
}

impl ObjectKind {
    /// The graphql-js class tag the TypeScript library reports as
    /// `currentObject.type`: `GraphQLObjectType` or `GraphQLInputObjectType`.
    pub fn type_tag(self) -> &'static str {
        match self {
            Self::Object => "GraphQLObjectType",
            Self::InputObject => "GraphQLInputObjectType",
        }
    }
}

/// The object or input object whose field (or field argument) is being
/// mapped (`JtdCurrentObject`).
#[derive(Clone, Copy, Debug)]
pub struct CurrentObject<'a> {
    /// Object or input object.
    pub kind: ObjectKind,
    /// The type's name.
    pub name: &'a str,
    /// The type's definition.
    pub definition: &'a ExtendedType,
    /// The whole schema, to look up other types.
    pub schema: &'a Schema,
}

/// Maps a custom scalar to a type keyword: called with the field (or
/// argument) name, its type with the outer non-null and list wrappers
/// removed, and the object that holds it. `None` leaves it `unknown`.
pub type CustomScalarResolver<'a, T> = dyn Fn(&str, &Type, &CurrentObject<'_>) -> Option<T> + 'a;

/// Runs on every field and argument definition after it is built: called
/// with the definition (which it may change in place), the field name, its
/// type with the outer non-null and list wrappers removed, the object that
/// holds it, and whether that type is a scalar. Returning `Some` replaces
/// the definition.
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

/// What a field's type maps to, before it is written in either form.
pub(crate) enum Target {
    /// A scalar, by name.
    Scalar(String),
    /// An object, input object or enum: written as a `ref`.
    Ref(String),
    /// Anything else: interfaces, unions, and a list's item type when it is
    /// non-null or another list (as in the TypeScript library).
    Unknown,
}

/// A field type taken apart the way the TypeScript `createType` does: one
/// outer non-null, then one list, then whatever is left.
pub(crate) struct Unwrapped {
    pub required: bool,
    pub is_list: bool,
    /// The type with the outer non-null and list wrappers removed.
    pub inner: Type,
    pub target: Target,
}

pub(crate) fn unwrap(schema: &Schema, ty: &Type) -> Unwrapped {
    let required = ty.is_non_null();
    let base = match ty {
        Type::NonNullNamed(n) => Type::Named(n.clone()),
        Type::NonNullList(i) => Type::List(i.clone()),
        other => other.clone(),
    };
    let (is_list, inner) = match base {
        Type::List(i) => (true, *i),
        b => (false, b),
    };
    let target = match &inner {
        Type::Named(n) => match schema.types.get(n) {
            Some(ExtendedType::Scalar(_)) => Target::Scalar(n.to_string()),
            Some(
                ExtendedType::Object(_) | ExtendedType::InputObject(_) | ExtendedType::Enum(_),
            ) => Target::Ref(n.to_string()),
            _ => Target::Unknown,
        },
        _ => Target::Unknown,
    };
    Unwrapped {
        required,
        is_list,
        inner,
        target,
    }
}

/// The schema's user types in the order the TypeScript library visits them
/// (definition order), split into input objects, objects and enums, without
/// introspection types.
pub(crate) struct SchemaTypes<'a> {
    pub inputs: Vec<(&'a str, &'a ExtendedType)>,
    pub objects: Vec<(&'a str, &'a ExtendedType)>,
    pub enums: Vec<(&'a str, &'a ExtendedType)>,
}

pub(crate) fn schema_types(schema: &Schema) -> SchemaTypes<'_> {
    let mut out = SchemaTypes {
        inputs: Vec::new(),
        objects: Vec::new(),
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
            ExtendedType::Enum(_) => out.enums.push(entry),
            _ => {}
        }
    }
    out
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
    crate::RootMetadata {
        mutation: def.mutation.as_ref().map(|n| n.name.to_string()),
        query: def.query.as_ref().map(|n| n.name.to_string()),
        extra: Default::default(),
    }
}
