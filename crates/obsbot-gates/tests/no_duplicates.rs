use obsbot_gates::{owned_sources, workspace_root};
use std::collections::BTreeMap;
use std::fs;
use tree_sitter::{Node, Parser};

const MIN_BODY_CHARS: usize = 120;
const MIN_PLACEHOLDERS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
struct FreeFunction {
    name: String,
    place: String,
    signature: String,
    body: String,
}

fn parser() -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("the Rust grammar is linked in");
    parser
}

fn inside_impl_or_trait(node: Node<'_>) -> bool {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if matches!(ancestor.kind(), "impl_item" | "trait_item") {
            return true;
        }
        current = ancestor.parent();
    }
    false
}

fn normalised(source: &str, node: Node<'_>) -> String {
    let mut blob = String::with_capacity(node.byte_range().len());
    let mut replacements: Vec<(usize, usize)> = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if matches!(
            current.kind(),
            "identifier" | "integer_literal" | "float_literal" | "string_literal" | "char_literal"
        ) {
            replacements.push((current.start_byte(), current.end_byte()));
            continue;
        }
        let mut cursor = current.walk();
        for child in current.children(&mut cursor) {
            pending.push(child);
        }
    }
    replacements.sort_unstable();
    let mut at = node.start_byte();
    for (start, end) in replacements {
        if start < at {
            continue;
        }
        blob.push_str(&source[at..start]);
        blob.push('#');
        at = end;
    }
    blob.push_str(&source[at..node.end_byte()]);
    blob.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn free_functions(path: &str, source: &str) -> Result<Vec<FreeFunction>, String> {
    let tree = parser()
        .parse(source, None)
        .ok_or_else(|| format!("{path}: could not be read"))?;
    if tree.root_node().has_error() {
        return Err(format!("{path}: could not be read"));
    }
    let mut found = Vec::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.kind() == "function_item" && !inside_impl_or_trait(node) {
            let name = node
                .child_by_field_name("name")
                .map(|written| {
                    written
                        .utf8_text(source.as_bytes())
                        .unwrap_or("?")
                        .to_string()
                })
                .unwrap_or_else(|| "?".to_string());
            let signature = node
                .child_by_field_name("parameters")
                .map(|params| normalised(source, params))
                .unwrap_or_default();
            let body = node
                .child_by_field_name("body")
                .map(|block| normalised(source, block))
                .unwrap_or_default();
            found.push(FreeFunction {
                name,
                place: format!("{path}:{}", node.start_position().row + 1),
                signature,
                body,
            });
            continue;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            pending.push(child);
        }
    }
    Ok(found)
}

fn duplicates<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<String> {
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut bodies: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, source) in sources {
        let Ok(functions) = free_functions(path, source) else {
            continue;
        };
        for function in functions {
            names
                .entry(function.name.clone())
                .or_default()
                .push(function.place.clone());
            let placeholders = function.body.matches('#').count();
            let conventional_entry_point = matches!(function.name.as_str(), "main" | "run");
            if function.body.chars().count() >= MIN_BODY_CHARS
                && placeholders >= MIN_PLACEHOLDERS
                && !conventional_entry_point
            {
                bodies
                    .entry(format!("{}{}", function.signature, function.body))
                    .or_default()
                    .push(format!("{} ({})", function.place, function.name));
            }
        }
    }
    let mut offences = Vec::new();
    for (name, places) in names {
        if name == "main" || places.len() < 2 {
            continue;
        }
        let inside_the_crate = places
            .iter()
            .filter(|place| place.starts_with("src/"))
            .count();
        if inside_the_crate > 1 {
            offences.push(format!(
                "`{name}` is defined {} times: {places:?}",
                places.len()
            ));
        }
    }
    for (_, places) in bodies {
        if places.len() > 1 {
            offences.push(format!(
                "the same body is written {} times: {places:?}",
                places.len()
            ));
        }
    }
    offences
}

#[test]
fn no_free_function_is_defined_twice_in_owned_crates() {
    let root = workspace_root();
    let contents: Vec<(String, String)> = owned_sources(&root)
        .iter()
        .map(|path| {
            (
                path.strip_prefix(&root)
                    .unwrap_or(path)
                    .display()
                    .to_string(),
                fs::read_to_string(path).expect("a source file is readable"),
            )
        })
        .collect();
    let sources = contents
        .iter()
        .map(|(path, source)| (path.as_str(), source.as_str()));
    let offences = duplicates(sources);
    assert!(
        offences.is_empty(),
        "two copies of one thing drift apart; keep one and name it for what it does: {offences:#?}"
    );
}

#[test]
fn the_detector_fires_on_a_second_definition_of_one_name() {
    let first =
        "fn absolute(link: &str, base: &str) -> String {\n    format!(\"{base}{link}\")\n}\n";
    let second =
        "fn absolute(base: &str, href: &str) -> String {\n    format!(\"{base}{href}\")\n}\n";
    let offences = duplicates([("src/a.rs", first), ("src/b.rs", second)]);
    assert!(
        offences
            .iter()
            .any(|offence| offence.contains("`absolute`")),
        "{offences:?}"
    );
}

#[test]
fn the_detector_fires_on_a_copy_whose_variables_were_renamed() {
    let original = r#"
fn total(rows: &[Row]) -> u64 {
    let mut sum = 0;
    for row in rows {
        let price = row.price;
        let quantity = row.quantity;
        sum += price * quantity as u64;
        if row.discount > 0 {
            sum -= row.discount;
        }
    }
    sum
}
"#;
    let renamed = r#"
fn suma(rows: &[Row]) -> u64 {
    let mut acc = 0;
    for row in rows {
        let cost = row.price;
        let count = row.quantity;
        acc += cost * count as u64;
        if row.discount > 0 {
            acc -= row.discount;
        }
    }
    acc
}
"#;
    let offences = duplicates([("src/a.rs", original), ("src/b.rs", renamed)]);
    assert!(
        offences.iter().any(|offence| offence.contains("same body")),
        "{offences:?}"
    );
}

#[test]
fn a_shared_shape_over_different_work_is_not_a_duplicate() {
    let counting = r#"
fn count_offers(html: &str) -> usize {
    let mut total = 0;
    for line in html.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("card") {
            total += 1;
        }
    }
    total
}
"#;
    let pricing = r#"
fn sum_prices(html: &str) -> usize {
    let mut total = 0;
    for line in html.lines() {
        let trimmed = line.trim();
        if trimmed.contains("zł") {
            total += trimmed.len();
        } else {
            total += trimmed.matches(',').count();
        }
    }
    total
}
"#;
    let offences = duplicates([("a.rs", counting), ("b.rs", pricing)]);
    assert!(offences.is_empty(), "{offences:?}");
}
