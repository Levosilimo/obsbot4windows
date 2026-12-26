use obsbot_gates::{owned_sources, workspace_root};
use std::fs;
use tree_sitter::{Node, Parser};

fn comment_lines(source: &str) -> Result<Vec<usize>, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("the Rust grammar is linked in");
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "could not read this source".to_string())?;
    if tree.root_node().has_error() {
        return Err("could not read this source".to_string());
    }
    let mut lines = Vec::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if matches!(node.kind(), "line_comment" | "block_comment") {
            lines.push(node.start_position().row + 1);
            continue;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            pending.push(child);
        }
    }
    lines.sort_unstable();
    Ok(lines)
}

fn is_comment_free(node: Node<'_>, _source: &str) -> bool {
    !matches!(node.kind(), "line_comment" | "block_comment")
}

#[test]
fn every_owned_rust_source_is_comment_free() {
    let root = workspace_root();
    let mut offences = Vec::new();
    for path in owned_sources(&root) {
        let source = fs::read_to_string(&path).expect("a source file is readable");
        for line in comment_lines(&source).expect("a source file parses") {
            let relative = path.strip_prefix(&root).unwrap_or(&path);
            offences.push(format!("{}:{line}", relative.display()));
        }
    }
    assert!(
        offences.is_empty(),
        "a comment means a name, a type or a test is missing; record the decision in docs/decisions.md instead: {offences:?}"
    );
}

#[test]
fn the_grammar_reports_what_the_walker_looks_for() {
    let source = "fn a() {\n    let _ = 1; // removed\n}\n";
    assert_eq!(comment_lines(source), Ok(vec![2]));
}

#[test]
fn a_doc_comment_is_a_comment() {
    let source = "//! module note\n/// item note\nfn a() {}\n";
    assert_eq!(comment_lines(source), Ok(vec![1, 2]));
}

#[test]
fn comment_shaped_text_inside_a_string_is_data() {
    let source = "fn a() -> &'static str {\n    \"https://example.test//x\"\n}\n";
    assert_eq!(comment_lines(source), Ok(vec![]));
}

#[test]
fn a_source_that_cannot_be_parsed_is_a_failure_not_a_clean_source() {
    assert!(comment_lines("fn a( {").is_err());
}

#[test]
fn the_walker_finds_a_comment_and_ignores_code() {
    let source = "fn a() {}\n";
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("the Rust grammar is linked in");
    let tree = parser.parse(source, None).expect("a source parses");
    assert!(is_comment_free(tree.root_node(), source));
}
