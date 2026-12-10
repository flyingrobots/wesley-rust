//! This module owns the comparison of two generated Rust sources: the
//! built-in emitter's and `wesley-rust`'s. It reports how they relate and
//! accepts only the differences named in `docs/builtin-parity.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;

/// How `wesley-rust` output relates to the built-in emitter's output.
#[derive(Debug, PartialEq, Eq)]
pub enum Parity {
    /// The two sources are the same bytes.
    Bytes,
    /// The two sources are the same Rust tokens, laid out differently.
    Layout,
    /// The sources differ only by accepted rules and by consistent renames
    /// of names the built-in source declares.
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
            Self::Layout => formatter.write_str("same tokens, different layout"),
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
pub fn compare(builtin: &str, external: &str) -> Parity {
    if builtin == external {
        return Parity::Bytes;
    }
    explain(builtin, external).unwrap_or_else(Parity::Different)
}

/// One leaf of a token tree. Comparing these ignores layout and nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Ident(String),
    Literal(String),
    Punct(char),
    Open(Delimiter),
    Close(Delimiter),
}

impl fmt::Display for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ident(text) | Self::Literal(text) => formatter.write_str(text),
            Self::Punct(character) => write!(formatter, "{character}"),
            Self::Open(Delimiter::Parenthesis) => formatter.write_str("("),
            Self::Close(Delimiter::Parenthesis) => formatter.write_str(")"),
            Self::Open(Delimiter::Brace) => formatter.write_str("{"),
            Self::Close(Delimiter::Brace) => formatter.write_str("}"),
            Self::Open(Delimiter::Bracket) => formatter.write_str("["),
            Self::Close(Delimiter::Bracket) => formatter.write_str("]"),
            Self::Open(Delimiter::None) | Self::Close(Delimiter::None) => Ok(()),
        }
    }
}

type Rule = fn(&[Token]) -> Vec<Token>;

/// The accepted rewrites of built-in output, in the order they are tried.
/// Each is described in `docs/builtin-parity.md`.
const RULES: [(&str, Rule); 2] = [
    ("direct-encoder", direct_encoder),
    ("float-boundary", float_boundary),
];

fn explain(builtin: &str, external: &str) -> Result<Parity, String> {
    let (builtin_comments, external_comments) = (comment_lines(builtin), comment_lines(external));
    if builtin_comments != external_comments {
        return Err(format!(
            "comment lines differ: built-in {builtin_comments:?}, wesley-rust {external_comments:?}"
        ));
    }
    let builtin = parse("built-in", builtin)?;
    let external = parse("wesley-rust", external)?;
    let declared = declared_names(&builtin);
    let mut tokens = flatten(builtin.into_token_stream());
    let expected = flatten(external.into_token_stream());
    if tokens == expected {
        return Ok(Parity::Layout);
    }
    let mut rules = Vec::new();
    for (name, rule) in RULES {
        let rewritten = rule(&tokens);
        if rewritten != tokens {
            rules.push(name);
            tokens = rewritten;
        }
    }
    let renames = renames(&tokens, &expected, &declared)?;
    Ok(Parity::Accepted { rules, renames })
}

/// Ordinary comments are not tokens, so they are compared as lines.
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

fn flatten(stream: TokenStream) -> Vec<Token> {
    let mut tokens = Vec::new();
    flatten_into(stream, &mut tokens);
    tokens
}

fn flatten_into(stream: TokenStream, tokens: &mut Vec<Token>) {
    for tree in stream {
        match tree {
            TokenTree::Group(group) => {
                tokens.push(Token::Open(group.delimiter()));
                flatten_into(group.stream(), tokens);
                tokens.push(Token::Close(group.delimiter()));
            }
            TokenTree::Ident(ident) => tokens.push(Token::Ident(ident.to_string())),
            TokenTree::Punct(punct) => tokens.push(Token::Punct(punct.as_char())),
            TokenTree::Literal(literal) => tokens.push(Token::Literal(literal.to_string())),
        }
    }
}

/// Names the source itself declares: the only names a rename may change.
fn declared_names(file: &syn::File) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    declare_items(&file.items, &mut names);
    names
}

fn declare_items(items: &[syn::Item], names: &mut BTreeSet<String>) {
    for item in items {
        match item {
            syn::Item::Struct(item) => {
                names.insert(item.ident.to_string());
                declare_fields(&item.fields, names);
            }
            syn::Item::Enum(item) => {
                names.insert(item.ident.to_string());
                for variant in &item.variants {
                    names.insert(variant.ident.to_string());
                    declare_fields(&variant.fields, names);
                }
            }
            syn::Item::Type(item) => {
                names.insert(item.ident.to_string());
            }
            syn::Item::Fn(item) => {
                names.insert(item.sig.ident.to_string());
            }
            syn::Item::Const(item) => {
                names.insert(item.ident.to_string());
            }
            syn::Item::Impl(item) => {
                for member in &item.items {
                    match member {
                        syn::ImplItem::Fn(member) => {
                            names.insert(member.sig.ident.to_string());
                        }
                        syn::ImplItem::Const(member) => {
                            names.insert(member.ident.to_string());
                        }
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

fn declare_fields(fields: &syn::Fields, names: &mut BTreeSet<String>) {
    for field in fields {
        if let Some(ident) = &field.ident {
            names.insert(ident.to_string());
        }
    }
}

fn ident(name: &str) -> Token {
    Token::Ident(name.to_owned())
}

/// `|writer, x| encode(writer, x)` becomes `encode`.
fn direct_encoder(tokens: &[Token]) -> Vec<Token> {
    let parameters = [
        Token::Punct('|'),
        ident("writer"),
        Token::Punct(','),
        ident("x"),
        Token::Punct('|'),
    ];
    let arguments = [
        Token::Open(Delimiter::Parenthesis),
        ident("writer"),
        Token::Punct(','),
        ident("x"),
        Token::Close(Delimiter::Parenthesis),
    ];
    let mut rewritten = Vec::with_capacity(tokens.len());
    let mut rest = tokens;
    while let Some((first, tail)) = rest.split_first() {
        let encoder = rest
            .strip_prefix(&parameters)
            .and_then(|after| after.split_first())
            .filter(|(encoder, _)| matches!(encoder, Token::Ident(_)))
            .and_then(|(encoder, after)| Some((encoder, after.strip_prefix(&arguments)?)));
        if let Some((encoder, after)) = encoder {
            rewritten.push(encoder.clone());
            rest = after;
        } else {
            rewritten.push(first.clone());
            rest = tail;
        }
    }
    rewritten
}

/// `write_f32_le(value)` becomes `write_f32_le(value as f32)`, and
/// `read_f32_le()` becomes `read_f32_le().map(f64::from)`.
fn float_boundary(tokens: &[Token]) -> Vec<Token> {
    let open = Token::Open(Delimiter::Parenthesis);
    let close = Token::Close(Delimiter::Parenthesis);
    let narrow = [ident("as"), ident("f32")];
    let widen = [
        Token::Punct('.'),
        ident("map"),
        open.clone(),
        ident("f64"),
        Token::Punct(':'),
        Token::Punct(':'),
        ident("from"),
        close.clone(),
    ];
    let mut narrow_before = BTreeSet::new();
    let mut widen_after = BTreeSet::new();
    for (index, pair) in tokens.windows(2).enumerate() {
        if pair[1] != open {
            continue;
        }
        let arguments = &tokens[index + 2..];
        if pair[0] == ident("write_f32_le") {
            if let Some(length) = closing_offset(arguments) {
                if !arguments[..length].ends_with(&narrow) {
                    narrow_before.insert(index + 2 + length);
                }
            }
        } else if pair[0] == ident("read_f32_le")
            && arguments.first() == Some(&close)
            && !arguments[1..].starts_with(&widen)
        {
            widen_after.insert(index + 2);
        }
    }
    let mut rewritten = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.iter().enumerate() {
        if narrow_before.contains(&index) {
            rewritten.extend(narrow.iter().cloned());
        }
        rewritten.push(token.clone());
        if widen_after.contains(&index) {
            rewritten.extend(widen.iter().cloned());
        }
    }
    rewritten
}

/// Offset of the token that closes a group whose opening token was just read.
fn closing_offset(tokens: &[Token]) -> Option<usize> {
    let mut depth = 0_usize;
    for (offset, token) in tokens.iter().enumerate() {
        match token {
            Token::Open(_) => depth += 1,
            Token::Close(_) if depth == 0 => return Some(offset),
            Token::Close(_) => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The renames that turn `builtin` into `external`, or why no set of
/// consistent renames of declared names does.
fn renames(
    builtin: &[Token],
    external: &[Token],
    declared: &BTreeSet<String>,
) -> Result<Vec<(String, String)>, String> {
    if builtin.len() != external.len() {
        let index = builtin
            .iter()
            .zip(external)
            .position(|(builtin, external)| builtin != external)
            .unwrap_or_else(|| builtin.len().min(external.len()));
        return Err(tokens_differ(builtin, external, index));
    }
    let mut forward = BTreeMap::<&str, &str>::new();
    let mut backward = BTreeMap::<&str, &str>::new();
    let mut literals = Vec::new();
    for (index, pair) in builtin.iter().zip(external).enumerate() {
        match pair {
            (Token::Ident(from), Token::Ident(to)) => {
                if from != to && !declared.contains(from) {
                    return Err(format!(
                        "`{from}` became `{to}`, but the built-in source does not declare `{from}`"
                    ));
                }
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
            (Token::Literal(from), Token::Literal(to)) => {
                if from != to {
                    literals.push((from, to));
                }
            }
            (from, to) if from == to => {}
            _ => return Err(tokens_differ(builtin, external, index)),
        }
    }
    for (from, to) in literals {
        let renamed = rename_words(from, &forward);
        if &renamed != to {
            return Err(format!(
                "literal differs beyond renamed names: built-in {from}, wesley-rust {to}"
            ));
        }
    }
    Ok(forward
        .into_iter()
        .filter(|(from, to)| from != to)
        .map(|(from, to)| (from.to_owned(), to.to_owned()))
        .collect())
}

/// Apply renames to each identifier-shaped word of a literal's text.
fn rename_words(text: &str, renames: &BTreeMap<&str, &str>) -> String {
    let is_word = |character: char| character.is_ascii_alphanumeric() || character == '_';
    let mut renamed = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let word = rest
            .find(|character| !is_word(character))
            .unwrap_or(rest.len());
        let (head, tail) = rest.split_at(word);
        renamed.push_str(renames.get(head).copied().unwrap_or(head));
        let gap = tail.find(is_word).unwrap_or(tail.len());
        let (head, tail) = tail.split_at(gap);
        renamed.push_str(head);
        rest = tail;
    }
    renamed
}

fn tokens_differ(builtin: &[Token], external: &[Token], index: usize) -> String {
    let window = |tokens: &[Token]| {
        tokens
            .iter()
            .skip(index.saturating_sub(4))
            .take(12)
            .map(Token::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "tokens differ at {index}: built-in `{}`, wesley-rust `{}`",
        window(builtin),
        window(external)
    )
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

        assert_eq!(compare(&model, &model), Parity::Bytes);
    }

    #[test]
    fn blank_lines_and_indentation_are_layout() {
        let builtin = source("pub struct User {\npub id: String,\n}\n\n\npub struct Post {}\n");
        let external = source("pub struct User {\n    pub id: String,\n}\npub struct Post {}\n");

        assert_eq!(compare(&builtin, &external), Parity::Layout);
    }

    #[test]
    fn a_different_header_comment_is_a_difference() {
        let builtin = source("pub struct User {}\n");
        let external = "// @generated by something else.\npub struct User {}\n";

        assert_different(&compare(&builtin, external), "comment");
    }

    #[test]
    fn a_changed_field_type_is_a_difference() {
        let builtin = source("pub struct User { pub age: i32 }\n");
        let external = source("pub struct User { pub age: i64 }\n");

        assert_different(&compare(&builtin, &external), "does not declare");
    }

    #[test]
    fn a_changed_wire_name_is_a_difference() {
        let builtin =
            source("pub struct User { #[serde(rename = \"userID\")] pub user_id: String }\n");
        let external =
            source("pub struct User { #[serde(rename = \"userId\")] pub user_id: String }\n");

        assert_different(&compare(&builtin, &external), "literal");
    }

    #[test]
    fn a_missing_item_is_a_difference() {
        let builtin = source("pub struct User {}\npub struct Post {}\n");
        let external = source("pub struct User {}\n");

        assert_different(&compare(&builtin, &external), "tokens differ");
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
            compare(&builtin, &external),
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

        assert_different(&compare(&builtin, &external), "tokens differ");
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
            compare(&builtin, &external),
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

        assert_different(&compare(&builtin, &external), "tokens differ");
    }

    #[test]
    fn a_float_decoded_without_the_conversion_is_a_difference() {
        let builtin = source(
            "fn dec_point(reader: &mut Reader) -> Result<Point, CodecError> { Ok(Point { x: reader.read_f32_le()?, y: reader.read_f32_le()? }) }\n",
        );
        let external = source(
            "fn dec_point(reader: &mut Reader) -> Result<Point, CodecError> { Ok(Point { x: reader.read_f32_le().map(f64::from)?, y: reader.read_f32_le()? }) }\n",
        );

        assert_different(&compare(&builtin, &external), "tokens differ");
    }

    #[test]
    fn a_consistent_rename_of_a_declared_name_is_accepted_and_listed() {
        let builtin = source(
            "/// Decode a `QuerycliRequest`.\npub struct QuerycliRequest {}\nfn dec_u_u_i_d(reader: &mut Reader) -> QuerycliRequest { dec_u_u_i_d(reader) }\n",
        );
        let external = source(
            "/// Decode a `QueryCliRequest`.\npub struct QueryCliRequest {}\nfn dec_uuid(reader: &mut Reader) -> QueryCliRequest { dec_uuid(reader) }\n",
        );

        assert_eq!(
            compare(&builtin, &external),
            accepted(
                &[],
                &[
                    ("QuerycliRequest", "QueryCliRequest"),
                    ("dec_u_u_i_d", "dec_uuid")
                ]
            )
        );
    }

    #[test]
    fn a_name_renamed_in_only_some_places_is_a_difference() {
        let builtin = source("pub struct Userid {}\nfn first() -> Userid { Userid {} }\n");
        let external = source("pub struct UserId {}\nfn first() -> Userid { UserId {} }\n");

        assert_different(&compare(&builtin, &external), "inconsistently");
    }

    #[test]
    fn two_names_merged_into_one_is_a_difference() {
        let builtin = source("pub struct Foo_bar {}\npub struct FooBar {}\n");
        let external = source("pub struct FooBar {}\npub struct FooBar {}\n");

        assert_different(&compare(&builtin, &external), "merges");
    }

    #[test]
    fn a_rename_of_a_name_the_source_does_not_declare_is_a_difference() {
        let builtin = source("pub struct User { pub tags: Vec<String> }\n");
        let external = source("pub struct User { pub tags: Option<String> }\n");

        assert_different(&compare(&builtin, &external), "does not declare");
    }

    #[test]
    fn a_doc_comment_that_changes_beyond_a_rename_is_a_difference() {
        let builtin = source("/// Encode a `Userid` into bytes.\npub struct Userid {}\n");
        let external = source("/// Encode a `UserId` into text.\npub struct UserId {}\n");

        assert_different(&compare(&builtin, &external), "literal");
    }

    #[test]
    fn source_that_is_not_rust_is_a_difference() {
        let builtin = source("pub struct User {}\n");
        let external = source("pub struct User {\n");

        assert_different(&compare(&builtin, &external), "does not parse");
    }

    #[test]
    fn parity_is_printed_for_the_report() {
        assert_eq!(Parity::Bytes.to_string(), "identical bytes");
        assert_eq!(Parity::Layout.to_string(), "same tokens, different layout");
        assert_eq!(
            accepted(&["direct-encoder", "float-boundary"], &[("a_b", "ab")]).to_string(),
            "accepted: direct-encoder, float-boundary; renamed a_b -> ab"
        );
    }
}
