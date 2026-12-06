use ironoak::{Language, Limits, Parser, Tree};
use ironoak_abi::NONE;

pub fn assert_tree(tree: &Tree<'_>) {
    let nodes = tree.nodes();
    assert!(!nodes.is_empty());
    let root = tree.root();
    assert!(matches!(
        root.kind(),
        "document"
            | "source_file"
            | "config_file"
            | "module"
            | "program"
            | "translation_unit"
            | "compilation_unit"
    ));
    assert_eq!(root.byte_range(), 0..tree.source().len());
    assert!(root.parent().is_none());
    let mut visited = vec![false; nodes.len()];
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        assert!(
            !visited[node.id() as usize],
            "node cycle or duplicate child"
        );
        visited[node.id() as usize] = true;
        let range = node.byte_range();
        assert!(range.start <= range.end);
        assert!(range.end <= tree.source().len());
        let children: Vec<_> = node.children().collect();
        let mut previous_end = range.start;
        for (index, child) in children.iter().enumerate() {
            assert_eq!(child.parent().unwrap().id(), node.id());
            if children.len() <= 64 {
                assert_eq!(node.child(index as u32).unwrap().id(), child.id());
            }
            assert!(
                child.byte_range().start >= previous_end,
                "overlapping children in {}: child {} {:?}, previous end {}, source {:?}",
                node.kind(),
                child.kind(),
                child.byte_range(),
                previous_end,
                tree.source()
            );
            assert!(child.byte_range().end <= range.end);
            previous_end = child.byte_range().end;
        }
        if children.len() > 64 {
            for index in [0, children.len() / 2, children.len() - 1] {
                assert_eq!(node.child(index as u32).unwrap().id(), children[index].id());
            }
        }
        assert!(node.child(children.len() as u32).is_none());
        assert_eq!(
            node.data().last_child,
            children.last().map_or(NONE, |n| n.id())
        );
        pending.extend(children);
    }
    assert!(visited.iter().all(|&seen| seen), "unreachable arena node");

    // Verify TreeCursor preorder walk visits every arena node exactly once.
    let mut cursor = tree.walk();
    let mut cursor_seen = vec![false; nodes.len()];
    let mut cursor_count = 0usize;
    loop {
        let id = cursor.node().id() as usize;
        assert!(!cursor_seen[id], "TreeCursor visited node {id} twice");
        cursor_seen[id] = true;
        cursor_count += 1;
        if cursor.goto_first_child() {
            continue;
        }
        if cursor.goto_next_sibling() {
            continue;
        }
        let mut advanced = false;
        while cursor.goto_parent() {
            if cursor.goto_next_sibling() {
                advanced = true;
                break;
            }
        }
        if !advanced {
            break;
        }
    }
    assert_eq!(
        cursor_count,
        nodes.len(),
        "TreeCursor visited {cursor_count} nodes, arena has {}",
        nodes.len()
    );
}

#[allow(dead_code)]
pub fn assert_capacity_guards(language: Language<'_>, source: &str) {
    for limits in [
        Limits {
            nodes: 4,
            stack: 1024,
            tokens: 1024,
        },
        Limits {
            nodes: 1024,
            stack: 2,
            tokens: 1024,
        },
        Limits {
            nodes: 1024,
            stack: 1024,
            tokens: 4,
        },
    ] {
        let mut parser = Parser::with_limits(language, limits);
        assert!(
            parser.parse(source).is_err(),
            "expected capacity error for tight limits {limits:?}"
        );
    }

    // Confirm normal parsing remains completely clean after capacity rejections.
    let tree = Parser::new(language).parse(source).unwrap();
    assert_tree(&tree);
}
