//! A practical HTML5 syntax subset for the mode-aware table-driven assembly parser.

use std::sync::OnceLock;

use ironoak_abi::{Grammar, MODE_POP, MODE_PUSH, MODE_SWITCH, ModeAction, ModeGrammar};
use ironoak_grammar::{GrammarBuilder, LexerMode, OwnedGrammar, Regex};

/// Returns immutable common tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    &mode_grammar().common
}

/// Returns immutable mode tables that remain valid for the life of the process.
pub fn mode_grammar() -> &'static ModeGrammar {
    tables()
        .as_mode_abi()
        .expect("HTML grammar uses lexer modes")
}

/// Returns owned compiled HTML grammar tables.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

fn build() -> OwnedGrammar {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    let token = |g: &mut GrammarBuilder, name: &str, regex: Regex| g.terminal(name, regex, false);
    let tag_name_mode = g.lexer_mode("tag_name");
    let tag_mode = g.lexer_mode("tag");
    let script_tag = g.lexer_mode("script_tag");
    let style_tag = g.lexer_mode("style_tag");
    let attribute_value = g.lexer_mode("attribute_value");
    let script_raw = g.lexer_mode("script_raw_text");
    let style_raw = g.lexer_mode("style_raw_text");

    let whitespace = g.skip("whitespace", Regex::bytes(b" \t\r\n").one_or_more());
    g.set_token_modes(
        whitespace,
        &[tag_mode, script_tag, style_tag, attribute_value],
    );

    // WHATWG §13.2.5.46–49 comment state allows `->` as well as runs of `-` not ending in `-->`.
    let comment_dash = Regex::byte(b'-');
    let comment_body = Regex::choice([
        not_bytes(b"-"),
        Regex::sequence([comment_dash.clone(), not_bytes(b"-")]),
        Regex::sequence([
            comment_dash.clone(),
            comment_dash.clone().one_or_more(),
            not_bytes(b">-"),
        ]),
    ])
    .zero_or_more();
    let html_comment = Regex::sequence([
        Regex::literal("<!--"),
        comment_body,
        comment_dash.zero_or_more(),
        Regex::literal("-->"),
    ]);
    // WHATWG §13.2.5.41 bogus comment state (`<?...>`).
    let bogus_comment = Regex::sequence([
        Regex::literal("<?"),
        not_bytes(b">").zero_or_more(),
        Regex::byte(b'>'),
    ]);
    let comment = g.terminal(
        "comment",
        Regex::choice([html_comment, bogus_comment]),
        true,
    );
    let script_open = token(
        &mut g,
        "script_open",
        Regex::sequence([Regex::literal("<"), ci("script")]),
    );
    let style_open = token(
        &mut g,
        "style_open",
        Regex::sequence([Regex::literal("<"), ci("style")]),
    );
    let doctype = g.terminal(
        "doctype",
        Regex::sequence([
            Regex::sequence([Regex::literal("<!"), ci("doctype")]),
            Regex::bytes(b" \t\r\n").one_or_more(),
            not_bytes(b">").one_or_more(),
            Regex::byte(b'>'),
        ]),
        true,
    );
    let close_open = token(&mut g, "</", Regex::literal("</"));
    let open = token(&mut g, "<", Regex::literal("<"));
    let text = g.terminal(
        "text",
        Regex::choice([
            not_bytes(b"<"),
            Regex::sequence([Regex::byte(b'<'), Regex::bytes(b" \t\r\n")]),
        ])
        .one_or_more(),
        true,
    );
    for tok in [
        comment,
        doctype,
        close_open,
        open,
        text,
        script_open,
        style_open,
    ] {
        g.set_token_modes(tok, &[LexerMode::DEFAULT]);
    }

    let self_close = token(&mut g, "/>", Regex::literal("/>"));
    let close = token(&mut g, ">", Regex::literal(">"));
    let eq = token(&mut g, "=", Regex::literal("="));
    let void_name = g.terminal(
        "void_tag_name",
        Regex::choice([
            ci("area"),
            ci("base"),
            ci("br"),
            ci("col"),
            ci("embed"),
            ci("hr"),
            ci("img"),
            ci("input"),
            ci("link"),
            ci("meta"),
            ci("param"),
            ci("source"),
            ci("track"),
            ci("wbr"),
        ]),
        true,
    );
    let opt_end_name = g.terminal(
        "optional_end_tag_name",
        Regex::choice([
            ci("html"),
            ci("head"),
            ci("body"),
            ci("p"),
            ci("li"),
            ci("dt"),
            ci("dd"),
            ci("colgroup"),
            ci("thead"),
            ci("tbody"),
            ci("tfoot"),
            ci("tr"),
            ci("th"),
            ci("td"),
            ci("option"),
            ci("optgroup"),
            ci("rb"),
            ci("rt"),
            ci("rp"),
            ci("rtc"),
            ci("caption"),
        ]),
        true,
    );
    let name = g.terminal("tag_name", name_pattern(), true);
    let attr_value_token = g.terminal(
        "attribute_value_token",
        Regex::choice([
            quoted(b'"'),
            quoted(b'\''),
            Regex::choice([
                not_bytes(b" \t\r\n\"'=<>`/"),
                Regex::sequence([
                    not_bytes(b" \t\r\n\"'=<>`").one_or_more(),
                    not_bytes(b" \t\r\n\"'=<>`/"),
                ]),
            ]),
        ]),
        true,
    );
    let attr_name_token = g.terminal(
        "attribute_name_token",
        not_bytes(b" \t\r\n<>\"'/=").one_or_more(),
        true,
    );
    let script_end = token(
        &mut g,
        "script_end",
        Regex::sequence([
            Regex::literal("</"),
            ci("script"),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::literal(">"),
        ]),
    );
    let style_end = token(
        &mut g,
        "style_end",
        Regex::sequence([
            Regex::literal("</"),
            ci("style"),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::literal(">"),
        ]),
    );
    let raw_byte = token(&mut g, "raw_byte", Regex::Bytes(vec![(0, 255)]));
    for tok in [self_close, close, eq, attr_name_token] {
        g.set_token_modes(tok, &[tag_mode, script_tag, style_tag]);
    }
    for tok in [void_name, opt_end_name, name] {
        g.set_token_modes(
            tok,
            &[
                tag_name_mode,
                tag_mode,
                script_tag,
                style_tag,
                attribute_value,
            ],
        );
    }
    g.set_token_modes(attr_value_token, &[attribute_value]);
    g.set_token_modes(raw_byte, &[script_raw, style_raw]);
    g.set_token_modes(script_end, &[script_raw]);
    g.set_token_modes(style_end, &[style_raw]);

    for tok in [open, close_open] {
        g.mode_action(
            LexerMode::DEFAULT,
            tok,
            ModeAction {
                operation: MODE_PUSH,
                target: tag_name_mode.id(),
            },
        );
    }
    for tok in [void_name, opt_end_name, name] {
        g.mode_action(
            tag_name_mode,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: tag_mode.id(),
            },
        );
    }
    for tok in [close, self_close] {
        g.mode_action(
            tag_mode,
            tok,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }
    for mode in [tag_mode, script_tag, style_tag] {
        g.mode_action(
            mode,
            eq,
            ModeAction {
                operation: MODE_PUSH,
                target: attribute_value.id(),
            },
        );
    }
    for tok in [name, void_name, opt_end_name, attr_value_token] {
        g.mode_action(
            attribute_value,
            tok,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }
    g.mode_action(
        LexerMode::DEFAULT,
        script_open,
        ModeAction {
            operation: MODE_PUSH,
            target: script_tag.id(),
        },
    );
    g.mode_action(
        LexerMode::DEFAULT,
        style_open,
        ModeAction {
            operation: MODE_PUSH,
            target: style_tag.id(),
        },
    );
    g.mode_action(
        script_tag,
        close,
        ModeAction {
            operation: MODE_SWITCH,
            target: script_raw.id(),
        },
    );
    g.mode_action(
        style_tag,
        close,
        ModeAction {
            operation: MODE_SWITCH,
            target: style_raw.id(),
        },
    );
    g.mode_action(
        script_raw,
        script_end,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    g.mode_action(
        style_raw,
        style_end,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );

    let doc = g.nonterminal("document", true);
    let nodes = g.nonterminal("nodes", false);
    let node = g.nonterminal("node", false);
    let element = g.nonterminal("element", true);
    let void_element = g.nonterminal("void_element", true);
    let self_closing_element = g.nonterminal("self_closing_element", true);
    let start_tag = g.nonterminal("start_tag", true);
    let end_tag = g.nonterminal("end_tag", true);
    let opt_start_tag = g.nonterminal("optional_start_tag", true);
    let opt_end_tag = g.nonterminal("optional_end_tag", true);
    let erroneous_end_tag = g.nonterminal("erroneous_end_tag", true);
    let attrs = g.nonterminal("attributes", false);
    let attr = g.nonterminal("attribute", true);
    let attr_name = g.nonterminal("attribute_name", true);
    let attr_value = g.nonterminal("attribute_value", true);
    let script_element = g.nonterminal("script_element", true);
    let style_element = g.nonterminal("style_element", true);
    let raw_body = g.nonterminal("raw_text", true);

    g.production(doc, [nodes]);
    g.production(nodes, []);
    g.production(nodes, [nodes, node]);
    for child in [
        doctype,
        comment,
        element,
        opt_start_tag,
        opt_end_tag,
        void_element,
        self_closing_element,
        script_element,
        style_element,
        erroneous_end_tag,
        text,
    ] {
        g.production(node, [child]);
    }

    g.production(element, [start_tag, nodes, end_tag]);
    g.production(
        script_element,
        [script_open, attrs, close, raw_body, script_end],
    );
    g.production(
        style_element,
        [style_open, attrs, close, raw_body, style_end],
    );
    g.production(raw_body, []);
    g.production(raw_body, [raw_body, raw_byte]);
    g.production(start_tag, [open, name, attrs, close]);
    g.production(end_tag, [close_open, name, close]);
    g.production(opt_start_tag, [open, opt_end_name, attrs, close]);
    g.production(opt_end_tag, [close_open, opt_end_name, close]);
    g.production(erroneous_end_tag, [close_open, void_name, close]);
    g.production(self_closing_element, [open, name, attrs, self_close]);
    g.production(
        self_closing_element,
        [open, opt_end_name, attrs, self_close],
    );
    g.production(void_element, [open, void_name, attrs, close]);
    g.production(void_element, [open, void_name, attrs, self_close]);

    g.production(attrs, []);
    g.production(attrs, [attrs, attr]);
    g.production(attr, [attr_name]);
    g.production(attr, [attr_name, eq, attr_value]);
    g.production(attr_value, [attr_value_token]);
    g.production(attr_value, [name]);
    g.production(attr_value, [void_name]);
    g.production(attr_value, [opt_end_name]);
    g.production(attr_name, [name]);
    g.production(attr_name, [void_name]);
    g.production(attr_name, [opt_end_name]);
    g.production(attr_name, [attr_name_token]);

    g.start(doc);
    g.compile().expect("valid HTML5 subset grammar")
}

fn ci(word: &str) -> Regex {
    Regex::sequence(word.bytes().map(|b| {
        if b.is_ascii_alphabetic() {
            let lo = b.to_ascii_lowercase();
            let hi = b.to_ascii_uppercase();
            Regex::bytes([lo, hi])
        } else {
            Regex::byte(b)
        }
    }))
}

fn name_pattern() -> Regex {
    let head = Regex::choice([Regex::range(b'a', b'z'), Regex::range(b'A', b'Z')]);
    let tail = Regex::choice([head.clone(), Regex::range(b'0', b'9'), Regex::bytes(b"-_:")]);
    Regex::sequence([head, tail.zero_or_more()])
}

fn quoted(q: u8) -> Regex {
    Regex::sequence([
        Regex::byte(q),
        not_bytes(&[0, q]).zero_or_more(),
        Regex::byte(q),
    ])
}

fn not_bytes(bytes: &[u8]) -> Regex {
    let mut ranges = Vec::new();
    let mut start = 0u16;
    for n in 0..=256u16 {
        if n == 256 || bytes.contains(&(n as u8)) {
            if start < n {
                ranges.push((start as u8, (n - 1) as u8));
            }
            start = n + 1;
        }
    }
    Regex::Bytes(ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_is_stable() {
        let a = grammar() as *const _;
        assert_eq!(a, grammar() as *const _);
    }

    #[test]
    fn grammar_has_named_syntax_nodes() {
        let owned = tables();
        let names = owned.symbol_names();
        let flags = owned.symbol_flags();
        for name in [
            "document",
            "doctype",
            "comment",
            "element",
            "void_element",
            "self_closing_element",
            "start_tag",
            "end_tag",
            "attribute",
            "attribute_name",
            "attribute_value",
            "text",
        ] {
            let index = names
                .iter()
                .position(|value| value.as_ref() == name)
                .unwrap();
            assert_ne!(
                flags[index] & ironoak_abi::SYMBOL_NAMED,
                0,
                "unnamed {name}",
            );
        }
    }

    #[test]
    fn bogus_comments_parse_as_comments_and_keep_strict_errors() {
        let language = ironoak::Language::from_grammar(tables()).expect("valid HTML grammar");
        let mut parser = ironoak::Parser::new(language);
        for (source, expected_comment) in [
            (
                "<?xml version=\"1.0\"?><div>ok</div>\n",
                "<?xml version=\"1.0\"?>",
            ),
            ("<?><div>ok</div>\n", "<?>"),
            ("<?pi foo bar ?>\n", "<?pi foo bar ?>"),
            ("<?php echo 1; ?>\n", "<?php echo 1; ?>"),
            ("<!-- normal -->\n", "<!-- normal -->"),
            (
                "<!-- \"---\" separator --><div>ok</div>\n",
                "<!-- \"---\" separator -->",
            ),
            (
                "<!-- world ->-> -- > ->->->-- -> still comment -->\n",
                "<!-- world ->-> -- > ->->->-- -> still comment -->",
            ),
            ("<!-- trailing --->\n", "<!-- trailing --->"),
            ("<!-- trailing ---->\n", "<!-- trailing ---->"),
            ("<!---->\n", "<!---->"),
            ("<!-- a -- b -->\n", "<!-- a -- b -->"),
        ] {
            let tree = parser.parse(source).expect("parse HTML");
            assert!(
                !tree.root().has_error(),
                "expected valid HTML for {source:?}: {}",
                tree.sexp()
            );
            let comments: Vec<_> = tree
                .query_kind("comment")
                .map(|n| std::str::from_utf8(n.text()).unwrap())
                .collect();
            assert_eq!(comments, vec![expected_comment], "for {source:?}");
        }
        // Closing `-->` must never swallow following content into the same comment.
        let paired = parser
            .parse("<!-- first ---><p>mid</p><!-- second -->\n")
            .expect("parse paired comments");
        assert!(!paired.root().has_error(), "{}", paired.sexp());
        let paired_comments: Vec<_> = paired
            .query_kind("comment")
            .map(|n| std::str::from_utf8(n.text()).unwrap())
            .collect();
        assert_eq!(paired_comments, vec!["<!-- first --->", "<!-- second -->"]);
        for source in [
            "<?unterminated",
            "<!DOCTYPE>",
            "<!-- open",
            "<!-->",
            "<!--->",
            "<",
        ] {
            let tree = parser.parse(source).expect("parse malformed HTML");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
        }
    }
}
