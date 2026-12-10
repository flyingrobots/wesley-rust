//! This module owns the comparison of two generated Rust sources: the
//! built-in emitter's and `wesley-rust`'s. It reports how they relate and
//! accepts only the differences the README names under "Parity with
//! Wesley's built-in emitters".
//!
//! Both sources are parsed and printed again by one printer, so that layout,
//! trailing commas and optional braces cannot differ. Comment lines are not
//! syntax, so they are compared on their own.

use std::collections::BTreeMap;
use std::fmt;

use proc_macro2::{Group, Ident, TokenStream, TokenTree};
use syn::visit_mut::{self, VisitMut};

/// How `wesley-rust` output relates to the built-in emitter's output.
#[derive(Debug, PartialEq, Eq)]
pub enum Parity {
    /// The two sources are the same bytes.
    Bytes,
    /// The two sources are the same Rust syntax, laid out differently.
    Layout,
    /// The sources differ only by accepted rules and by consistent renames
    /// of names the sources declare.
    Accepted {
        /// Names of the accepted rules that applied, in the order tried.
        rules: Vec<&'static str>,
        /// Built-in name and `wesley-rust` name, sorted by built-in name.
        renames: Vec<(String, String)>,
    },
    /// The sources differ in a way no accepted rule explains.
    Different(String),
}

impl fmt::Display for Parity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bytes => formatter.write_str("identical bytes"),
            Self::Layout => formatter.write_str("same syntax, different layout"),
            Self::Accepted { rules, renames } => {
                let mut parts = Vec::new();
                if !rules.is_empty() {
                    parts.push(rules.join(", "));
                }
                if !renames.is_empty() {
                    let renames = renames
                        .iter()
                        .map(|(builtin, external)| format!("{builtin} -> {external}"))
                        .collect::<Vec<_>>();
                    parts.push(format!("renamed {}", renames.join(", ")));
                }
                write!(formatter, "accepted: {}", parts.join("; "))
            }
            Self::Different(reason) => write!(formatter, "DIFFERENT: {reason}"),
        }
    }
}

/// Compare the built-in emitter's source with `wesley-rust`'s for one input.
///
/// `inherited` holds renames already accepted for a source this one refers
/// to: codecs name the types their models declare. They are applied, and
/// are not repeated in the result.
pub fn compare(builtin: &str, external: &str, inherited: &[(String, String)]) -> Parity {
    if builtin == external {
        return Parity::Bytes;
    }
    explain(builtin, external, inherited).unwrap_or_else(Parity::Different)
}

/// An accepted rewrite of built-in output. It returns whether it changed
/// anything.
type Rule = fn(&mut syn::File) -> bool;

/// The accepted rewrites, in the order they are tried. Each is described in
/// the README.
const RULES: [(&str, Rule); 3] = [
    ("direct-encoder", direct_encoder),
    ("float-boundary", float_boundary),
    ("scalar-codec-names", scalar_codec_names),
];

/// The name the report gives to renames a source did not declare but uses:
/// a codec's uses of the names its models renamed.
const MODEL_RENAMES: &str = "model-renames";

/// Codec functions for custom scalars that the generated source calls but
/// does not declare, so no declaration pairs the old name with the new one.
const SCALAR_CODEC_NAMES: [(&str, &str); 2] =
    [("enc_u_u_i_d", "enc_uuid"), ("dec_u_u_i_d", "dec_uuid")];

fn explain(
    builtin: &str,
    external: &str,
    inherited: &[(String, String)],
) -> Result<Parity, String> {
    let (builtin_comments, external_comments) = (comment_lines(builtin), comment_lines(external));
    if builtin_comments != external_comments {
        return Err(format!(
            "comment lines differ: built-in {builtin_comments:?}, wesley-rust {external_comments:?}"
        ));
    }
    let mut builtin = parse("built-in", builtin)?;
    let external = parse("wesley-rust", external)?;
    let expected = prettyplease::unparse(&external);
    if prettyplease::unparse(&builtin) == expected {
        return Ok(Parity::Layout);
    }
    let mut rules: Vec<&'static str> = RULES
        .into_iter()
        .filter_map(|(name, rule)| rule(&mut builtin).then_some(name))
        .collect();
    let declared = renames(&declared_names(&builtin), &declared_names(&external))?;
    let mut names = declared.clone();
    let mut models = BTreeMap::new();
    for (from, to) in inherited {
        let earlier = names.entry(from.clone()).or_insert_with(|| to.clone());
        if earlier != to {
            return Err(format!(
                "`{from}` is renamed inconsistently: `{earlier}` and `{to}`"
            ));
        }
        if !declared.contains_key(from) {
            models.insert(from.clone(), to.clone());
        }
    }
    // The result does not repeat inherited renames, so it says when they
    // applied: an accepted result always names what explains it.
    let mut model_renames = Rename::new(&models);
    model_renames.visit_file_mut(&mut builtin.clone());
    if model_renames.changed {
        rules.push(MODEL_RENAMES);
    }
    Rename::new(&names).visit_file_mut(&mut builtin);
    let actual = prettyplease::unparse(&builtin);
    if actual != expected {
        return Err(sources_differ(&actual, &expected));
    }
    Ok(Parity::Accepted {
        rules,
        renames: declared.into_iter().collect(),
    })
}

/// Ordinary comments are not syntax, so they are compared as lines.
fn comment_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("//") && !line.starts_with("///") && !line.starts_with("//!")
        })
        .collect()
}

fn parse(emitter: &str, source: &str) -> Result<syn::File, String> {
    syn::parse_file(source).map_err(|error| format!("{emitter} output does not parse: {error}"))
}

fn sources_differ(builtin: &str, external: &str) -> String {
    let mut builtin_lines = builtin.lines();
    let mut external_lines = external.lines();
    let mut number = 1_usize;
    loop {
        let (builtin_line, external_line) = (builtin_lines.next(), external_lines.next());
        if builtin_line != external_line || builtin_line.is_none() {
            return format!(
                "sources differ at line {number} after accepted rewrites: built-in `{}`, wesley-rust `{}`",
                builtin_line.unwrap_or("<end>").trim(),
                external_line.unwrap_or("<end>").trim()
            );
        }
        number += 1;
    }
}

/// `|writer, x| encode(writer, x)` becomes `encode`.
fn direct_encoder(file: &mut syn::File) -> bool {
    struct DirectEncoder(bool);

    impl VisitMut for DirectEncoder {
        fn visit_expr_mut(&mut self, expression: &mut syn::Expr) {
            visit_mut::visit_expr_mut(self, expression);
            if let Some(encoder) = forwarded_encoder(expression) {
                *expression = syn::Expr::Path(encoder);
                self.0 = true;
            }
        }
    }

    let mut rule = DirectEncoder(false);
    rule.visit_file_mut(file);
    rule.0
}

/// The function a closure forwards `writer` and `x` to, unchanged.
fn forwarded_encoder(expression: &syn::Expr) -> Option<syn::ExprPath> {
    let syn::Expr::Closure(closure) = expression else {
        return None;
    };
    let syn::Expr::Call(call) = &*closure.body else {
        return None;
    };
    let syn::Expr::Path(encoder) = &*call.func else {
        return None;
    };
    encoder.path.get_ident()?;
    let parameters = closure
        .inputs
        .iter()
        .map(|parameter| match parameter {
            syn::Pat::Ident(parameter)
                if parameter.by_ref.is_none()
                    && parameter.mutability.is_none()
                    && parameter.subpat.is_none() =>
            {
                Some(parameter.ident.to_string())
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let arguments = call
        .args
        .iter()
        .map(|argument| match argument {
            syn::Expr::Path(argument) => argument.path.get_ident().map(Ident::to_string),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let plain = closure.attrs.is_empty()
        && closure.capture.is_none()
        && matches!(closure.output, syn::ReturnType::Default);
    (plain && parameters == ["writer", "x"] && arguments == parameters).then(|| encoder.clone())
}

/// A call `write_f32_le(value)` becomes `write_f32_le(value as f32)`, and a
/// call `read_f32_le()` becomes `read_f32_le().map(f64::from)`. Declarations
/// of those methods are not calls, so they stay as they are.
fn float_boundary(file: &mut syn::File) -> bool {
    struct FloatBoundary(bool);

    impl VisitMut for FloatBoundary {
        fn visit_expr_mut(&mut self, expression: &mut syn::Expr) {
            visit_mut::visit_expr_mut(self, expression);
            let syn::Expr::MethodCall(call) = expression else {
                return;
            };
            if call.method == "write_f32_le" && call.args.len() == 1 {
                let value = &call.args[0];
                if !matches!(value, syn::Expr::Cast(_)) {
                    call.args[0] = syn::parse_quote!(#value as f32);
                    self.0 = true;
                }
            } else if call.method == "read_f32_le" && call.args.is_empty() {
                *expression = syn::parse_quote!(#call.map(f64::from));
                self.0 = true;
            }
        }
    }

    let mut rule = FloatBoundary(false);
    rule.visit_file_mut(file);
    rule.0
}

/// A custom scalar's codec functions take the new spelling of its name.
fn scalar_codec_names(file: &mut syn::File) -> bool {
    let names = SCALAR_CODEC_NAMES
        .into_iter()
        .map(|(from, to)| (from.to_owned(), to.to_owned()))
        .collect();
    let mut rename = Rename::new(&names);
    rename.visit_file_mut(file);
    rename.changed
}

/// Names a source declares, in declaration order: the only names a rename
/// may change.
fn declared_names(file: &syn::File) -> Vec<String> {
    let mut names = Vec::new();
    declare_items(&file.items, &mut names);
    names
}

fn declare_items(items: &[syn::Item], names: &mut Vec<String>) {
    for item in items {
        match item {
            syn::Item::Struct(item) => {
                names.push(item.ident.to_string());
                declare_fields(&item.fields, names);
            }
            syn::Item::Enum(item) => {
                names.push(item.ident.to_string());
                for variant in &item.variants {
                    names.push(variant.ident.to_string());
                    declare_fields(&variant.fields, names);
                }
            }
            syn::Item::Type(item) => names.push(item.ident.to_string()),
            syn::Item::Fn(item) => names.push(item.sig.ident.to_string()),
            syn::Item::Const(item) => names.push(item.ident.to_string()),
            syn::Item::Impl(item) => {
                for member in &item.items {
                    match member {
                        syn::ImplItem::Fn(member) => names.push(member.sig.ident.to_string()),
                        syn::ImplItem::Const(member) => names.push(member.ident.to_string()),
                        _ => {}
                    }
                }
            }
            syn::Item::Mod(item) => {
                if let Some((_, items)) = &item.content {
                    declare_items(items, names);
                }
            }
            _ => {}
        }
    }
}

fn declare_fields(fields: &syn::Fields, names: &mut Vec<String>) {
    names.extend(
        fields
            .iter()
            .filter_map(|field| field.ident.as_ref().map(Ident::to_string)),
    );
}

/// The renames that pair the two sources' declarations in order: each
/// built-in name has one new name, and no two built-in names share one.
/// Sources that declare a different number of names get no renames, and the
/// comparison of their printed forms then reports the difference.
fn renames(builtin: &[String], external: &[String]) -> Result<BTreeMap<String, String>, String> {
    if builtin.len() != external.len() {
        return Ok(BTreeMap::new());
    }
    let mut forward = BTreeMap::<&str, &str>::new();
    let mut backward = BTreeMap::<&str, &str>::new();
    for (from, to) in builtin.iter().zip(external) {
        let earlier = *forward.entry(from).or_insert(to);
        if earlier != to {
            return Err(format!(
                "`{from}` is renamed inconsistently: `{earlier}` and `{to}`"
            ));
        }
        let earlier = *backward.entry(to).or_insert(from);
        if earlier != from {
            return Err(format!(
                "`{to}` merges two built-in names: `{earlier}` and `{from}`"
            ));
        }
    }
    Ok(forward
        .into_iter()
        .filter(|(from, to)| from != to)
        .map(|(from, to)| (from.to_owned(), to.to_owned()))
        .collect())
}

/// Renames every use of a declared name, and its mentions in doc comments.
struct Rename<'names> {
    names: &'names BTreeMap<String, String>,
    changed: bool,
}

impl<'names> Rename<'names> {
    fn new(names: &'names BTreeMap<String, String>) -> Self {
        Self {
            names,
            changed: false,
        }
    }
}

impl Rename<'_> {
    fn tokens(&mut self, stream: TokenStream) -> TokenStream {
        stream
            .into_iter()
            .map(|tree| match tree {
                TokenTree::Group(group) => {
                    let mut renamed = Group::new(group.delimiter(), self.tokens(group.stream()));
                    renamed.set_span(group.span());
                    TokenTree::Group(renamed)
                }
                TokenTree::Ident(mut ident) => {
                    self.ident(&mut ident);
                    TokenTree::Ident(ident)
                }
                other => other,
            })
            .collect()
    }

    fn ident(&mut self, ident: &mut Ident) {
        if let Some(name) = self.names.get(&ident.to_string()) {
            self.changed = true;
            *ident = match name.strip_prefix("r#") {
                Some(raw) => Ident::new_raw(raw, ident.span()),
                None => Ident::new(name, ident.span()),
            };
        }
    }

    /// Apply the renames to each identifier-shaped word of `text`.
    fn words(&mut self, text: &str) -> String {
        let is_word = |character: char| character.is_ascii_alphanumeric() || character == '_';
        let mut renamed = String::with_capacity(text.len());
        let mut rest = text;
        while !rest.is_empty() {
            let word = rest
                .find(|character| !is_word(character))
                .unwrap_or(rest.len());
            let (head, tail) = rest.split_at(word);
            match self.names.get(head) {
                Some(name) => {
                    self.changed = true;
                    renamed.push_str(name);
                }
                None => renamed.push_str(head),
            }
            let gap = tail.find(is_word).unwrap_or(tail.len());
            let (head, tail) = tail.split_at(gap);
            renamed.push_str(head);
            rest = tail;
        }
        renamed
    }
}

impl VisitMut for Rename<'_> {
    fn visit_ident_mut(&mut self, ident: &mut Ident) {
        self.ident(ident);
    }

    fn visit_macro_mut(&mut self, invocation: &mut syn::Macro) {
        invocation.tokens = self.tokens(std::mem::take(&mut invocation.tokens));
    }

    fn visit_attribute_mut(&mut self, attribute: &mut syn::Attribute) {
        if !attribute.path().is_ident("doc") {
            return;
        }
        if let syn::Meta::NameValue(syn::MetaNameValue {
            value:
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(text),
                    ..
                }),
            ..
        }) = &mut attribute.meta
        {
            *text = syn::LitStr::new(&self.words(&text.value()), text.span());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{compare, Parity};

    const HEADER: &str = "// @generated by Wesley. Do not edit.\n";

    fn source(body: &str) -> String {
        format!("{HEADER}{body}")
    }

    fn accepted(rules: &[&'static str], renames: &[(&str, &str)]) -> Parity {
        Parity::Accepted {
            rules: rules.to_vec(),
            renames: renames
                .iter()
                .map(|(builtin, external)| ((*builtin).to_owned(), (*external).to_owned()))
                .collect(),
        }
    }

    fn assert_different(parity: &Parity, reason: &str) {
        assert!(
            matches!(parity, Parity::Different(actual) if actual.contains(reason)),
            "expected a difference mentioning {reason:?}, got {parity:?}"
        );
    }

    #[test]
    fn equal_sources_are_identical_bytes() {
        let model = source("pub struct User { pub id: String }\n");

        assert_eq!(compare(&model, &model, &[]), Parity::Bytes);
    }

    #[test]
    fn blank_lines_and_indentation_are_layout() {
        let builtin = source("pub struct User {\npub id: String,\n}\n\n\npub struct Post {}\n");
        let external = source("pub struct User {\n    pub id: String,\n}\npub struct Post {}\n");

        assert_eq!(compare(&builtin, &external, &[]), Parity::Layout);
    }

    #[test]
    fn a_different_header_comment_is_a_difference() {
        let builtin = source("pub struct User {}\n");
        let external = "// @generated by something else.\npub struct User {}\n";

        assert_different(&compare(&builtin, external, &[]), "comment");
    }

    #[test]
    fn a_changed_field_type_is_a_difference() {
        let builtin = source("pub struct User { pub age: i32 }\n");
        let external = source("pub struct User { pub age: i64 }\n");

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn a_changed_wire_name_is_a_difference() {
        let builtin =
            source("pub struct User { #[serde(rename = \"userID\")] pub user_id: String }\n");
        let external =
            source("pub struct User { #[serde(rename = \"userId\")] pub user_id: String }\n");

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn a_missing_item_is_a_difference() {
        let builtin = source("pub struct User {}\npub struct Post {}\n");
        let external = source("pub struct User {}\n");

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn passing_the_encoder_directly_is_accepted() {
        let builtin = source(
            "fn enc_user(writer: &mut Writer, value: &User) { writer.write_option(&value.at, |writer, x| enc_date(writer, x)); }\n",
        );
        let external = source(
            "fn enc_user(writer: &mut Writer, value: &User) { writer.write_option(&value.at, enc_date); }\n",
        );

        assert_eq!(
            compare(&builtin, &external, &[]),
            accepted(&["direct-encoder"], &[])
        );
    }

    #[test]
    fn a_closure_that_does_not_only_forward_is_a_difference() {
        let builtin = source(
            "fn enc_user(writer: &mut Writer, value: &User) { writer.write_option(&value.at, |writer, x| enc_date(writer, &x.inner)); }\n",
        );
        let external = source(
            "fn enc_user(writer: &mut Writer, value: &User) { writer.write_option(&value.at, enc_date); }\n",
        );

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn converting_a_float_at_the_codec_boundary_is_accepted() {
        let builtin = source(
            "fn enc_point(writer: &mut Writer, value: &Point) { writer.write_f32_le(value.x); writer.write_option(&value.y, |writer, x| writer.write_f32_le(*x)); }\n\
             fn dec_point(reader: &mut Reader) -> Result<Point, CodecError> { Ok(Point { x: reader.read_f32_le()?, y: reader.read_option(|reader| reader.read_f32_le())? }) }\n",
        );
        let external = source(
            "fn enc_point(writer: &mut Writer, value: &Point) { writer.write_f32_le(value.x as f32); writer.write_option(&value.y, |writer, x| writer.write_f32_le(*x as f32)); }\n\
             fn dec_point(reader: &mut Reader) -> Result<Point, CodecError> { Ok(Point { x: reader.read_f32_le().map(f64::from)?, y: reader.read_option(|reader| reader.read_f32_le().map(f64::from))? }) }\n",
        );

        assert_eq!(
            compare(&builtin, &external, &[]),
            accepted(&["float-boundary"], &[])
        );
    }

    #[test]
    fn a_declared_float_writer_is_left_alone() {
        let builtin = source(
            "pub trait Sink { fn write_f32_le(&mut self, value: f32); }\n\
             fn enc_point(writer: &mut Writer, value: &Point) { writer.write_f32_le(value.x); }\n",
        );
        let external = source(
            "pub trait Sink { fn write_f32_le(&mut self, value: f32); }\n\
             fn enc_point(writer: &mut Writer, value: &Point) { writer.write_f32_le(value.x as f32); }\n",
        );

        assert_eq!(
            compare(&builtin, &external, &[]),
            accepted(&["float-boundary"], &[])
        );
    }

    #[test]
    fn a_float_written_at_another_width_is_a_difference() {
        let builtin = source(
            "fn enc_point(writer: &mut Writer, value: &Point) { writer.write_f32_le(value.x); }\n",
        );
        let external = source(
            "fn enc_point(writer: &mut Writer, value: &Point) { writer.write_f64_le(value.x); }\n",
        );

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn a_float_decoded_without_the_conversion_is_a_difference() {
        let builtin = source(
            "fn dec_point(reader: &mut Reader) -> Result<Point, CodecError> { Ok(Point { x: reader.read_f32_le()?, y: reader.read_f32_le()? }) }\n",
        );
        let external = source(
            "fn dec_point(reader: &mut Reader) -> Result<Point, CodecError> { Ok(Point { x: reader.read_f32_le().map(f64::from)?, y: reader.read_f32_le()? }) }\n",
        );

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn a_consistent_rename_of_a_declared_name_is_accepted_and_listed() {
        let builtin = source(
            "/// Decode a `QuerycliRequest`.\npub struct QuerycliRequest {}\nfn dec_user_i_d(reader: &mut Reader) -> QuerycliRequest { dec_user_i_d(reader) }\n",
        );
        let external = source(
            "/// Decode a `QueryCliRequest`.\npub struct QueryCliRequest {}\nfn dec_user_id(reader: &mut Reader) -> QueryCliRequest { dec_user_id(reader) }\n",
        );

        assert_eq!(
            compare(&builtin, &external, &[]),
            accepted(
                &[],
                &[
                    ("QuerycliRequest", "QueryCliRequest"),
                    ("dec_user_i_d", "dec_user_id")
                ]
            )
        );
    }

    #[test]
    fn a_custom_scalar_codec_takes_the_new_spelling() {
        let builtin = source(
            "fn dec_user(reader: &mut Reader) -> Result<User, CodecError> { Ok(User { id: dec_u_u_i_d(reader)? }) }\n\
             fn enc_user(writer: &mut Writer, value: &User) { enc_u_u_i_d(writer, &value.id); }\n",
        );
        let external = source(
            "fn dec_user(reader: &mut Reader) -> Result<User, CodecError> { Ok(User { id: dec_uuid(reader)? }) }\n\
             fn enc_user(writer: &mut Writer, value: &User) { enc_uuid(writer, &value.id); }\n",
        );

        assert_eq!(
            compare(&builtin, &external, &[]),
            accepted(&["scalar-codec-names"], &[])
        );
    }

    #[test]
    fn codecs_follow_the_renames_of_their_models() {
        let builtin = source(
            "/// Encode a `QuerycliRequest`.\npub fn encode_querycli_request(value: &QuerycliRequest) -> Vec<u8> { Vec::new() }\n",
        );
        let external = source(
            "/// Encode a `QueryCliRequest`.\npub fn encode_query_cli_request(value: &QueryCliRequest) -> Vec<u8> { Vec::new() }\n",
        );
        let models = [("QuerycliRequest".to_owned(), "QueryCliRequest".to_owned())];

        assert_eq!(
            compare(&builtin, &external, &models),
            accepted(
                &["model-renames"],
                &[("encode_querycli_request", "encode_query_cli_request")]
            )
        );
    }

    #[test]
    fn a_codec_that_differs_only_by_its_models_renames_names_that() {
        let builtin =
            source("pub fn encode_request(value: &QuerycliRequest) -> Vec<u8> { Vec::new() }\n");
        let external =
            source("pub fn encode_request(value: &QueryCliRequest) -> Vec<u8> { Vec::new() }\n");
        let models = [("QuerycliRequest".to_owned(), "QueryCliRequest".to_owned())];

        assert_eq!(
            compare(&builtin, &external, &models),
            accepted(&["model-renames"], &[])
        );
    }

    #[test]
    fn a_model_rename_the_codec_does_not_use_is_not_named() {
        let builtin = source(
            "fn enc_user(writer: &mut Writer, value: &User) { writer.write_option(&value.at, |writer, x| enc_date(writer, x)); }\n",
        );
        let external = source(
            "fn enc_user(writer: &mut Writer, value: &User) { writer.write_option(&value.at, enc_date); }\n",
        );
        let models = [("QuerycliRequest".to_owned(), "QueryCliRequest".to_owned())];

        assert_eq!(
            compare(&builtin, &external, &models),
            accepted(&["direct-encoder"], &[])
        );
    }

    #[test]
    fn a_custom_scalar_codec_named_only_in_a_doc_comment_is_named() {
        let builtin = source("/// Supply `enc_u_u_i_d` yourself.\npub struct User {}\n");
        let external = source("/// Supply `enc_uuid` yourself.\npub struct User {}\n");

        assert_eq!(
            compare(&builtin, &external, &[]),
            accepted(&["scalar-codec-names"], &[])
        );
    }

    #[test]
    fn a_type_renamed_without_its_model_is_a_difference() {
        let builtin =
            source("pub fn encode_request(value: &QuerycliRequest) -> Vec<u8> { Vec::new() }\n");
        let external =
            source("pub fn encode_request(value: &QueryCliRequest) -> Vec<u8> { Vec::new() }\n");

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn a_name_renamed_in_only_some_places_is_a_difference() {
        let builtin = source("pub struct Userid {}\nfn first() -> Userid { Userid {} }\n");
        let external = source("pub struct UserId {}\nfn first() -> Userid { UserId {} }\n");

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn one_name_renamed_two_ways_is_a_difference() {
        let builtin =
            source("pub struct First { pub id_x: i32 }\npub struct Second { pub id_x: i32 }\n");
        let external =
            source("pub struct First { pub idx: i32 }\npub struct Second { pub id_x_2: i32 }\n");

        assert_different(&compare(&builtin, &external, &[]), "inconsistently");
    }

    #[test]
    fn two_names_merged_into_one_is_a_difference() {
        let builtin = source("pub struct Foo_bar {}\npub struct FooBar {}\n");
        let external = source("pub struct FooBar {}\npub struct FooBar {}\n");

        assert_different(&compare(&builtin, &external, &[]), "merges");
    }

    #[test]
    fn a_rename_of_a_name_the_source_does_not_declare_is_a_difference() {
        let builtin = source("pub struct User { pub tags: Vec<String> }\n");
        let external = source("pub struct User { pub tags: Option<String> }\n");

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn a_doc_comment_that_changes_beyond_a_rename_is_a_difference() {
        let builtin = source("/// Encode a `Userid` into bytes.\npub struct Userid {}\n");
        let external = source("/// Encode a `UserId` into text.\npub struct UserId {}\n");

        assert_different(&compare(&builtin, &external, &[]), "sources differ");
    }

    #[test]
    fn source_that_is_not_rust_is_a_difference() {
        let builtin = source("pub struct User {}\n");
        let external = source("pub struct User {\n");

        assert_different(&compare(&builtin, &external, &[]), "does not parse");
    }

    #[test]
    fn parity_is_printed_for_the_report() {
        assert_eq!(Parity::Bytes.to_string(), "identical bytes");
        assert_eq!(Parity::Layout.to_string(), "same syntax, different layout");
        assert_eq!(
            accepted(&["direct-encoder", "float-boundary"], &[("a_b", "ab")]).to_string(),
            "accepted: direct-encoder, float-boundary; renamed a_b -> ab"
        );
    }
}
