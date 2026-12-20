//! C FFI entry points exported by `ironoak` (kept synchronized with `include/ironoak.h`).

use std::slice;

use ironoak_abi as abi;

use crate::{Error, Language, Node, Parser, Tree};

/// Returns a pointer to a built-in language's immutable ABI grammar descriptor, or null if unknown.
///
/// # Safety
/// `name_ptr` must reference `name_len` readable bytes when `name_len > 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_language_builtin(
    name_ptr: *const u8,
    name_len: usize,
) -> *const abi::Grammar {
    if name_ptr.is_null() || name_len > isize::MAX as usize {
        return std::ptr::null();
    }
    let bytes = if name_len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(name_ptr, name_len) }
    };
    let Ok(name) = str::from_utf8(bytes) else {
        return std::ptr::null();
    };
    Language::by_name(name).map_or(std::ptr::null(), |lang| lang.grammar.as_raw_ptr())
}

/// Creates a new heap-allocated [`Parser`] for the given ABI 1–5 grammar descriptor.
/// Returns null if the grammar descriptor is null, misaligned, or fails table validation.
///
/// # Safety
/// `grammar` must point to a valid, immutable grammar descriptor matching its `abi_version`
/// (`Grammar` for v1, `ModeGrammar` for v2, `ContextGrammar` for v3, `AmbiguityGrammar` for v4,
/// `PrefixGrammar` for v5) that outlives the returned parser and all trees it produces.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_new(grammar: *const abi::Grammar) -> *mut Parser<'static> {
    if grammar.is_null() || !grammar.is_aligned() {
        return std::ptr::null_mut();
    }
    if let Some(builtin) = Language::builtin_by_raw_ptr(grammar) {
        return Box::into_raw(Box::new(Parser::new(builtin)));
    }
    // Read abi_version via raw field projection without forming an 88-byte `&Grammar`
    // reference so upcasts to ABI 2–5 outer structs retain full pointer provenance.
    let abi_version = unsafe { std::ptr::addr_of!((*grammar).abi_version).read() };
    let language = unsafe {
        match abi_version {
            abi::ABI_VERSION => Language::from_raw(&*grammar),
            abi::MODE_ABI_VERSION => {
                let ptr = grammar.cast::<abi::ModeGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_mode_raw(&*ptr)
            }
            abi::CONTEXT_ABI_VERSION => {
                let ptr = grammar.cast::<abi::ContextGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_context_raw(&*ptr)
            }
            abi::AMBIGUITY_ABI_VERSION => {
                let ptr = grammar.cast::<abi::AmbiguityGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_ambiguity_raw(&*ptr)
            }
            abi::PREFIX_ABI_VERSION => {
                let ptr = grammar.cast::<abi::PrefixGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_prefix_raw(&*ptr)
            }
            _ => Err(Error("unsupported grammar ABI version".into())),
        }
    };
    match language {
        Ok(lang) => Box::into_raw(Box::new(Parser::new(lang))),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees a [`Parser`] created by [`ironoak_parser_new`].
///
/// # Safety
/// `parser` must be either null or a valid pointer returned by [`ironoak_parser_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_free(parser: *mut Parser<'static>) {
    if !parser.is_null() {
        drop(unsafe { Box::from_raw(parser) });
    }
}

/// Parses UTF-8 `source_ptr[..source_len]` using `parser`, returning a heap-allocated [`Tree`] or null on error.
///
/// # Safety
/// `parser` must be a valid pointer from [`ironoak_parser_new`], and `source_ptr` must reference `source_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_parse(
    parser: *mut Parser<'static>,
    source_ptr: *const u8,
    source_len: usize,
) -> *mut Tree<'static> {
    if parser.is_null()
        || (source_ptr.is_null() && source_len > 0)
        || source_len > u32::MAX as usize
    {
        return std::ptr::null_mut();
    }
    let bytes = if source_len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(source_ptr, source_len) }
    };
    let Ok(source) = str::from_utf8(bytes) else {
        return std::ptr::null_mut();
    };
    let parser_ref = unsafe { &mut *parser };
    match parser_ref.parse(source) {
        Ok(tree) => Box::into_raw(Box::new(tree)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Incrementally reparses UTF-8 `source_ptr[..source_len]` after `edit`, returning a new [`Tree`] or null on error.
///
/// # Safety
/// `parser` and `edit` must be valid non-null pointers, and `source_ptr` must reference `source_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_reparse(
    parser: *mut Parser<'static>,
    source_ptr: *const u8,
    source_len: usize,
    edit: *const abi::Edit,
) -> *mut Tree<'static> {
    if parser.is_null()
        || edit.is_null()
        || !edit.is_aligned()
        || (source_ptr.is_null() && source_len > 0)
        || source_len > u32::MAX as usize
    {
        return std::ptr::null_mut();
    }
    let bytes = if source_len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(source_ptr, source_len) }
    };
    let Ok(source) = str::from_utf8(bytes) else {
        return std::ptr::null_mut();
    };
    let parser_ref = unsafe { &mut *parser };
    let edit_val = unsafe { *edit };
    match parser_ref.reparse(source, edit_val) {
        Ok(tree) => Box::into_raw(Box::new(tree)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees a [`Tree`] returned by [`ironoak_parser_parse`] or [`ironoak_parser_reparse`].
///
/// # Safety
/// `tree` must be null or a valid pointer returned by [`ironoak_parser_parse`] / [`ironoak_parser_reparse`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_free(tree: *mut Tree<'static>) {
    if !tree.is_null() {
        drop(unsafe { Box::from_raw(tree) });
    }
}

/// Returns the root node index of `tree`, or `ironoak_abi::NONE` if `tree` is null.
///
/// # Safety
/// `tree` must be null or a valid pointer to a [`Tree`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_root(tree: *const Tree<'static>) -> u32 {
    if tree.is_null() {
        return abi::NONE;
    }
    unsafe { (*tree).root }
}

/// Returns a pointer to the contiguous [`Node`] arena of `tree` and writes the node count to `count_out` (if non-null and aligned).
///
/// # Safety
/// `tree` must be null or a valid, properly aligned pointer to a [`Tree`]. `count_out`, if non-null and aligned, must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_nodes(
    tree: *const Tree<'static>,
    count_out: *mut u32,
) -> *const Node {
    if tree.is_null() || !tree.is_aligned() {
        if !count_out.is_null() && count_out.is_aligned() {
            unsafe { *count_out = 0 };
        }
        return std::ptr::null();
    }
    let t = unsafe { &*tree };
    let nodes = t.nodes();
    if !count_out.is_null() && count_out.is_aligned() {
        unsafe { *count_out = nodes.len() as u32 };
    }
    nodes.as_ptr()
}

/// Returns `true` if `tree` is null, unaligned, has an out-of-bounds root, or its root node contains syntax errors.
///
/// # Safety
/// `tree` must be null or a valid, properly aligned pointer to a [`Tree`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_has_error(tree: *const Tree<'static>) -> bool {
    if tree.is_null() || !tree.is_aligned() {
        return true;
    }
    let t = unsafe { &*tree };
    let root = t.root as usize;
    if root >= t.node_count || root >= t.nodes.len() {
        return true;
    }
    t.root().has_error()
}

/// Resolves `byte` into zero-based `(row, column)` coordinates and writes them to `row_out` and `col_out` (if non-null and aligned).
///
/// # Safety
/// `tree` must be null or a valid, properly aligned pointer to a [`Tree`], and `row_out` / `col_out` (if non-null and aligned) must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_point_for_byte(
    tree: *const Tree<'static>,
    byte: usize,
    row_out: *mut usize,
    col_out: *mut usize,
) {
    if tree.is_null() || !tree.is_aligned() {
        if !row_out.is_null() && row_out.is_aligned() {
            unsafe { *row_out = 0 };
        }
        if !col_out.is_null() && col_out.is_aligned() {
            unsafe { *col_out = 0 };
        }
        return;
    }
    let point = unsafe { (*tree).point_for_byte(byte) };
    if !row_out.is_null() && row_out.is_aligned() {
        unsafe { *row_out = point.row };
    }
    if !col_out.is_null() && col_out.is_aligned() {
        unsafe { *col_out = point.column };
    }
}
