//! Parsed CST arena (`Tree`), node handles (`NodeRef`), iterators, and `TreeCursor`.

use std::sync::{Arc, OnceLock};

use ironoak_abi as abi;

use crate::{
    Language, MAX_QUERY_MATCHES, MAX_SEXP_PREALLOC_BYTES, NODE_ERROR, NODE_HAS_ERROR, NODE_NAMED,
    Node, Query, QueryMatch, Statistics, query::next_pattern_match, recycle_arena,
};

/// Zero-based line (`row`) and byte-offset-in-line (`column`) coordinate.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    pub row: usize,
    pub column: usize,
}

pub struct Tree<'g> {
    pub(crate) language: Language<'g>,
    pub(crate) source: Option<Arc<String>>,
    pub(crate) nodes: Vec<Node>,
    pub(crate) node_count: usize,
    pub(crate) arena_owner: (u64, u64),
    pub(crate) root: u32,
    pub(crate) statistics: Statistics,
    pub(crate) line_starts: OnceLock<Vec<usize>>,
}

impl Drop for Tree<'_> {
    fn drop(&mut self) {
        let nodes = std::mem::take(&mut self.nodes);
        self.node_count = 0;
        let owner = self.arena_owner;
        let recycled_source = self.source.take().and_then(|s| Arc::try_unwrap(s).ok());
        recycle_arena(nodes, owner, recycled_source);
    }
}

impl<'g> Tree<'g> {
    /// Releases unused node-arena slack so long-lived [`Tree`] collections do not retain
    /// full `Limits::nodes` allocations per tree.
    pub fn shrink_to_fit(&mut self) {
        self.nodes.truncate(self.node_count);
        self.nodes.shrink_to_fit();
        self.arena_owner = (0, 0);
    }

    /// Copies the active nodes into an exact-sized vector and returns the oversized
    /// arena buffer immediately to this thread's recycle slot for the next parse.
    pub(crate) fn compact_and_recycle(&mut self) {
        if self.nodes.capacity() > self.node_count.saturating_mul(2).saturating_add(256) {
            let compact = self.nodes[..self.node_count].to_vec();
            let old = std::mem::replace(&mut self.nodes, compact);
            let owner = self.arena_owner;
            self.arena_owner = (0, 0);
            recycle_arena(old, owner, None);
        }
    }
    pub fn root(&self) -> NodeRef<'_, 'g> {
        NodeRef {
            tree: self,
            id: self.root,
        }
    }

    pub fn walk(&self) -> TreeCursor<'_, 'g> {
        self.root().walk()
    }

    fn line_starts(&self) -> &[usize] {
        self.line_starts.get_or_init(|| {
            let mut starts = vec![0usize];
            for (idx, b) in self.source().bytes().enumerate() {
                if b == b'\n' {
                    starts.push(idx + 1);
                }
            }
            starts
        })
    }

    pub fn line_count(&self) -> usize {
        self.line_starts().len()
    }

    /// Converts a byte offset into a zero-based `(row, column)` [`Point`] in `O(log lines)`.
    pub fn point_for_byte(&self, byte: usize) -> Point {
        let clamped = byte.min(self.source().len());
        let starts = self.line_starts();
        let row = starts
            .partition_point(|&start| start <= clamped)
            .saturating_sub(1);
        Point {
            row,
            column: clamped - starts[row],
        }
    }

    /// Converts a zero-based `(row, column)` [`Point`] into a byte offset.
    pub fn byte_for_point(&self, point: Point) -> Option<usize> {
        let starts = self.line_starts();
        let line_start = *starts.get(point.row)?;
        let line_end = starts
            .get(point.row + 1)
            .map_or(self.source().len(), |&next| next.saturating_sub(1));
        let offset = line_start.checked_add(point.column)?;
        (offset <= line_end).then_some(offset)
    }

    pub fn query_kind(&self, kind: &str) -> impl Iterator<Item = NodeRef<'_, 'g>> {
        let target_symbol = self.language.symbol_for_name(kind);
        self.nodes()
            .iter()
            .enumerate()
            .filter(move |(_, node)| Some(node.symbol) == target_symbol)
            .map(move |(id, _)| NodeRef {
                tree: self,
                id: id as u32,
            })
    }

    /// Executes a compiled S-expression [`Query`] over this syntax tree in preorder.
    pub fn query<'a>(&'a self, query: &'a Query) -> Vec<QueryMatch<'a, 'g>> {
        if query.grammar_key != self.language.grammar_key()
            && query.schema_fingerprint != self.language.schema_fingerprint()
        {
            return Vec::new();
        }
        let nodes = self.nodes();
        if nodes.is_empty() || (self.root as usize) >= nodes.len() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        let mut captures = Vec::new();
        let mut eff_stack = Vec::new();
        let mut cursor = self.walk();
        let mut remaining_nodes = nodes.len();
        let use_dispatch = query.patterns.len() > 4;
        'walk: loop {
            if remaining_nodes == 0 {
                break;
            }
            remaining_nodes -= 1;
            let node_id = cursor.current;
            let Some(node) = nodes.get(node_id as usize) else {
                break;
            };
            if use_dispatch {
                let by_sym = query
                    .patterns_by_symbol
                    .get(&node.symbol)
                    .map_or(&[][..], Vec::as_slice);
                let any_named = if node.flags & NODE_NAMED != 0 {
                    query.any_named_patterns.as_slice()
                } else {
                    &[]
                };
                let (mut si, mut ai) = (0usize, 0usize);
                while let Some(pattern_index) =
                    next_pattern_match(by_sym, any_named, &mut si, &mut ai)
                {
                    let pattern = &query.patterns[pattern_index];
                    if query.match_node(self, node_id, pattern, &mut captures, &mut eff_stack) {
                        if matches.len() >= MAX_QUERY_MATCHES {
                            break 'walk;
                        }
                        matches.push(QueryMatch {
                            pattern_index,
                            root: NodeRef {
                                tree: self,
                                id: node_id,
                            },
                            captures: std::mem::take(&mut captures),
                        });
                    }
                }
            } else {
                for (pattern_index, pattern) in query.patterns.iter().enumerate() {
                    if query.match_node(self, node_id, pattern, &mut captures, &mut eff_stack) {
                        if matches.len() >= MAX_QUERY_MATCHES {
                            break 'walk;
                        }
                        matches.push(QueryMatch {
                            pattern_index,
                            root: NodeRef {
                                tree: self,
                                id: node_id,
                            },
                            captures: std::mem::take(&mut captures),
                        });
                    }
                }
            }
            if !cursor.step_preorder() {
                break;
            }
        }
        matches
    }

    pub fn source(&self) -> &str {
        self.source.as_deref().map_or("", String::as_str)
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes[..self.node_count]
    }

    pub fn statistics(&self) -> Statistics {
        self.statistics
    }

    pub fn errors(&self) -> impl Iterator<Item = NodeRef<'_, 'g>> {
        self.nodes()
            .iter()
            .enumerate()
            .filter(|(_, node)| node.flags & NODE_ERROR != 0 && node.symbol == abi::ERROR)
            .map(|(id, _)| NodeRef {
                tree: self,
                id: id as u32,
            })
    }

    /// Format all nodes without recursion, including anonymous punctuation.
    pub fn sexp(&self) -> String {
        use std::fmt::Write;
        let nodes = self.nodes();
        if nodes.is_empty() || (self.root as usize) >= nodes.len() {
            return String::new();
        }
        let mut output =
            String::with_capacity(nodes.len().saturating_mul(4).min(MAX_SEXP_PREALLOC_BYTES));
        let mut pending = vec![(self.root, false)];
        let mut children = Vec::new();
        let mut remaining_opens = nodes.len();
        let mut remaining_children = nodes.len();
        while let Some((id, close)) = pending.pop() {
            if close {
                output.push(')');
                continue;
            }
            if remaining_opens == 0 {
                continue;
            }
            let Some(node) = nodes.get(id as usize) else {
                continue;
            };
            remaining_opens -= 1;
            if !output.is_empty() && !output.ends_with('(') {
                output.push(' ');
            }
            output.push('(');
            let name = self.language.symbol_name(node.symbol).unwrap_or("?");
            if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                output.push_str(name);
            } else {
                let _ = write!(output, "{name:?}");
            }
            pending.push((id, true));
            children.clear();
            let mut child = node.first_child;
            while child != abi::NONE && remaining_children > 0 {
                let Some(child_node) = nodes.get(child as usize) else {
                    break;
                };
                remaining_children -= 1;
                children.push(child);
                child = child_node.next_sibling;
            }
            pending.extend(children.iter().rev().map(|&id| (id, false)));
        }
        output
    }
}

#[derive(Clone, Copy)]
pub struct NodeRef<'t, 'g> {
    pub(crate) tree: &'t Tree<'g>,
    pub(crate) id: u32,
}

impl<'t, 'g> NodeRef<'t, 'g> {
    pub fn id(self) -> u32 {
        self.id
    }

    pub fn data(self) -> &'t Node {
        &self.tree.nodes[self.id as usize]
    }

    pub fn kind(self) -> &'g str {
        self.tree
            .language
            .symbol_name(self.data().symbol)
            .unwrap_or("?")
    }

    pub fn byte_range(self) -> std::ops::Range<usize> {
        self.data().start_byte as usize..self.data().end_byte as usize
    }

    pub fn start_position(self) -> Point {
        self.tree.point_for_byte(self.data().start_byte as usize)
    }

    pub fn end_position(self) -> Point {
        self.tree.point_for_byte(self.data().end_byte as usize)
    }

    /// Error tokens can cover part of a UTF-8 code point, so text is byte-oriented.
    pub fn text(self) -> &'t [u8] {
        &self.tree.source().as_bytes()[self.byte_range()]
    }

    pub fn is_named(self) -> bool {
        self.data().flags & NODE_NAMED != 0
    }

    pub fn has_error(self) -> bool {
        self.data().flags & (NODE_ERROR | NODE_HAS_ERROR) != 0
    }

    pub fn parent(self) -> Option<Self> {
        self.relative(self.data().parent)
    }

    pub fn next_sibling(self) -> Option<Self> {
        self.relative(self.data().next_sibling)
    }

    pub fn next_named_sibling(self) -> Option<Self> {
        let mut cur = self.next_sibling();
        let mut remaining = self.tree.node_count;
        while let Some(node) = cur {
            if remaining == 0 || (node.id as usize) >= self.tree.node_count {
                return None;
            }
            remaining -= 1;
            if node.is_named() {
                return Some(node);
            }
            cur = node.next_sibling();
        }
        None
    }

    pub fn walk(self) -> TreeCursor<'t, 'g> {
        TreeCursor {
            tree: self.tree,
            current: self.id,
            root: self.id,
            depth: 0,
        }
    }

    /// Returns the smallest descendant node that spans `start..end`.
    pub fn descendant_for_byte_range(self, start: usize, end: usize) -> Self {
        let end = end.max(start);
        if (self.id as usize) >= self.tree.node_count {
            return self;
        }
        let mut best = self;
        let mut best_span = self.byte_range().len();
        let mut cursor = self.walk();
        let mut remaining = self.tree.node_count;
        loop {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
            let current = cursor.node();
            if (current.id as usize) >= self.tree.node_count {
                break;
            }
            let range = current.byte_range();
            if range.start <= start && end <= range.end {
                let span = range.len();
                if span <= best_span {
                    best = current;
                    best_span = span;
                }
                if cursor.goto_first_child() {
                    continue;
                }
            } else if range.start > start && !cursor.goto_parent() {
                // Siblings are ordered by source byte offset; skip remaining siblings at this level.
                break;
            }
            if cursor.depth() == 0 {
                break;
            }
            if cursor.goto_next_sibling() {
                continue;
            }
            while cursor.goto_parent() {
                if cursor.goto_next_sibling() {
                    break;
                }
            }
            if cursor.depth() == 0 {
                break;
            }
        }
        best
    }

    /// Returns the smallest named descendant node that spans `start..end`.
    pub fn named_descendant_for_byte_range(self, start: usize, end: usize) -> Self {
        let mut node = self.descendant_for_byte_range(start, end);
        if (node.id as usize) >= self.tree.node_count {
            return node;
        }
        let mut remaining = self.tree.node_count;
        while !node.is_named() && node.id != self.id && remaining > 0 {
            remaining -= 1;
            let Some(parent) = node.parent() else {
                break;
            };
            if (parent.id as usize) >= self.tree.node_count {
                break;
            }
            node = parent;
        }
        node
    }

    pub fn children(self) -> Children<'t, 'g> {
        let node = if (self.id as usize) < self.tree.node_count {
            self.relative(self.data().first_child)
        } else {
            None
        };
        Children {
            node,
            remaining: self.tree.node_count,
        }
    }

    pub fn named_children(self) -> impl Iterator<Item = Self> {
        self.children().filter(|child| child.is_named())
    }

    pub fn child(self, index: u32) -> Option<Self> {
        // The tree owns the immutable arena for the duration of this call.
        let nodes = self.tree.nodes();
        self.relative(unsafe {
            abi::ironoak_node_child(nodes.as_ptr(), nodes.len() as u32, self.id, index)
        })
    }

    fn relative(self, id: u32) -> Option<Self> {
        (id != abi::NONE).then_some(Self {
            tree: self.tree,
            id,
        })
    }
}

pub struct Children<'t, 'g> {
    node: Option<NodeRef<'t, 'g>>,
    remaining: usize,
}

impl<'t, 'g> Iterator for Children<'t, 'g> {
    type Item = NodeRef<'t, 'g>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            self.node = None;
            return None;
        }
        let node = self.node?;
        if (node.id as usize) >= node.tree.node_count {
            self.node = None;
            return None;
        }
        self.remaining -= 1;
        self.node = node.relative(node.data().next_sibling);
        Some(node)
    }
}

/// Zero-allocation cursor over the flat arena of a [`Tree`].
#[derive(Clone, Copy)]
pub struct TreeCursor<'t, 'g> {
    tree: &'t Tree<'g>,
    current: u32,
    root: u32,
    depth: u32,
}

impl<'t, 'g> TreeCursor<'t, 'g> {
    pub fn node(&self) -> NodeRef<'t, 'g> {
        NodeRef {
            tree: self.tree,
            id: self.current,
        }
    }

    pub fn depth(&self) -> u32 {
        self.depth
    }

    pub fn reset(&mut self, node: NodeRef<'t, 'g>) {
        self.tree = node.tree;
        self.current = node.id;
        self.root = node.id;
        self.depth = 0;
    }

    pub fn goto_first_child(&mut self) -> bool {
        let nodes = self.tree.nodes();
        if self.depth as usize >= nodes.len() {
            return false;
        }
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let child = cur.first_child;
        if child == abi::NONE || (child as usize) >= nodes.len() {
            return false;
        }
        self.current = child;
        self.depth += 1;
        true
    }

    pub fn goto_first_named_child(&mut self) -> bool {
        let nodes = self.tree.nodes();
        if self.depth as usize >= nodes.len() {
            return false;
        }
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let mut child = cur.first_child;
        let mut remaining = nodes.len();
        while child != abi::NONE && remaining > 0 {
            remaining -= 1;
            let Some(data) = nodes.get(child as usize) else {
                return false;
            };
            if data.flags & NODE_NAMED != 0 {
                self.current = child;
                self.depth += 1;
                return true;
            }
            child = data.next_sibling;
        }
        false
    }

    pub fn goto_first_child_for_byte(&mut self, byte: usize) -> Option<u32> {
        let nodes = self.tree.nodes();
        if self.depth as usize >= nodes.len() {
            return None;
        }
        let cur = nodes.get(self.current as usize)?;
        let mut child = cur.first_child;
        let mut index = 0u32;
        let mut remaining = nodes.len();
        while child != abi::NONE && remaining > 0 {
            remaining -= 1;
            let data = nodes.get(child as usize)?;
            if data.end_byte as usize > byte {
                self.current = child;
                self.depth += 1;
                return Some(index);
            }
            child = data.next_sibling;
            index += 1;
        }
        None
    }

    pub fn goto_next_sibling(&mut self) -> bool {
        if self.depth == 0 {
            return false;
        }
        let nodes = self.tree.nodes();
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let sibling = cur.next_sibling;
        if sibling == abi::NONE || (sibling as usize) >= nodes.len() {
            return false;
        }
        self.current = sibling;
        true
    }

    pub fn goto_next_named_sibling(&mut self) -> bool {
        if self.depth == 0 {
            return false;
        }
        let nodes = self.tree.nodes();
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let mut sibling = cur.next_sibling;
        let mut remaining = nodes.len();
        while sibling != abi::NONE && remaining > 0 {
            remaining -= 1;
            let Some(data) = nodes.get(sibling as usize) else {
                return false;
            };
            if data.flags & NODE_NAMED != 0 {
                self.current = sibling;
                return true;
            }
            sibling = data.next_sibling;
        }
        false
    }

    pub fn goto_parent(&mut self) -> bool {
        if self.depth == 0 || self.current == self.root {
            return false;
        }
        let nodes = self.tree.nodes();
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let parent = cur.parent;
        if parent == abi::NONE || (parent as usize) >= nodes.len() {
            return false;
        }
        self.current = parent;
        self.depth -= 1;
        true
    }

    /// Advances to the next node in preorder traversal within the cursor's root subtree.
    pub fn step_preorder(&mut self) -> bool {
        if self.goto_first_child() || self.goto_next_sibling() {
            return true;
        }
        while self.goto_parent() {
            if self.goto_next_sibling() {
                return true;
            }
        }
        false
    }
}
