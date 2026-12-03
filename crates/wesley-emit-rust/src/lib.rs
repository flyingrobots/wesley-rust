#![deny(warnings)]
#![deny(missing_docs)]

//! AST-based Rust model emitter for Wesley L1 IR.

use std::collections::BTreeSet;

use names::Names;
use wesley_core::{OperationArgument, OperationType, SchemaOperation};
use wesley_ir::{TypeDefinition, TypeKind, TypeReference, WesleyIR};
use wesley_rust_syntax::naming::{
    field_name as rust_field_name, snake_case as to_snake_case, type_name as rust_type_name,
    variant_name as rust_variant_name,
};

mod le_binary;
mod names;
mod printer;
mod recursion;
pub use le_binary::{
    emit_le_binary_rust, DEFAULT_CODEC_IMPORT as LE_BINARY_RUST_DEFAULT_CODEC_IMPORT,
    LE_BINARY_GENERATOR_NAME as LE_BINARY_RUST_GENERATOR_NAME,
};
use printer::print_file;

/// Stable generator identifier recorded in native emit metadata.
pub const GENERATOR_NAME: &str = "wesley-emit-rust";

/// Version of the Rust emitter crate recorded in native emit metadata.
pub const GENERATOR_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Emits Rust model declarations for a Wesley L1 IR document.
pub fn emit_rust(ir: &WesleyIR) -> String {
    let file = RustFile::from_ir(ir);

    print_file(&file)
}

/// Emits Rust model and operation binding declarations for a Wesley L1 IR document.
pub fn emit_rust_with_operations(ir: &WesleyIR, operations: &[SchemaOperation]) -> String {
    let file = RustFile::from_ir_and_operations(ir, operations);

    print_file(&file)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustFile {
    items: Vec<RustItem>,
}

impl RustFile {
    fn from_ir(ir: &WesleyIR) -> Self {
        Self::from_ir_and_operations(ir, &[])
    }

    fn from_ir_and_operations(ir: &WesleyIR, operations: &[SchemaOperation]) -> Self {
        let boxed = recursion::boxed_edges(ir);
        let hidden_roots = binding_only_roots(ir, operations);
        let names = Names::new(ir, operations, &hidden_roots);
        let mut items = Vec::new();

        for type_def in &ir.types {
            if hidden_roots.contains(type_def.name.as_str()) {
                continue;
            }

            match type_def.kind {
                TypeKind::Scalar if is_builtin_scalar(&type_def.name) => {}
                TypeKind::Scalar => items.push(RustItem::TypeAlias(RustTypeAlias {
                    name: names.type_name(&type_def.name),
                    target: RustType::String,
                })),
                TypeKind::Object | TypeKind::Interface | TypeKind::InputObject => {
                    items.push(RustItem::Struct(struct_from_type(type_def, &boxed, &names)));
                }
                TypeKind::Enum => items.push(RustItem::Enum(enum_from_type(type_def, &names))),
                TypeKind::Union => {
                    items.push(RustItem::Enum(union_enum_from_type(
                        type_def, &boxed, &names,
                    )));
                }
            }
        }

        items.extend(operations.iter().map(|operation| {
            RustItem::Operation(operation_binding_from_schema(operation, &names))
        }));

        Self { items }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RustItem {
    TypeAlias(RustTypeAlias),
    Struct(RustStruct),
    Enum(RustEnum),
    Operation(RustOperationBinding),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustTypeAlias {
    name: String,
    target: RustType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustStruct {
    name: String,
    fields: Vec<RustField>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustField {
    source_name: String,
    rust_name: String,
    ty: RustType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustEnum {
    name: String,
    derive_eq: bool,
    variants: Vec<RustVariant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustOperationBinding {
    operation_type: &'static str,
    field_name: String,
    request: RustStruct,
    response_alias: RustTypeAlias,
    directives_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustVariant {
    source_name: String,
    rust_name: String,
    payload: Option<RustType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RustType {
    String,
    I32,
    F64,
    Bool,
    Named(String),
    Vec(Box<RustType>),
    Option(Box<RustType>),
    Box(Box<RustType>),
}

// Keep root types referenced by generated data or operation bindings. A root
// retained as data can itself reference other root types.
fn binding_only_roots<'a>(
    ir: &'a WesleyIR,
    operations: &'a [SchemaOperation],
) -> BTreeSet<&'a str> {
    let mut roots: BTreeSet<_> = operations
        .iter()
        .map(|operation| operation.root_type_name.as_str())
        .collect();
    let mut references = Vec::new();
    for model in &ir.types {
        if !roots.contains(model.name.as_str()) {
            references.extend(referenced_models(model));
        }
    }
    for operation in operations {
        references.push(operation.result_type.base.as_str());
        references.extend(
            operation
                .arguments
                .iter()
                .map(|arg| arg.r#type.base.as_str()),
        );
    }

    while let Some(name) = references.pop() {
        if roots.remove(name) {
            if let Some(model) = ir.types.iter().find(|model| model.name == name) {
                references.extend(referenced_models(model));
            }
        }
    }
    roots
}

fn referenced_models(model: &TypeDefinition) -> impl Iterator<Item = &str> {
    model
        .fields
        .iter()
        .map(|field| field.r#type.base.as_str())
        .chain(model.union_members.iter().map(String::as_str))
}

fn struct_from_type(
    type_def: &TypeDefinition,
    boxed: &BTreeSet<(String, String)>,
    names: &Names,
) -> RustStruct {
    let name = names.type_name(&type_def.name);
    RustStruct {
        fields: type_def
            .fields
            .iter()
            .map(|field| {
                let is_cycle_edge = boxed.contains(&(type_def.name.clone(), field.name.clone()));
                let ty = rust_type_from_reference(&field.r#type, names);
                RustField {
                    source_name: field.name.clone(),
                    rust_name: names.field_name(&name, &field.name),
                    ty: if is_cycle_edge { box_named(ty) } else { ty },
                }
            })
            .collect(),
        name,
    }
}

/// Puts the named type inside `ty` behind a `Box`: `Node` becomes `Box<Node>`
/// and `Option<Node>` becomes `Option<Box<Node>>`. Only by-value references
/// are cycle edges (see [`recursion`]), so a `Vec` never reaches here.
fn box_named(ty: RustType) -> RustType {
    match ty {
        RustType::Named(_) => RustType::Box(Box::new(ty)),
        RustType::Option(inner) => RustType::Option(Box::new(box_named(*inner))),
        other => other,
    }
}

fn enum_from_type(type_def: &TypeDefinition, names: &Names) -> RustEnum {
    let name = names.type_name(&type_def.name);
    RustEnum {
        derive_eq: true,
        variants: type_def
            .enum_values
            .iter()
            .map(|value| RustVariant {
                source_name: value.clone(),
                rust_name: names.variant_name(&name, value),
                payload: None,
            })
            .collect(),
        name,
    }
}

fn union_enum_from_type(
    type_def: &TypeDefinition,
    boxed: &BTreeSet<(String, String)>,
    names: &Names,
) -> RustEnum {
    let name = names.type_name(&type_def.name);
    RustEnum {
        derive_eq: false,
        variants: type_def
            .union_members
            .iter()
            .map(|member| {
                let payload = RustType::Named(names.type_name(member));
                let is_cycle_edge = boxed.contains(&(type_def.name.clone(), member.clone()));
                RustVariant {
                    source_name: member.clone(),
                    rust_name: names.variant_name(&name, member),
                    payload: Some(if is_cycle_edge {
                        box_named(payload)
                    } else {
                        payload
                    }),
                }
            })
            .collect(),
        name,
    }
}

fn operation_binding_from_schema(
    operation: &SchemaOperation,
    names: &Names,
) -> RustOperationBinding {
    let scope = operation_scope_name(operation.operation_type);
    let request_type_name = names.request_name(scope, &operation.field_name);
    let response_type_name = names.response_name(scope, &operation.field_name);

    RustOperationBinding {
        operation_type: operation_type_literal(operation.operation_type),
        field_name: operation.field_name.clone(),
        request: RustStruct {
            fields: operation
                .arguments
                .iter()
                .map(|argument| field_from_operation_argument(argument, &request_type_name, names))
                .collect(),
            name: request_type_name,
        },
        response_alias: RustTypeAlias {
            name: response_type_name,
            target: rust_type_from_reference(&operation.result_type, names),
        },
        directives_json: serde_json::Value::Object(
            operation.directives.clone().into_iter().collect(),
        )
        .to_string(),
    }
}

fn field_from_operation_argument(
    argument: &OperationArgument,
    request_type_name: &str,
    names: &Names,
) -> RustField {
    let mut ty = rust_type_from_reference(&argument.r#type, names);
    if argument.default_value.is_some() && !matches!(ty, RustType::Option(_)) {
        ty = RustType::Option(Box::new(ty));
    }

    RustField {
        source_name: argument.name.clone(),
        rust_name: names.field_name(request_type_name, &argument.name),
        ty,
    }
}

fn rust_type_from_reference(type_ref: &TypeReference, names: &Names) -> RustType {
    let base = match type_ref.base.as_str() {
        "ID" | "String" => RustType::String,
        "Int" => RustType::I32,
        "Float" => RustType::F64,
        "Boolean" => RustType::Bool,
        name => RustType::Named(names.type_name(name)),
    };

    if !type_ref.list_wrappers.is_empty() {
        let mut ty = if type_ref.leaf_nullable.unwrap_or(true) {
            RustType::Option(Box::new(base))
        } else {
            base
        };

        for wrapper in type_ref.list_wrappers.iter().rev() {
            ty = RustType::Vec(Box::new(ty));
            if wrapper.nullable {
                ty = RustType::Option(Box::new(ty));
            }
        }

        return ty;
    }

    let mut ty = if type_ref.is_list {
        let item = match type_ref.list_item_nullable {
            Some(true) | None => RustType::Option(Box::new(base)),
            Some(false) => base,
        };
        RustType::Vec(Box::new(item))
    } else {
        base
    };

    if type_ref.nullable {
        ty = RustType::Option(Box::new(ty));
    }

    ty
}

fn operation_type_literal(operation_type: OperationType) -> &'static str {
    match operation_type {
        OperationType::Query => "QUERY",
        OperationType::Mutation => "MUTATION",
        OperationType::Subscription => "SUBSCRIPTION",
    }
}

fn is_builtin_scalar(name: &str) -> bool {
    matches!(name, "ID" | "String" | "Int" | "Float" | "Boolean")
}

fn operation_scope_name(operation_type: OperationType) -> &'static str {
    match operation_type {
        OperationType::Query => "Query",
        OperationType::Mutation => "Mutation",
        OperationType::Subscription => "Subscription",
    }
}

#[cfg(test)]
mod tests;
