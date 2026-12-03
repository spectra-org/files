//! Syntax highlighting with syntect's bundled grammars (Sublime's): each
//! line as runs of `[class, text]`. Classes, not colours: the window maps
//! them to Theme roles, so the one theme of every app colours code too.

use std::collections::HashMap;
use std::sync::OnceLock;

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

fn set() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// The grammar for a file name's extension, else its first line (`#!`).
fn syntax(ext: &str, first: &str) -> Option<&'static SyntaxReference> {
    let s = set();
    let ext = match ext {
        // Close enough where syntect has none.
        "qml" => "js",
        "toml" | "nix" | "fish" => "sh",
        e => e,
    };
    s.find_syntax_by_extension(ext)
        .or_else(|| s.find_syntax_by_first_line(first))
        .filter(|x| x.name != "Plain Text")
}

/// The class of a scope (its first matching prefix), from the innermost.
fn class(stack: &ScopeStack, memo: &mut HashMap<Scope, &'static str>) -> &'static str {
    for sc in stack.as_slice().iter().rev() {
        let c = *memo.entry(*sc).or_insert_with(|| {
            let s = sc.build_string();
            let has = |p: &str| s == p || s.starts_with(&format!("{p}."));
            if has("comment") {
                "comment"
            } else if has("string") {
                "string"
            } else if has("constant") {
                "constant"
            } else if has("keyword") || has("storage.modifier") || has("storage.type") {
                "keyword"
            } else if has("entity.name.function") || has("support.function") {
                "function"
            } else if has("entity.name.type")
                || has("entity.name.class")
                || has("support.type")
                || has("support.class")
            {
                "type"
            } else if has("entity.name.tag") || has("entity.other.attribute-name") {
                "tag"
            } else {
                ""
            }
        });
        if !c.is_empty() {
            return c;
        }
    }
    ""
}

/// `lines` highlighted; `None` when no grammar knows the file.
pub fn highlight(ext: &str, lines: &[String]) -> Option<Vec<Vec<(String, String)>>> {
    let syn = syntax(ext, lines.first().map_or("", String::as_str))?;
    let mut state = ParseState::new(syn);
    let mut stack = ScopeStack::new();
    let mut memo = HashMap::new();
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        let text = format!("{l}\n");
        let ops = state.parse_line(&text, set()).ok()?;
        let mut runs: Vec<(String, String)> = Vec::new();
        let mut at = 0;
        let push = |c: &str, s: &str, runs: &mut Vec<(String, String)>| {
            let s = s.trim_end_matches('\n');
            if s.is_empty() {
                return;
            }
            match runs.last_mut() {
                Some(last) if last.0 == c => last.1.push_str(s),
                _ => runs.push((c.to_string(), s.to_string())),
            }
        };
        for (i, op) in ops {
            if i > at {
                push(class(&stack, &mut memo), &text[at..i], &mut runs);
                at = i;
            }
            let _ = stack.apply(&op);
        }
        push(class(&stack, &mut memo), &text[at..], &mut runs);
        out.push(runs);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_has_keywords_strings_and_comments() {
        let lines: Vec<String> = ["// hi", "fn main() {", "    let s = \"x\";", "}"]
            .map(String::from)
            .to_vec();
        let t = highlight("rs", &lines).unwrap();
        assert_eq!(t.len(), 4);
        assert_eq!(t[0], [("comment".to_string(), "// hi".to_string())]);
        assert!(
            t[1].contains(&("keyword".into(), "fn".into())),
            "{:?}",
            t[1]
        );
        assert!(
            t[1].iter().any(|r| r.0 == "function" && r.1 == "main"),
            "{:?}",
            t[1]
        );
        assert!(t[2].iter().any(|r| r.0 == "string"), "{:?}", t[2]);
        let joined: String = t[2].iter().map(|r| r.1.as_str()).collect();
        assert_eq!(joined, lines[2], "no text lost");
        assert!(highlight("txt", &lines[..1]).is_none());
        assert!(highlight("", &["#!/bin/sh".to_string()]).is_some());
    }
}
