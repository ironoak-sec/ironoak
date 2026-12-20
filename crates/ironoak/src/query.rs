//! Native structural S-expression `Query` compiler and matcher over Ironoak CSTs.

use ironoak_abi as abi;

use crate::{
    Error, Language, MAX_QUERY_BYTES, MAX_QUERY_DEPTH, MAX_QUERY_LITERAL_BYTES, MAX_QUERY_NODES,
    NODE_NAMED, Node, NodeRef, Tree,
};

#[derive(Clone, Debug)]
pub(crate) enum PatternMatcher {
    Symbol(u32),
    AnyNamed,
}

#[derive(Clone, Debug)]
pub(crate) struct PatternNode {
    pub(crate) matcher: PatternMatcher,
    pub(crate) capture: Option<usize>,
    pub(crate) children: Vec<PatternNode>,
}

/// A compiled structural S-expression query for a [`Language`].
#[derive(Clone, Debug)]
pub struct Query {
    pub(crate) grammar_key: usize,
    pub(crate) schema_fingerprint: u64,
    pub(crate) patterns: Vec<PatternNode>,
    pub(crate) patterns_by_symbol: std::collections::HashMap<u32, Vec<usize>>,
    pub(crate) any_named_patterns: Vec<usize>,
    pub(crate) capture_names: Vec<String>,
}

pub(crate) fn next_pattern_match(
    by_sym: &[usize],
    any_named: &[usize],
    si: &mut usize,
    ai: &mut usize,
) -> Option<usize> {
    match (by_sym.get(*si), any_named.get(*ai)) {
        (Some(&s), Some(&a)) => {
            if s < a {
                *si += 1;
                Some(s)
            } else {
                *ai += 1;
                Some(a)
            }
        }
        (Some(&s), None) => {
            *si += 1;
            Some(s)
        }
        (None, Some(&a)) => {
            *ai += 1;
            Some(a)
        }
        (None, None) => None,
    }
}

fn next_effective_child(
    nodes: &[Node],
    stack: &mut Vec<u32>,
    base: usize,
    cur: &mut u32,
    remaining_steps: &mut usize,
) -> Option<u32> {
    loop {
        while *cur != abi::NONE {
            let Some(next_budget) = remaining_steps.checked_sub(1) else {
                *cur = abi::NONE;
                return None;
            };
            *remaining_steps = next_budget;
            let id = *cur;
            let Some(data) = nodes.get(id as usize) else {
                *cur = abi::NONE;
                return None;
            };
            if data.flags & NODE_NAMED == 0 && data.first_child != abi::NONE {
                if data.next_sibling != abi::NONE {
                    stack.push(data.next_sibling);
                }
                *cur = data.first_child;
            } else {
                *cur = data.next_sibling;
                return Some(id);
            }
        }
        if stack.len() > base {
            *cur = stack.pop().unwrap();
        } else {
            return None;
        }
    }
}

/// A single `@capture` binding produced by a [`QueryMatch`].
#[derive(Clone, Copy)]
pub struct QueryCapture<'t, 'g> {
    pub index: usize,
    pub name: &'t str,
    pub node: NodeRef<'t, 'g>,
}

/// A structural match of a top-level pattern in a [`Query`].
pub struct QueryMatch<'t, 'g> {
    pub pattern_index: usize,
    pub root: NodeRef<'t, 'g>,
    pub captures: Vec<QueryCapture<'t, 'g>>,
}

impl Query {
    pub fn new(language: Language<'_>, source: &str) -> Result<Self, Error> {
        if source.len() > MAX_QUERY_BYTES {
            return Err(Error("query exceeds maximum byte length".into()));
        }
        let mut parser = QueryParser {
            language,
            bytes: source.as_bytes(),
            pos: 0,
            node_count: 0,
            symbol_lookups: 0,
            symbol_map: None,
            capture_names: Vec::new(),
            capture_indices: std::collections::HashMap::new(),
        };
        let mut patterns = Vec::new();
        parser.skip_ws();
        while parser.pos < parser.bytes.len() {
            patterns.push(parser.parse_node(0)?);
            parser.skip_ws();
        }
        if patterns.is_empty() {
            return Err(Error("query must contain at least one pattern".into()));
        }
        let mut patterns_by_symbol: std::collections::HashMap<u32, Vec<usize>> =
            std::collections::HashMap::new();
        let mut any_named_patterns = Vec::new();
        if patterns.len() > 4 {
            for (idx, pattern) in patterns.iter().enumerate() {
                match pattern.matcher {
                    PatternMatcher::Symbol(sym) => {
                        patterns_by_symbol.entry(sym).or_default().push(idx);
                    }
                    PatternMatcher::AnyNamed => any_named_patterns.push(idx),
                }
            }
        }
        Ok(Self {
            grammar_key: language.grammar_key(),
            schema_fingerprint: language.schema_fingerprint(),
            patterns,
            patterns_by_symbol,
            any_named_patterns,
            capture_names: parser.capture_names,
        })
    }

    pub fn capture_names(&self) -> &[String] {
        &self.capture_names
    }

    pub fn pattern_count(&self) -> usize {
        self.patterns.len()
    }

    pub(crate) fn match_node<'a, 'g>(
        &'a self,
        tree: &'a Tree<'g>,
        node_id: u32,
        pattern: &PatternNode,
        captures: &mut Vec<QueryCapture<'a, 'g>>,
        eff_stack: &mut Vec<u32>,
    ) -> bool {
        let nodes = tree.nodes();
        let Some(node) = nodes.get(node_id as usize) else {
            return false;
        };
        match pattern.matcher {
            PatternMatcher::Symbol(sym) => {
                if node.symbol != sym {
                    return false;
                }
            }
            PatternMatcher::AnyNamed => {
                if node.flags & NODE_NAMED == 0 {
                    return false;
                }
            }
        }
        let checkpoint = captures.len();
        if let Some(cap_idx) = pattern.capture {
            captures.push(QueryCapture {
                index: cap_idx,
                name: &self.capture_names[cap_idx],
                node: NodeRef { tree, id: node_id },
            });
        }
        if !pattern.children.is_empty() {
            // Subsequence matching over pure structural child patterns is strictly greedy:
            // choosing the earliest matching child at each step dominates all later choices,
            // giving O(children + pattern_children) time and O(1) extra space with no backtracking.
            let base = eff_stack.len();
            let mut cur = node.first_child;
            let mut remaining_steps = nodes.len();
            let mut pat_idx = 0usize;
            while pat_idx < pattern.children.len() {
                let Some(child_id) =
                    next_effective_child(nodes, eff_stack, base, &mut cur, &mut remaining_steps)
                else {
                    eff_stack.truncate(base);
                    captures.truncate(checkpoint);
                    return false;
                };
                if self.match_node(
                    tree,
                    child_id,
                    &pattern.children[pat_idx],
                    captures,
                    eff_stack,
                ) {
                    pat_idx += 1;
                }
            }
            eff_stack.truncate(base);
        }
        true
    }
}

struct QueryParser<'g, 's> {
    language: Language<'g>,
    bytes: &'s [u8],
    pos: usize,
    node_count: usize,
    symbol_lookups: usize,
    symbol_map: Option<std::collections::HashMap<&'g str, u32>>,
    pub(crate) capture_names: Vec<String>,
    capture_indices: std::collections::HashMap<&'s str, usize>,
}

impl<'g, 's> QueryParser<'g, 's> {
    fn lookup_symbol(&mut self, name: &str) -> Option<u32> {
        if let Some(map) = &self.symbol_map {
            return map.get(name).copied();
        }
        self.symbol_lookups += 1;
        if self.symbol_lookups == 1 {
            return self.language.symbol_for_name(name);
        }
        let count = self.language.symbol_count();
        let mut map = std::collections::HashMap::with_capacity(count as usize);
        for sym in 0..count {
            if let Some(sym_name) = self.language.symbol_name(sym) {
                map.entry(sym_name).or_insert(sym);
            }
        }
        let found = map.get(name).copied();
        self.symbol_map = Some(map);
        found
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                b';' => {
                    while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                }
                _ => break,
            }
        }
    }

    fn parse_node(&mut self, depth: usize) -> Result<PatternNode, Error> {
        if depth >= MAX_QUERY_DEPTH {
            return Err(Error("query exceeds maximum nesting depth".into()));
        }
        self.node_count += 1;
        if self.node_count > MAX_QUERY_NODES {
            return Err(Error("query exceeds maximum pattern node limit".into()));
        }
        self.skip_ws();
        let Some(&b) = self.bytes.get(self.pos) else {
            return Err(Error("unexpected end of query".into()));
        };
        let mut node = if b == b'(' {
            self.pos += 1;
            self.skip_ws();
            let matcher = if self.bytes.get(self.pos) == Some(&b'"') {
                let lit = self.parse_quoted()?;
                let sym = self
                    .lookup_symbol(&lit)
                    .ok_or_else(|| Error(format!("unknown query token {lit:?}")))?;
                PatternMatcher::Symbol(sym)
            } else {
                let ident = self.parse_ident()?;
                if ident == "_" {
                    PatternMatcher::AnyNamed
                } else {
                    let sym = self
                        .lookup_symbol(ident)
                        .ok_or_else(|| Error(format!("unknown query node kind {ident:?}")))?;
                    PatternMatcher::Symbol(sym)
                }
            };
            let mut children = Vec::new();
            loop {
                self.skip_ws();
                match self.bytes.get(self.pos) {
                    Some(b')') => {
                        self.pos += 1;
                        break;
                    }
                    Some(_) => children.push(self.parse_node(depth + 1)?),
                    None => return Err(Error("unclosed '(' in query".into())),
                }
            }
            PatternNode {
                matcher,
                capture: None,
                children,
            }
        } else if b == b'"' {
            let lit = self.parse_quoted()?;
            let sym = self
                .lookup_symbol(&lit)
                .ok_or_else(|| Error(format!("unknown query token {lit:?}")))?;
            PatternNode {
                matcher: PatternMatcher::Symbol(sym),
                capture: None,
                children: Vec::new(),
            }
        } else if b == b'_' {
            self.pos += 1;
            PatternNode {
                matcher: PatternMatcher::AnyNamed,
                capture: None,
                children: Vec::new(),
            }
        } else {
            return Err(Error(format!(
                "unexpected character {:?} at query byte {}",
                b as char, self.pos
            )));
        };
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'@') {
            self.pos += 1;
            let cap_name = self.parse_ident()?;
            let idx = *self.capture_indices.entry(cap_name).or_insert_with(|| {
                let next = self.capture_names.len();
                self.capture_names.push(cap_name.to_owned());
                next
            });
            node.capture = Some(idx);
        }
        Ok(node)
    }

    fn parse_ident(&mut self) -> Result<&'s str, Error> {
        let start = self.pos;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(Error(format!(
                "expected identifier at query byte {}",
                self.pos
            )));
        }
        str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| Error("invalid UTF-8".into()))
    }

    fn parse_quoted(&mut self) -> Result<String, Error> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err(Error("expected '\"' in query".into()));
        }
        self.pos += 1; // skip opening '"'
        let mut out = Vec::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return String::from_utf8(out)
                    .map_err(|_| Error("invalid UTF-8 in query string literal".into()));
            }
            if out.len() >= MAX_QUERY_LITERAL_BYTES {
                return Err(Error("query string literal exceeds maximum length".into()));
            }
            if b == b'\\' {
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err(Error("unterminated escape in query string".into()));
                };
                self.pos += 1;
                out.push(match esc {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'\\' => b'\\',
                    b'"' => b'"',
                    other => other,
                });
            } else {
                out.push(b);
            }
        }
        Err(Error("unterminated string literal in query".into()))
    }
}
