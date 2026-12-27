//! Workspace-relative `ImportTarget` and `CallTarget` resolution.

use std::collections::{HashMap, HashSet};

use crate::model::{
    CallId, CallSite, CallTarget, FileId, FileIr, Import, ImportId, ImportKind, ImportTarget,
    ImportedName, Symbol, SymbolId, SymbolKind, Visibility,
};

pub(crate) const MAX_AMBIGUOUS_CANDIDATES: usize = 32;

pub(crate) struct ResolvedIndices {
    pub(crate) symbols_by_name: HashMap<String, Vec<(FileId, SymbolId)>>,
    pub(crate) calls_by_callee: HashMap<String, Vec<(FileId, CallId)>>,
    pub(crate) import_targets: HashMap<(FileId, ImportId), ImportTarget>,
    pub(crate) call_targets: HashMap<(FileId, CallId), CallTarget>,
    pub(crate) resolved_callers_by_sym: HashMap<(FileId, SymbolId), Vec<(FileId, CallId)>>,
}

fn split_field_chain(recv: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let bytes = recv.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"->") || bytes[i..].starts_with(b"?.") {
            let seg = recv[start..i].trim();
            if !seg.is_empty() {
                parts.push(seg);
            }
            i += 2;
            start = i;
        } else if bytes[i] == b'.' {
            let seg = recv[start..i].trim();
            if !seg.is_empty() {
                parts.push(seg);
            }
            i += 1;
            start = i;
        } else {
            i += 1;
        }
    }
    let tail = recv[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn has_implicit_this(lang: &str) -> bool {
    matches!(
        lang,
        "java" | "csharp" | "cpp" | "kotlin" | "swift" | "ruby"
    )
}

pub(crate) fn build_workspace_indices(files: &[FileIr]) -> ResolvedIndices {
    let mut symbols_by_name: HashMap<String, Vec<(FileId, SymbolId)>> = HashMap::new();
    let mut calls_by_callee: HashMap<String, Vec<(FileId, CallId)>> = HashMap::new();
    let mut import_targets: HashMap<(FileId, ImportId), ImportTarget> = HashMap::new();
    let mut call_targets: HashMap<(FileId, CallId), CallTarget> = HashMap::new();
    let mut resolved_callers_by_sym: HashMap<(FileId, SymbolId), Vec<(FileId, CallId)>> =
        HashMap::new();

    for file in files {
        for sym in &file.symbols {
            symbols_by_name
                .entry(sym.name.clone())
                .or_default()
                .push((file.file, sym.id));
        }
        for call in &file.calls {
            calls_by_callee
                .entry(call.callee_name.clone())
                .or_default()
                .push((file.file, call.id));
        }
    }

    let path_index = PathIndex::build(files);
    let file_pos_by_id: HashMap<FileId, usize> =
        files.iter().enumerate().map(|(i, f)| (f.file, i)).collect();

    // Phase 1: Resolve every (FileId, ImportId) -> ImportTarget.
    for file in files {
        let meta = path_index.meta_for(file.file);
        for imp in &file.imports {
            let target = resolve_import(&path_index, file, meta, imp);
            import_targets.insert((file.file, imp.id), target);
        }
    }

    // Phase 2: Resolve every (FileId, CallId) -> CallTarget and populate reverse caller map.
    // Pre-index (parent_name, sym_name) -> callables for O(1) receiver narrowing on huge workspaces.
    let mut symbols_by_parent: HashMap<(&str, &str), Vec<(FileId, SymbolId)>> = HashMap::new();
    for file in files {
        for sym in &file.symbols {
            if !is_primary_callable(sym.kind) && !is_secondary_callable(sym.kind) {
                continue;
            }
            if let Some(pid) = sym.parent
                && let Some(parent) = file.symbol(pid)
            {
                let entry = symbols_by_parent
                    .entry((parent.name.as_str(), sym.name.as_str()))
                    .or_default();
                if entry.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    entry.push((file.file, sym.id));
                }
            } else {
                for sep in ["::", "."] {
                    if let Some((prefix, _)) = sym.qualified_name.rsplit_once(sep) {
                        let leaf_parent = prefix.rsplit(sep).next().unwrap_or(prefix);
                        if !leaf_parent.is_empty() {
                            let entry = symbols_by_parent
                                .entry((leaf_parent, sym.name.as_str()))
                                .or_default();
                            if entry.len() <= MAX_AMBIGUOUS_CANDIDATES {
                                entry.push((file.file, sym.id));
                            }
                        }
                        break;
                    }
                }
            }
        }
    }

    let mut workspace_types: HashSet<&str> = HashSet::new();
    let mut field_types: HashMap<(&str, &str), Option<String>> = HashMap::new();
    for file in files {
        for sym in &file.symbols {
            if is_type_kind(sym.kind) {
                workspace_types.insert(sym.name.as_str());
            } else if sym.kind == SymbolKind::Field
                && let Some(pid) = sym.parent
                && let Some(parent) = file.symbol(pid)
                && let Some(ref raw_ty) = sym.return_type
                && let Some(ty) = crate::extract::extract_leaf_type_name(raw_ty)
            {
                match field_types.entry((parent.name.as_str(), sym.name.as_str())) {
                    std::collections::hash_map::Entry::Vacant(v) => {
                        v.insert(Some(ty));
                    }
                    std::collections::hash_map::Entry::Occupied(mut o) => {
                        if o.get().as_deref() != Some(ty.as_str()) {
                            o.insert(None);
                        }
                    }
                }
            }
        }
    }

    let resolver = Resolver {
        files,
        file_pos_by_id: &file_pos_by_id,
        symbols_by_name: &symbols_by_name,
        symbols_by_parent: &symbols_by_parent,
        workspace_types: &workspace_types,
        field_types: &field_types,
        import_targets: &import_targets,
        path_index: &path_index,
    };
    for file in files {
        let meta = path_index.meta_for(file.file);
        let mut scope_file_set: HashSet<FileId> = HashSet::new();
        let mut scope_files: Vec<FileId> = Vec::new();
        let mut imports_by_local: HashMap<&str, (usize, &Import, &ImportedName)> = HashMap::new();
        let mut imp_order = 0usize;
        for imp in &file.imports {
            let qualifies = imp.kind == ImportKind::Include
                || imp.kind == ImportKind::Using
                || imp.names.iter().any(|n| n.is_wildcard && n.alias.is_none());
            if qualifies
                && let Some(ImportTarget::Internal(targets)) =
                    import_targets.get(&(file.file, imp.id))
            {
                for &fid in targets {
                    if fid != file.file && scope_file_set.insert(fid) {
                        scope_files.push(fid);
                    }
                }
            }
            if imp.kind != ImportKind::Include {
                for n in &imp.names {
                    if !(n.is_wildcard && n.alias.is_none()) {
                        let local = n.alias.as_deref().unwrap_or(&n.name);
                        imports_by_local.entry(local).or_insert((imp_order, imp, n));
                        imp_order += 1;
                    }
                }
            }
        }
        let mut file_types: HashSet<&str> = HashSet::new();
        let mut file_symbols_by_name: HashMap<&str, Vec<&Symbol>> = HashMap::new();
        for sym in &file.symbols {
            if is_type_kind(sym.kind) {
                file_types.insert(sym.name.as_str());
            }
            file_symbols_by_name
                .entry(sym.name.as_str())
                .or_default()
                .push(sym);
        }
        let mut local_binding_types: HashMap<(Option<SymbolId>, &str), &str> = HashMap::new();
        for b in &file.bindings {
            if let Some(ref ty) = b.declared_type {
                local_binding_types
                    .entry((b.enclosing_symbol, b.name.as_str()))
                    .or_insert(ty.as_str());
            }
        }
        let file_idx = FileCallIndex {
            scope_files: &scope_files,
            scope_file_set: &scope_file_set,
            imports_by_local: &imports_by_local,
            types: &file_types,
            symbols_by_name: &file_symbols_by_name,
            local_binding_types: &local_binding_types,
        };
        for call in &file.calls {
            let target = resolver.resolve_call(file, meta, &file_idx, call);
            match &target {
                CallTarget::Internal(tf, ts) => {
                    resolved_callers_by_sym
                        .entry((*tf, *ts))
                        .or_default()
                        .push((file.file, call.id));
                }
                CallTarget::Ambiguous(cands) => {
                    for &(tf, ts) in cands {
                        resolved_callers_by_sym
                            .entry((tf, ts))
                            .or_default()
                            .push((file.file, call.id));
                    }
                }
                CallTarget::External { .. } => {}
            }
            call_targets.insert((file.file, call.id), target);
        }
    }

    ResolvedIndices {
        symbols_by_name,
        calls_by_callee,
        import_targets,
        call_targets,
        resolved_callers_by_sym,
    }
}

// =============================================================================
// Workspace-relative ImportTarget & CallTarget Resolution
// =============================================================================

struct FileMeta {
    norm_path: String,
    dir_path: String,
    language: &'static str,
    rust_crate_root: Option<String>,
}

#[derive(Default)]
struct RustCrateEntry {
    crate_dirs: Vec<String>,
    lib_rs: Option<FileId>,
}

struct PathIndex {
    metas: HashMap<FileId, FileMeta>,
    lang_by_id: HashMap<FileId, &'static str>,
    by_exact: HashMap<String, Vec<FileId>>,
    by_exact_suffix: HashMap<String, Vec<FileId>>,
    by_stem: HashMap<String, Vec<FileId>>,
    by_stem_suffix: HashMap<String, Vec<FileId>>,
    by_stem_ci: HashMap<String, Vec<FileId>>,
    by_stem_suffix_ci: HashMap<String, Vec<FileId>>,
    by_dir: HashMap<String, Vec<FileId>>,
    by_dir_suffix: HashMap<String, Vec<FileId>>,
    by_module_symbol: HashMap<String, Vec<FileId>>,
    rust_crates: HashMap<String, RustCrateEntry>,
}

impl PathIndex {
    fn build(files: &[FileIr]) -> Self {
        let mut idx = Self {
            metas: HashMap::with_capacity(files.len()),
            lang_by_id: HashMap::with_capacity(files.len()),
            by_exact: HashMap::new(),
            by_exact_suffix: HashMap::new(),
            by_stem: HashMap::new(),
            by_stem_suffix: HashMap::new(),
            by_stem_ci: HashMap::new(),
            by_stem_suffix_ci: HashMap::new(),
            by_dir: HashMap::new(),
            by_dir_suffix: HashMap::new(),
            by_module_symbol: HashMap::new(),
            rust_crates: HashMap::new(),
        };

        // First pass: collect Rust crate names declared in Cargo.toml (`[package]` / `[lib]`).
        let mut cargo_crate_names: HashMap<String, Vec<String>> = HashMap::new();
        for file in files {
            if file.language != "toml" {
                continue;
            }
            let norm = normalize_rel_path(&file.path);
            if norm != "Cargo.toml" && !norm.ends_with("/Cargo.toml") {
                continue;
            }
            let dir = parent_dir(&norm);
            let crate_dir = if dir.is_empty() {
                "src".to_string()
            } else {
                format!("{dir}/src")
            };
            let mut blocks: Vec<&Symbol> = file
                .symbols
                .iter()
                .filter(|s| s.kind == SymbolKind::Block)
                .collect();
            blocks.sort_by_key(|s| s.span.start_byte);
            for section in ["package", "lib"] {
                let Some(pos) = blocks.iter().position(|b| b.name == section) else {
                    continue;
                };
                let start = blocks[pos].span.start_byte;
                let end = blocks
                    .iter()
                    .skip(pos + 1)
                    .find(|b| b.span.start_byte > start)
                    .map_or(u32::MAX, |b| b.span.start_byte);
                if let Some(binding) = file.bindings.iter().find(|b| {
                    b.name == "name" && b.span.start_byte >= start && b.span.start_byte < end
                }) {
                    let raw = binding
                        .rhs_literal
                        .as_deref()
                        .unwrap_or(binding.rhs_text.as_str())
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'');
                    if !raw.is_empty() {
                        let norm_name = raw.replace('-', "_");
                        let list = cargo_crate_names.entry(crate_dir.clone()).or_default();
                        if !list.contains(&norm_name) {
                            list.push(norm_name);
                        }
                    }
                }
            }
        }

        for file in files {
            let norm = normalize_rel_path(&file.path);
            let dir = parent_dir(&norm);
            let stem = strip_file_ext(&norm);
            let file_name = norm.rsplit('/').next().unwrap_or(&norm);

            let rust_crate_root = if file.language == "rust" {
                let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
                if let Some(src_pos) = segs.iter().rposition(|&s| s == "src") {
                    let crate_dir = segs[..=src_pos].join("/");
                    let is_lib_rs = segs.ends_with(&["src", "lib.rs"]);
                    let mut crate_names: Vec<String> = Vec::new();
                    if src_pos > 0 {
                        crate_names.push(segs[src_pos - 1].replace('-', "_"));
                    }
                    if let Some(declared) = cargo_crate_names.get(&crate_dir) {
                        for name in declared {
                            if !crate_names.contains(name) {
                                crate_names.push(name.clone());
                            }
                        }
                    }
                    for crate_name in crate_names {
                        let entry = idx.rust_crates.entry(crate_name).or_default();
                        if !entry.crate_dirs.contains(&crate_dir) {
                            entry.crate_dirs.push(crate_dir.clone());
                        }
                        if is_lib_rs {
                            match entry.lib_rs {
                                Some(existing) if existing <= file.file => {}
                                _ => entry.lib_rs = Some(file.file),
                            }
                        }
                    }
                    Some(crate_dir)
                } else {
                    None
                }
            } else {
                None
            };

            idx.lang_by_id.insert(file.file, file.language);
            idx.metas.insert(
                file.file,
                FileMeta {
                    norm_path: norm.clone(),
                    dir_path: dir.clone(),
                    language: file.language,
                    rust_crate_root,
                },
            );

            if !norm.is_empty() {
                push_raw(&mut idx.by_exact, norm.clone(), file.file);
                for suffix in segment_suffixes(&norm) {
                    push_raw(&mut idx.by_exact_suffix, suffix, file.file);
                }
            }

            if !stem.is_empty() {
                push_raw(&mut idx.by_stem, stem.clone(), file.file);
                push_raw(&mut idx.by_stem_ci, stem.to_ascii_lowercase(), file.file);
                for suffix in segment_suffixes(&stem) {
                    push_raw(
                        &mut idx.by_stem_suffix_ci,
                        suffix.to_ascii_lowercase(),
                        file.file,
                    );
                    push_raw(&mut idx.by_stem_suffix, suffix, file.file);
                }
            }

            // Directory-index aliases: `index.*`, `__init__.py`, `mod.rs`.
            let is_dir_index = (matches!(file.language, "javascript" | "typescript")
                && matches!(
                    file_name,
                    "index.ts"
                        | "index.tsx"
                        | "index.mts"
                        | "index.cts"
                        | "index.js"
                        | "index.jsx"
                        | "index.mjs"
                        | "index.cjs"
                        | "index.d.ts"
                ))
                || (file.language == "python" && file_name == "__init__.py")
                || (file.language == "rust" && file_name == "mod.rs");

            if is_dir_index && !dir.is_empty() {
                push_raw(&mut idx.by_stem, dir.clone(), file.file);
                push_raw(&mut idx.by_stem_ci, dir.to_ascii_lowercase(), file.file);
                for suffix in segment_suffixes(&dir) {
                    push_raw(
                        &mut idx.by_stem_suffix_ci,
                        suffix.to_ascii_lowercase(),
                        file.file,
                    );
                    push_raw(&mut idx.by_stem_suffix, suffix, file.file);
                }
            }

            if !dir.is_empty() {
                push_raw(&mut idx.by_dir, dir.clone(), file.file);
                for suffix in segment_suffixes(&dir) {
                    push_raw(&mut idx.by_dir_suffix, suffix, file.file);
                }
            }

            for sym in &file.symbols {
                if sym.kind == SymbolKind::Module {
                    let mod_key = normalize_module_key(&sym.qualified_name);
                    if !mod_key.is_empty() {
                        push_raw(&mut idx.by_module_symbol, mod_key, file.file);
                    }
                    let leaf_key = normalize_module_key(&sym.name);
                    if !leaf_key.is_empty() {
                        push_raw(&mut idx.by_module_symbol, leaf_key, file.file);
                    }
                }
            }
        }

        // Sort & deduplicate each bucket once in O(K log K) instead of O(K^2) Vec::contains.
        dedup_map(&mut idx.by_exact);
        dedup_map(&mut idx.by_exact_suffix);
        dedup_map(&mut idx.by_stem);
        dedup_map(&mut idx.by_stem_suffix);
        dedup_map(&mut idx.by_stem_ci);
        dedup_map(&mut idx.by_stem_suffix_ci);
        dedup_map(&mut idx.by_dir);
        dedup_map(&mut idx.by_dir_suffix);
        dedup_map(&mut idx.by_module_symbol);
        for entry in idx.rust_crates.values_mut() {
            entry.crate_dirs.sort();
            entry.crate_dirs.dedup();
        }

        idx
    }

    fn meta_for(&self, id: FileId) -> &FileMeta {
        &self.metas[&id]
    }

    fn filter_compat(&self, candidates: &[FileId], lang: &'static str) -> Vec<FileId> {
        let mut compat: Vec<FileId> = candidates
            .iter()
            .copied()
            .filter(|id| {
                self.lang_by_id
                    .get(id)
                    .is_some_and(|&l| languages_compatible(lang, l))
            })
            .collect();
        compat.sort();
        compat.dedup();
        compat
    }

    fn exact_any(&self, path: &str) -> Vec<FileId> {
        let mut out = self.by_exact.get(path).cloned().unwrap_or_default();
        out.sort();
        out.dedup();
        out
    }

    fn exact_suffix_any(&self, path: &str) -> Vec<FileId> {
        let mut out = self.by_exact_suffix.get(path).cloned().unwrap_or_default();
        out.sort();
        out.dedup();
        out
    }

    fn stem_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        self.by_stem
            .get(path)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn stem_suffix_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        self.by_stem_suffix
            .get(path)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn stem_ci_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        let low = path.to_ascii_lowercase();
        self.by_stem_ci
            .get(&low)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn stem_suffix_ci_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        let low = path.to_ascii_lowercase();
        self.by_stem_suffix_ci
            .get(&low)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn dir_compat(&self, dir: &str, lang: &'static str, exclude: FileId) -> Vec<FileId> {
        let Some(c) = self.by_dir.get(dir) else {
            return Vec::new();
        };
        let filtered = self.filter_compat(c, lang);
        exclude_self_if_others(filtered, exclude)
    }

    fn dir_suffix_compat(&self, dir: &str, lang: &'static str, exclude: FileId) -> Vec<FileId> {
        let Some(c) = self.by_dir_suffix.get(dir) else {
            return Vec::new();
        };
        let filtered = self.filter_compat(c, lang);
        exclude_self_if_others(filtered, exclude)
    }

    fn module_symbol_compat(&self, mod_key: &str, lang: &'static str) -> Vec<FileId> {
        self.by_module_symbol
            .get(mod_key)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }
}

fn push_raw(map: &mut HashMap<String, Vec<FileId>>, key: String, id: FileId) {
    map.entry(key).or_default().push(id);
}

fn dedup_map(map: &mut HashMap<String, Vec<FileId>>) {
    for ids in map.values_mut() {
        ids.sort_unstable();
        ids.dedup();
    }
}

fn exclude_self_if_others(files: Vec<FileId>, self_id: FileId) -> Vec<FileId> {
    let others: Vec<FileId> = files.iter().copied().filter(|&id| id != self_id).collect();
    if others.is_empty() { files } else { others }
}

fn languages_compatible(a: &'static str, b: &'static str) -> bool {
    if a == b {
        return true;
    }
    matches!(
        (a, b),
        ("javascript", "typescript")
            | ("typescript", "javascript")
            | ("c", "cpp")
            | ("cpp", "c")
            | ("php", "php_only")
            | ("php_only", "php")
            | ("java", "kotlin")
            | ("kotlin", "java")
    )
}

fn normalize_rel_path(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for seg in replaced.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if !parts.is_empty() && *parts.last().unwrap() != ".." {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn join_and_normalize(base_dir: &str, rel: &str) -> String {
    if base_dir.is_empty() {
        normalize_rel_path(rel)
    } else {
        normalize_rel_path(&format!("{base_dir}/{rel}"))
    }
}

fn parent_dir(norm: &str) -> String {
    match norm.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => String::new(),
    }
}

fn strip_file_ext(norm: &str) -> String {
    if let Some(base) = norm.strip_suffix(".d.ts") {
        return base.to_string();
    }
    match norm.rsplit_once('/') {
        Some((dir, file)) => match file.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => format!("{dir}/{stem}"),
            _ => norm.to_string(),
        },
        None => match norm.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_string(),
            _ => norm.to_string(),
        },
    }
}

const MAX_SEGMENT_SUFFIXES: usize = 16;

fn segment_suffixes(norm: &str) -> Vec<String> {
    let mut out = Vec::new();
    let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    let first = segs.len().saturating_sub(MAX_SEGMENT_SUFFIXES).max(1);
    for start in first..segs.len() {
        out.push(segs[start..].join("/"));
    }
    out
}

fn normalize_module_key(raw: &str) -> String {
    let s = raw.trim().trim_matches('\\').trim_matches('.');
    s.replace('\\', "/").replace("::", "/").replace('.', "/")
}

fn resolve_import(idx: &PathIndex, file: &FileIr, meta: &FileMeta, imp: &Import) -> ImportTarget {
    let module = imp.module.trim();
    if module.is_empty() {
        return ImportTarget::External;
    }

    let resolved = match file.language {
        "python" => resolve_python_import(idx, file.file, meta, imp),
        "javascript" | "typescript" => resolve_js_ts_import(idx, file.file, meta, module),
        "rust" => resolve_rust_import(idx, meta, module),
        "go" => resolve_go_import(idx, file.file, meta, module),
        "c" | "cpp" => resolve_c_include(idx, meta, module),
        "java" | "kotlin" => resolve_jvm_import(idx, file.file, meta, module),
        "csharp" => resolve_csharp_import(idx, file.file, meta, module),
        "php" | "php_only" => resolve_php_import(idx, meta, module),
        _ => resolve_generic_import(idx, file.file, meta, module),
    };

    if resolved.is_empty() {
        ImportTarget::External
    } else {
        ImportTarget::Internal(resolved)
    }
}

fn resolve_python_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    imp: &Import,
) -> Vec<FileId> {
    let module = imp.module.trim();
    let dots = module.bytes().take_while(|&b| b == b'.').count();
    let rest = &module[dots..];

    if dots > 0 {
        let mut base = meta.dir_path.clone();
        for _ in 1..dots {
            base = parent_dir(&base);
        }
        let target = if rest.is_empty() {
            base
        } else {
            let rel = rest.replace('.', "/");
            join_and_normalize(&base, &rel)
        };
        let mut found = if target.is_empty() {
            Vec::new()
        } else {
            let mut m = idx.stem_compat(&target, "python");
            if m.is_empty() {
                m = idx.dir_compat(&target, "python", self_id);
            }
            m
        };
        // For `from . import sub` or `from .pkg import sub`, also check submodule files.
        for name in &imp.names {
            if !name.is_wildcard && name.name != "*" && !name.name.is_empty() {
                let sub = join_and_normalize(&target, &name.name);
                let mut sm = idx.stem_compat(&sub, "python");
                if sm.is_empty() {
                    sm = idx.dir_compat(&sub, "python", self_id);
                }
                found.extend(sm);
            }
        }
        found.sort_unstable();
        found.dedup();
        return found;
    }

    let path = module.replace('.', "/");
    let mut found = idx.stem_compat(&path, "python");
    if found.is_empty() {
        found = idx.stem_suffix_compat(&path, "python");
    }
    if found.is_empty() {
        found = idx.dir_compat(&path, "python", self_id);
    }
    if found.is_empty() {
        found = idx.dir_suffix_compat(&path, "python", self_id);
    }
    if found.is_empty() {
        for name in &imp.names {
            if !name.is_wildcard && !name.name.contains('.') && !name.name.is_empty() {
                let sub = format!("{path}/{}", name.name);
                let mut sm = idx.stem_compat(&sub, "python");
                if sm.is_empty() {
                    sm = idx.stem_suffix_compat(&sub, "python");
                }
                found.extend(sm);
            }
        }
        found.sort_unstable();
        found.dedup();
    }
    found
}

fn resolve_js_ts_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let mod_clean = module.replace('\\', "/");
    let is_relative = mod_clean.starts_with("./")
        || mod_clean.starts_with("../")
        || mod_clean == "."
        || mod_clean == "..";

    let candidates: Vec<String> = if is_relative {
        vec![join_and_normalize(&meta.dir_path, &mod_clean)]
    } else if let Some(stripped) = mod_clean
        .strip_prefix("@/")
        .or_else(|| mod_clean.strip_prefix("~/"))
    {
        let norm = normalize_rel_path(stripped);
        vec![norm.clone(), format!("src/{norm}")]
    } else {
        vec![normalize_rel_path(&mod_clean)]
    };

    for cand in candidates {
        if cand.is_empty() {
            continue;
        }
        let exact = idx.exact_any(&cand);
        if !exact.is_empty() {
            return exact;
        }
        let stem = strip_file_ext(&cand);
        if stem != cand {
            // Handles TypeScript ESM imports written with `.js` / `.jsx` / `.mjs` / `.cjs`.
            let m = idx.stem_compat(&stem, meta.language);
            if !m.is_empty() {
                return m;
            }
        }
        let m = idx.stem_compat(&cand, meta.language);
        if !m.is_empty() {
            return m;
        }
        if is_relative {
            let dm = idx.dir_compat(&cand, meta.language, self_id);
            if !dm.is_empty() {
                return dm;
            }
        }
    }
    Vec::new()
}

fn rust_crate_context(norm_path: &str) -> (String, Vec<String>) {
    let segs: Vec<&str> = norm_path.split('/').filter(|s| !s.is_empty()).collect();
    let src_pos = segs.iter().rposition(|&s| s == "src");
    let (crate_root, rel_segs) = match src_pos {
        Some(pos) => (segs[..=pos].join("/"), &segs[pos + 1..]),
        None => (String::new(), segs.as_slice()),
    };
    let mut mod_segs: Vec<String> = rel_segs.iter().map(|s| (*s).to_string()).collect();
    if let Some(last) = mod_segs.pop() {
        let stem = last.strip_suffix(".rs").unwrap_or(&last);
        if stem != "lib" && stem != "main" && stem != "mod" {
            mod_segs.push(stem.to_string());
        }
    }
    (crate_root, mod_segs)
}

fn resolve_rust_import(idx: &PathIndex, meta: &FileMeta, module: &str) -> Vec<FileId> {
    let cleaned = module
        .trim()
        .trim_end_matches("::*")
        .trim_end_matches("::")
        .trim();
    if cleaned.is_empty() {
        return Vec::new();
    }
    let raw_segs: Vec<&str> = cleaned
        .split("::")
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "*")
        .collect();
    if raw_segs.is_empty() {
        return Vec::new();
    }

    let (crate_root, cur_mod) = rust_crate_context(&meta.norm_path);
    let anchored = matches!(raw_segs[0], "crate" | "super" | "self");

    if anchored {
        let mut target_segs: Vec<&str> = Vec::new();
        let mut i = 0usize;
        match raw_segs[0] {
            "crate" => {
                i = 1;
            }
            "self" => {
                target_segs.extend(cur_mod.iter().map(String::as_str));
                i = 1;
            }
            "super" => {
                let mut depth = cur_mod.len();
                while i < raw_segs.len() && raw_segs[i] == "super" {
                    depth = depth.saturating_sub(1);
                    i += 1;
                }
                target_segs.extend(cur_mod[..depth].iter().map(String::as_str));
            }
            _ => {}
        }
        target_segs.extend(raw_segs[i..].iter().copied());

        // Try longest matching module file, peeling trailing item/symbol segments.
        for len in (1..=target_segs.len()).rev() {
            let rel = target_segs[..len].join("/");
            let full = join_and_normalize(&crate_root, &rel);
            let m = idx.stem_compat(&full, "rust");
            if !m.is_empty() {
                return m;
            }
        }
        // Fallback to crate root `lib.rs` or `main.rs`.
        for root_file in ["lib.rs", "main.rs"] {
            let root_path = join_and_normalize(&crate_root, root_file);
            let m = idx.exact_any(&root_path);
            if !m.is_empty() {
                return m;
            }
        }
        return Vec::new();
    }

    // Non-anchored path (`mod::Item` or workspace crate `other_crate::Item`).
    let joined = raw_segs.join("/");
    let m = idx.stem_compat(&joined, "rust");
    if !m.is_empty() {
        return m;
    }
    if raw_segs.len() >= 2 {
        let parent = raw_segs[..raw_segs.len() - 1].join("/");
        let m = idx.stem_compat(&parent, "rust");
        if !m.is_empty() {
            return m;
        }
    }
    // Check workspace crate root `<crate>/src/lib.rs` (normalizing `-` and `_`) via pre-built index.
    let first_norm = raw_segs[0].replace('-', "_");
    if let Some(entry) = idx.rust_crates.get(&first_norm) {
        if raw_segs.len() >= 2 {
            for crate_dir in &entry.crate_dirs {
                for len in (2..=raw_segs.len()).rev() {
                    let candidate = format!("{}/{}", crate_dir, raw_segs[1..len].join("/"));
                    let m = idx.stem_compat(&candidate, "rust");
                    if !m.is_empty() {
                        return m;
                    }
                }
            }
        }
        if let Some(lib_fid) = entry.lib_rs {
            return vec![lib_fid];
        }
    }
    Vec::new()
}

fn resolve_rust_relative_or_crate_module(
    idx: &PathIndex,
    meta: &FileMeta,
    path: &str,
) -> Vec<FileId> {
    let segs: Vec<&str> = path.split("::").filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return Vec::new();
    }
    let (crate_root, cur_mod) = rust_crate_context(&meta.norm_path);

    // 1. Child module under current module (`universal::lower` from `src/lib.rs`).
    for len in (1..=segs.len()).rev() {
        let mut rel_parts: Vec<&str> = cur_mod.iter().map(String::as_str).collect();
        rel_parts.extend(segs[..len].iter().copied());
        let full = join_and_normalize(&crate_root, &rel_parts.join("/"));
        let m = idx.stem_compat(&full, "rust");
        if !m.is_empty() {
            return m;
        }
    }

    // 2. Sibling module under parent module (`python::extract` from `src/extract/mod.rs`).
    if !cur_mod.is_empty() {
        let parent_mod = &cur_mod[..cur_mod.len() - 1];
        for len in (1..=segs.len()).rev() {
            let mut rel_parts: Vec<&str> = parent_mod.iter().map(String::as_str).collect();
            rel_parts.extend(segs[..len].iter().copied());
            let full = join_and_normalize(&crate_root, &rel_parts.join("/"));
            let m = idx.stem_compat(&full, "rust");
            if !m.is_empty() {
                return m;
            }
        }
    }

    // 3. Workspace crate lookup (`ironoak_abi::...`, `ironoak::...`).
    let first_norm = segs[0].replace('-', "_");
    if let Some(entry) = idx.rust_crates.get(&first_norm) {
        if segs.len() >= 2 {
            for crate_dir in &entry.crate_dirs {
                for len in (2..=segs.len()).rev() {
                    let candidate = format!("{}/{}", crate_dir, segs[1..len].join("/"));
                    let m = idx.stem_compat(&candidate, "rust");
                    if !m.is_empty() {
                        return m;
                    }
                }
            }
        }
        if let Some(lib_fid) = entry.lib_rs {
            return vec![lib_fid];
        }
    }
    Vec::new()
}

fn resolve_go_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let mod_clean = module.replace('\\', "/");
    if mod_clean.starts_with("./") || mod_clean.starts_with("../") {
        let dir = join_and_normalize(&meta.dir_path, &mod_clean);
        return idx.dir_compat(&dir, "go", self_id);
    }
    let norm = normalize_rel_path(&mod_clean);
    let m = idx.dir_compat(&norm, "go", self_id);
    if !m.is_empty() {
        return m;
    }
    let ms = idx.dir_suffix_compat(&norm, "go", self_id);
    if !ms.is_empty() {
        return ms;
    }

    let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    if segs.first().is_some_and(|s| s.contains('.')) {
        // Domain-prefixed Go module path (e.g. `github.com/org/repo/pkg/auth` -> `pkg/auth`).
        if segs.len() > 3 {
            let sub = segs[3..].join("/");
            let m = idx.dir_compat(&sub, "go", self_id);
            if !m.is_empty() {
                return m;
            }
        }
        if segs.len() > 2 {
            let sub = segs[2..].join("/");
            let m = idx.dir_compat(&sub, "go", self_id);
            if !m.is_empty() {
                return m;
            }
        }
    } else if segs.len() >= 3 {
        let sub = segs[1..].join("/");
        let m = idx.dir_compat(&sub, "go", self_id);
        if !m.is_empty() {
            return m;
        }
    }
    Vec::new()
}

fn resolve_c_include(idx: &PathIndex, meta: &FileMeta, module: &str) -> Vec<FileId> {
    let rel = join_and_normalize(&meta.dir_path, module);
    if !rel.is_empty() {
        let m = idx.exact_any(&rel);
        if !m.is_empty() {
            return m;
        }
    }
    let norm = normalize_rel_path(module);
    let m = idx.exact_any(&norm);
    if !m.is_empty() {
        return m;
    }
    idx.exact_suffix_any(&norm)
}

fn resolve_jvm_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    if let Some(pkg) = module.strip_suffix(".*") {
        let dir = pkg.trim().replace('.', "/");
        let m = idx.dir_compat(&dir, meta.language, self_id);
        if !m.is_empty() {
            return m;
        }
        return idx.dir_suffix_compat(&dir, meta.language, self_id);
    }
    let path = module.trim().replace('.', "/");
    let m = idx.stem_compat(&path, meta.language);
    if !m.is_empty() {
        return m;
    }
    let ms = idx.stem_suffix_compat(&path, meta.language);
    if !ms.is_empty() {
        return ms;
    }
    if let Some((parent, _)) = path.rsplit_once('/') {
        let m = idx.stem_compat(parent, meta.language);
        if !m.is_empty() {
            return m;
        }
        let ms = idx.stem_suffix_compat(parent, meta.language);
        if !ms.is_empty() {
            return ms;
        }
        if meta.language == "kotlin" {
            let dm = idx.dir_suffix_compat(parent, meta.language, self_id);
            if !dm.is_empty() {
                return dm;
            }
        }
    }
    Vec::new()
}

fn resolve_csharp_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let key = normalize_module_key(module);
    let m = idx.module_symbol_compat(&key, meta.language);
    if !m.is_empty() {
        return m;
    }
    let dm = idx.dir_compat(&key, meta.language, self_id);
    if !dm.is_empty() {
        return dm;
    }
    let dms = idx.dir_suffix_compat(&key, meta.language, self_id);
    if !dms.is_empty() {
        return dms;
    }
    let sm = idx.stem_compat(&key, meta.language);
    if !sm.is_empty() {
        return sm;
    }
    idx.stem_suffix_compat(&key, meta.language)
}

fn resolve_php_import(idx: &PathIndex, meta: &FileMeta, module: &str) -> Vec<FileId> {
    let trimmed = module.trim().trim_start_matches('\\');
    if trimmed.contains('/') || trimmed.ends_with(".php") {
        let rel = join_and_normalize(&meta.dir_path, trimmed);
        let m = idx.exact_any(&rel);
        if !m.is_empty() {
            return m;
        }
        let norm = normalize_rel_path(trimmed);
        let m = idx.exact_any(&norm);
        if !m.is_empty() {
            return m;
        }
    }
    let path = trimmed.replace('\\', "/");
    let m = idx.stem_compat(&path, meta.language);
    if !m.is_empty() {
        return m;
    }
    let ms = idx.stem_suffix_compat(&path, meta.language);
    if !ms.is_empty() {
        return ms;
    }
    let ci = idx.stem_ci_compat(&path, meta.language);
    if !ci.is_empty() {
        return ci;
    }
    let cis = idx.stem_suffix_ci_compat(&path, meta.language);
    if !cis.is_empty() {
        return cis;
    }
    let mod_sym = idx.module_symbol_compat(&path, meta.language);
    if !mod_sym.is_empty() {
        return mod_sym;
    }
    if let Some((parent, _)) = path.rsplit_once('/') {
        let m = idx.stem_compat(parent, meta.language);
        if !m.is_empty() {
            return m;
        }
        let ci = idx.stem_ci_compat(parent, meta.language);
        if !ci.is_empty() {
            return ci;
        }
    }
    Vec::new()
}

fn resolve_generic_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let mod_clean = module.replace('\\', "/");
    if mod_clean.starts_with("./") || mod_clean.starts_with("../") {
        let rel = join_and_normalize(&meta.dir_path, &mod_clean);
        let m = idx.exact_any(&rel);
        if !m.is_empty() {
            return m;
        }
        let sm = idx.stem_compat(&rel, meta.language);
        if !sm.is_empty() {
            return sm;
        }
        return idx.dir_compat(&rel, meta.language, self_id);
    }
    let norm = normalize_rel_path(&mod_clean);
    let m = idx.exact_any(&norm);
    if !m.is_empty() {
        return m;
    }
    let sm = idx.stem_compat(&norm, meta.language);
    if !sm.is_empty() {
        return sm;
    }
    let sms = idx.stem_suffix_compat(&norm, meta.language);
    if !sms.is_empty() {
        return sms;
    }
    let key = normalize_module_key(module);
    idx.module_symbol_compat(&key, meta.language)
}

// =============================================================================
// CallTarget Resolution (Strict 3-Tier Priority)
// =============================================================================

#[inline]
fn is_primary_callable(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Function | SymbolKind::Method | SymbolKind::Macro | SymbolKind::Label
    )
}

#[inline]
fn is_secondary_callable(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Class | SymbolKind::Struct | SymbolKind::Variable | SymbolKind::Constant
    )
}

fn is_type_kind(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Class
            | SymbolKind::Struct
            | SymbolKind::Impl
            | SymbolKind::Trait
            | SymbolKind::Interface
            | SymbolKind::Enum
    )
}

fn receiver_root(recv: &str) -> &str {
    let mut end = recv.len();
    for sep in ["::", "->", "?.", "."] {
        if let Some(pos) = recv.find(sep)
            && pos < end
        {
            end = pos;
        }
    }
    recv[..end].trim()
}

fn symbol_matches_parent_name(file: &FileIr, sym: &Symbol, parent_name: &str) -> bool {
    if let Some(pid) = sym.parent
        && let Some(parent) = file.symbol(pid)
        && (parent.name == parent_name || parent.qualified_name == parent_name)
    {
        return true;
    }
    // Go methods carry `Receiver.Method` in `qualified_name` with `parent == None`.
    for sep in ["::", "."] {
        if let Some((prefix, _)) = sym.qualified_name.rsplit_once(sep)
            && (prefix == parent_name || prefix.rsplit(sep).next() == Some(parent_name))
        {
            return true;
        }
    }
    false
}

fn enclosing_type_name(file: &FileIr, enclosing_sym: Option<SymbolId>) -> Option<&str> {
    let mut cur = enclosing_sym;
    let mut hops = 0usize;
    while let Some(sid) = cur {
        if hops > 16 {
            break;
        }
        hops += 1;
        let sym = file.symbol(sid)?;
        if is_type_kind(sym.kind) {
            return Some(sym.name.as_str());
        }
        if sym.parent.is_none()
            && let Some((prefix, _)) = sym.qualified_name.rsplit_once('.')
            && !prefix.is_empty()
        {
            return Some(prefix);
        }
        cur = sym.parent;
    }
    None
}

fn callables_in_list(
    file: &FileIr,
    syms: &[&Symbol],
    parent_filter: Option<&str>,
) -> Vec<(FileId, SymbolId)> {
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    for &sym in syms {
        if let Some(pf) = parent_filter
            && !symbol_matches_parent_name(file, sym, pf)
        {
            continue;
        }
        if is_primary_callable(sym.kind) {
            primary.push((file.file, sym.id));
        } else if is_secondary_callable(sym.kind) {
            secondary.push((file.file, sym.id));
        }
    }
    if !primary.is_empty() {
        primary
    } else {
        secondary
    }
}

fn finalize_candidates(mut cands: Vec<(FileId, SymbolId)>) -> CallTarget {
    cands.sort();
    cands.dedup();
    if cands.len() > MAX_AMBIGUOUS_CANDIDATES {
        cands.truncate(MAX_AMBIGUOUS_CANDIDATES);
    }
    match cands.len() {
        0 => CallTarget::External {
            import: None,
            module: None,
        },
        1 => CallTarget::Internal(cands[0].0, cands[0].1),
        _ => CallTarget::Ambiguous(cands),
    }
}

fn collect_in_files(
    files: &[FileIr],
    file_pos_by_id: &HashMap<FileId, usize>,
    target_files: &[FileId],
    sym_name: &str,
    parent_filter: Option<&str>,
    skip_methods: bool,
) -> Vec<(FileId, SymbolId)> {
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    for &fid in target_files {
        let Some(&pos) = file_pos_by_id.get(&fid) else {
            continue;
        };
        let f = &files[pos];
        for sym in &f.symbols {
            if sym.name != sym_name {
                continue;
            }
            if skip_methods && sym.kind == SymbolKind::Method {
                continue;
            }
            if let Some(pf) = parent_filter
                && !symbol_matches_parent_name(f, sym, pf)
            {
                continue;
            }
            if is_primary_callable(sym.kind) {
                primary.push((f.file, sym.id));
                if primary.len() > MAX_AMBIGUOUS_CANDIDATES {
                    return primary;
                }
            } else if is_secondary_callable(sym.kind) && secondary.len() <= MAX_AMBIGUOUS_CANDIDATES
            {
                secondary.push((f.file, sym.id));
            }
        }
    }
    if !primary.is_empty() {
        primary
    } else {
        secondary
    }
}

struct FileCallIndex<'a> {
    scope_files: &'a [FileId],
    scope_file_set: &'a HashSet<FileId>,
    imports_by_local: &'a HashMap<&'a str, (usize, &'a Import, &'a ImportedName)>,
    types: &'a HashSet<&'a str>,
    symbols_by_name: &'a HashMap<&'a str, Vec<&'a Symbol>>,
    local_binding_types: &'a HashMap<(Option<SymbolId>, &'a str), &'a str>,
}

impl<'a> FileCallIndex<'a> {
    fn first_import_matching(
        &self,
        recv: &str,
        root: &str,
    ) -> Option<(&'a Import, &'a ImportedName)> {
        let a = self.imports_by_local.get(recv);
        let b = if root != recv {
            self.imports_by_local.get(root)
        } else {
            None
        };
        match (a, b) {
            (Some(&(ia, imp_a, na)), Some(&(ib, imp_b, nb))) => {
                if ia <= ib {
                    Some((imp_a, na))
                } else {
                    Some((imp_b, nb))
                }
            }
            (Some(&(_, imp, n)), None) | (None, Some(&(_, imp, n))) => Some((imp, n)),
            (None, None) => None,
        }
    }
}

struct Resolver<'a> {
    files: &'a [FileIr],
    file_pos_by_id: &'a HashMap<FileId, usize>,
    symbols_by_name: &'a HashMap<String, Vec<(FileId, SymbolId)>>,
    symbols_by_parent: &'a HashMap<(&'a str, &'a str), Vec<(FileId, SymbolId)>>,
    workspace_types: &'a HashSet<&'a str>,
    field_types: &'a HashMap<(&'a str, &'a str), Option<String>>,
    import_targets: &'a HashMap<(FileId, ImportId), ImportTarget>,
    path_index: &'a PathIndex,
}

impl<'a> Resolver<'a> {
    fn resolve_call(
        &self,
        file: &FileIr,
        meta: &FileMeta,
        file_idx: &FileCallIndex<'_>,
        call: &CallSite,
    ) -> CallTarget {
        let same_name_syms = file_idx
            .symbols_by_name
            .get(call.callee_name.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if let Some(target) = self.resolve_tier1_same_file(file, file_idx, call, same_name_syms) {
            return target;
        }
        if let Some(target) = self.resolve_tier2_explicit_import(file, meta, file_idx, call) {
            return target;
        }
        if let Some(target) = self.resolve_local_receiver_type(file, meta, file_idx, call) {
            return target;
        }
        if let Some(target) = self.resolve_static_type_receiver(file, meta, call) {
            return target;
        }
        if let Some(target) = self.resolve_tier3a_scope_files(file, file_idx, call) {
            return target;
        }
        self.resolve_tier3b_workspace(file, meta, call)
    }

    /// Resolve static path calls (`Vec::new()`, `HashMap::new()`, `Type::make()`) whose
    /// receiver leaf segment is a PascalCase type identifier.
    fn resolve_static_type_receiver(
        &self,
        file: &FileIr,
        meta: &FileMeta,
        call: &CallSite,
    ) -> Option<CallTarget> {
        if call.is_method {
            return None;
        }
        let recv = call.receiver.as_deref()?;
        let leaf = recv
            .rsplit([':', '.', '\\'])
            .find(|s| !s.is_empty())
            .unwrap_or(recv);
        if !is_title_case_ident(leaf) {
            return None;
        }
        let caller_crate = (file.language == "rust")
            .then_some(meta.rust_crate_root.as_deref())
            .flatten();
        if let Some(parent_locs) = self
            .symbols_by_parent
            .get(&(leaf, call.callee_name.as_str()))
            && !parent_locs.is_empty()
        {
            let mut same_crate = Vec::new();
            let mut same_lang = Vec::new();
            let mut any = Vec::new();
            for &(fid, sid) in parent_locs {
                let Some(&pos) = self.file_pos_by_id.get(&fid) else {
                    continue;
                };
                let f = &self.files[pos];
                if fid != file.file
                    && let Some(sym) = f.symbol(sid)
                    && sym.visibility == Visibility::Private
                {
                    continue;
                }
                if languages_compatible(file.language, f.language) {
                    if let Some(cc) = caller_crate
                        && self.path_index.meta_for(fid).rust_crate_root.as_deref() == Some(cc)
                    {
                        same_crate.push((fid, sid));
                    }
                    same_lang.push((fid, sid));
                }
                any.push((fid, sid));
            }
            let cands = if !same_crate.is_empty() {
                same_crate
            } else if caller_crate.is_some() && !recv.contains("::") {
                Vec::new()
            } else if !same_lang.is_empty() {
                same_lang
            } else {
                any
            };
            if !cands.is_empty() {
                return Some(finalize_candidates(cands));
            }
        }
        if !self.workspace_types.contains(leaf)
            || enclosing_type_name(file, call.enclosing_symbol) != Some(leaf)
        {
            return Some(CallTarget::External {
                import: None,
                module: Some(leaf.to_string()),
            });
        }
        None
    }

    fn lookup_parent_candidates(
        &self,
        file: &FileIr,
        meta: &FileMeta,
        type_leaf: &str,
        callee_name: &str,
    ) -> Option<CallTarget> {
        let parent_locs = self.symbols_by_parent.get(&(type_leaf, callee_name))?;
        if parent_locs.is_empty() {
            return None;
        }
        let caller_crate = meta.rust_crate_root.as_deref();
        let mut same_crate = Vec::new();
        let mut same_lang = Vec::new();
        let mut any = Vec::new();
        for &(fid, sid) in parent_locs {
            let Some(&pos) = self.file_pos_by_id.get(&fid) else {
                continue;
            };
            let f = &self.files[pos];
            if fid != file.file
                && let Some(sym) = f.symbol(sid)
                && sym.visibility == Visibility::Private
            {
                continue;
            }
            if languages_compatible(file.language, f.language) {
                if let Some(cc) = caller_crate
                    && self.path_index.meta_for(fid).rust_crate_root.as_deref() == Some(cc)
                {
                    same_crate.push((fid, sid));
                }
                same_lang.push((fid, sid));
            }
            any.push((fid, sid));
        }
        let cands = if !same_crate.is_empty() {
            same_crate
        } else if !same_lang.is_empty() {
            same_lang
        } else {
            any
        };
        (!cands.is_empty()).then(|| finalize_candidates(cands))
    }

    /// Resolve `recv.method(...)` using the receiver binding's syntactic `declared_type`
    /// and (for pure field chains like `self.kind.as_str()` or `sym.name.as_str()`) struct field types.
    fn resolve_local_receiver_type(
        &self,
        file: &FileIr,
        meta: &FileMeta,
        file_idx: &FileCallIndex<'_>,
        call: &CallSite,
    ) -> Option<CallTarget> {
        let recv = call.receiver.as_deref()?;
        if matches!(recv, "self" | "this" | "$this" | "Self" | "cls") {
            return None;
        }
        let is_call_chain = recv.contains('(');
        let is_chained =
            is_call_chain || recv.contains('.') || recv.contains("->") || recv.contains("?.");
        let root = receiver_root(recv);
        let root_ty = if matches!(root, "self" | "this" | "$this") {
            enclosing_type_name(file, call.enclosing_symbol)?
        } else {
            file_idx
                .local_binding_types
                .get(&(call.enclosing_symbol, root))
                .or_else(|| file_idx.local_binding_types.get(&(None, root)))
                .copied()?
        };

        if !is_chained {
            if let Some(target) =
                self.lookup_parent_candidates(file, meta, root_ty, &call.callee_name)
            {
                return Some(target);
            }
            // Receiver has a known syntactic type that is not defined anywhere in the workspace
            // (e.g. `let s = HashSet::new(); s.insert(x)`): classify as External instead of linking
            // to an unrelated workspace method sharing the same leaf name.
            if !self.workspace_types.contains(root_ty) {
                return Some(CallTarget::External {
                    import: None,
                    module: Some(root_ty.to_string()),
                });
            }
            return None;
        }

        if !is_call_chain {
            let chain = split_field_chain(recv);
            if chain.len() >= 2 && chain.len() <= 9 {
                let mut cur_ty: &str = root_ty;
                let mut resolved_all = true;
                for &field in &chain[1..] {
                    let clean_field = field.trim().trim_start_matches(['&', '*']).trim();
                    if clean_field.is_empty() {
                        resolved_all = false;
                        break;
                    }
                    match self.field_types.get(&(cur_ty, clean_field)) {
                        Some(Some(next_ty)) => cur_ty = next_ty.as_str(),
                        _ => {
                            resolved_all = false;
                            break;
                        }
                    }
                }
                if resolved_all {
                    if let Some(target) =
                        self.lookup_parent_candidates(file, meta, cur_ty, &call.callee_name)
                    {
                        return Some(target);
                    }
                    if !self.workspace_types.contains(cur_ty) {
                        return Some(CallTarget::External {
                            import: None,
                            module: Some(cur_ty.to_string()),
                        });
                    }
                    // Known workspace type with no matching inherent/trait method in the
                    // workspace (e.g. `w.inner.shrink()` where `Inner` has no `shrink`):
                    // do not fall through to Tier 3b and falsely link to an unrelated type.
                    return Some(CallTarget::External {
                        import: None,
                        module: None,
                    });
                }
            }
            return None;
        }

        // Call chain (e.g. `chars.next().unwrap()`): never look up `(root_ty, callee_name)`,
        // only classify as External when `root_ty` is outside the workspace.
        if !self.workspace_types.contains(root_ty) {
            return Some(CallTarget::External {
                import: None,
                module: Some(root_ty.to_string()),
            });
        }
        None
    }

    /// Tier 1: Same-file lexical definition.
    fn resolve_tier1_same_file(
        &self,
        file: &FileIr,
        file_idx: &FileCallIndex<'_>,
        call: &CallSite,
        same_name_syms: &[&Symbol],
    ) -> Option<CallTarget> {
        if let Some(ref recv) = call.receiver {
            let root = receiver_root(recv);
            if matches!(recv.as_str(), "self" | "this" | "$this" | "Self" | "cls") {
                if let Some(type_name) = enclosing_type_name(file, call.enclosing_symbol) {
                    let cands = callables_in_list(file, same_name_syms, Some(type_name));
                    if !cands.is_empty() {
                        return Some(finalize_candidates(cands));
                    }
                }
            } else if file_idx
                .first_import_matching(recv.as_str(), root)
                .is_none()
            {
                let same_type =
                    file_idx.types.contains(recv.as_str()) || file_idx.types.contains(root);
                if same_type {
                    let cands = callables_in_list(file, same_name_syms, Some(root));
                    if !cands.is_empty() {
                        return Some(finalize_candidates(cands));
                    }
                }
            }
            return None;
        }

        let enclosing_type = enclosing_type_name(file, call.enclosing_symbol);
        let implicit_this = has_implicit_this(file.language);
        let mut primary = Vec::new();
        let mut secondary = Vec::new();
        for &sym in same_name_syms {
            let same_lexical = sym.parent.is_none()
                || sym.parent == call.enclosing_symbol
                || (implicit_this
                    && enclosing_type.is_some()
                    && sym
                        .parent
                        .and_then(|pid| file.symbol(pid))
                        .is_some_and(|p| Some(p.name.as_str()) == enclosing_type));
            if !same_lexical {
                continue;
            }
            if is_primary_callable(sym.kind) {
                primary.push((file.file, sym.id));
            } else if is_secondary_callable(sym.kind) {
                secondary.push((file.file, sym.id));
            }
        }
        let found = if !primary.is_empty() {
            primary
        } else {
            secondary
        };
        (!found.is_empty()).then(|| finalize_candidates(found))
    }

    /// Tier 2: Explicitly imported symbol or alias.
    fn resolve_tier2_explicit_import(
        &self,
        file: &FileIr,
        meta: &FileMeta,
        file_idx: &FileCallIndex<'_>,
        call: &CallSite,
    ) -> Option<CallTarget> {
        if let Some(ref recv) = call.receiver {
            let root = receiver_root(recv);
            if let Some((imp, n)) = file_idx.first_import_matching(recv.as_str(), root) {
                return Some(match self.import_targets.get(&(file.file, imp.id)) {
                    Some(ImportTarget::Internal(target_files)) => {
                        let parent_hint = (!n.is_wildcard && n.name != "default" && n.name != "*")
                            .then_some(n.name.as_str());
                        let mut cands = parent_hint
                            .map(|pf| {
                                collect_in_files(
                                    self.files,
                                    self.file_pos_by_id,
                                    target_files,
                                    &call.callee_name,
                                    Some(pf),
                                    false,
                                )
                            })
                            .unwrap_or_default();
                        if cands.is_empty() {
                            cands = collect_in_files(
                                self.files,
                                self.file_pos_by_id,
                                target_files,
                                &call.callee_name,
                                None,
                                false,
                            );
                        }
                        if cands.is_empty() {
                            CallTarget::External {
                                import: Some(imp.id),
                                module: Some(imp.module.clone()),
                            }
                        } else {
                            finalize_candidates(cands)
                        }
                    }
                    Some(ImportTarget::External) | None => CallTarget::External {
                        import: Some(imp.id),
                        module: Some(imp.module.clone()),
                    },
                });
            }
            // Direct Rust path calls (`crate::mod::fn()`, `super::mod::fn()`, `self::mod::fn()`).
            if file.language == "rust"
                && (recv.starts_with("crate::")
                    || recv.starts_with("super::")
                    || recv.starts_with("self::")
                    || matches!(recv.as_str(), "crate" | "super" | "self"))
            {
                let target_files = resolve_rust_import(self.path_index, meta, recv);
                if !target_files.is_empty() {
                    let cands = collect_in_files(
                        self.files,
                        self.file_pos_by_id,
                        &target_files,
                        &call.callee_name,
                        None,
                        false,
                    );
                    if !cands.is_empty() {
                        return Some(finalize_candidates(cands));
                    }
                }
                return Some(CallTarget::External {
                    import: None,
                    module: Some(recv.clone()),
                });
            }
            // Relative/child/sibling module or workspace-crate path calls
            // (e.g. `universal::lower(...)`, `python::extract(...)`, `ironoak::Error(...)`).
            if file.language == "rust"
                && !call.is_method
                && !recv.contains('.')
                && !recv.contains('(')
            {
                let leaf = recv.rsplit("::").next().unwrap_or(recv);
                if !is_title_case_ident(leaf) {
                    let target_files =
                        resolve_rust_relative_or_crate_module(self.path_index, meta, recv);
                    if !target_files.is_empty() {
                        let cands = collect_in_files(
                            self.files,
                            self.file_pos_by_id,
                            &target_files,
                            &call.callee_name,
                            None,
                            false,
                        );
                        if !cands.is_empty() {
                            return Some(finalize_candidates(cands));
                        }
                    }
                }
            }
            return None;
        }

        let &(_, imp, n) = file_idx.imports_by_local.get(call.callee_name.as_str())?;
        Some(match self.import_targets.get(&(file.file, imp.id)) {
            Some(ImportTarget::Internal(target_files)) => {
                let lookup = if n.name == "default" {
                    call.callee_name.as_str()
                } else {
                    n.name.as_str()
                };
                let cands = collect_in_files(
                    self.files,
                    self.file_pos_by_id,
                    target_files,
                    lookup,
                    None,
                    false,
                );
                if cands.is_empty() {
                    CallTarget::External {
                        import: Some(imp.id),
                        module: Some(imp.module.clone()),
                    }
                } else {
                    finalize_candidates(cands)
                }
            }
            Some(ImportTarget::External) | None => CallTarget::External {
                import: Some(imp.id),
                module: Some(imp.module.clone()),
            },
        })
    }

    /// Tier 3a: Internal wildcard imports, C# namespace imports, and C `#include`d local headers.
    fn resolve_tier3a_scope_files(
        &self,
        file: &FileIr,
        file_idx: &FileCallIndex<'_>,
        call: &CallSite,
    ) -> Option<CallTarget> {
        if file_idx.scope_files.is_empty() {
            return None;
        }
        let skip_methods = call.receiver.is_none() && !has_implicit_this(file.language);
        let locs = self.symbols_by_name.get(&call.callee_name)?;
        if locs.len() > file_idx.scope_files.len() * 4 {
            let cands = collect_in_files(
                self.files,
                self.file_pos_by_id,
                file_idx.scope_files,
                &call.callee_name,
                None,
                skip_methods,
            );
            return (!cands.is_empty()).then(|| finalize_candidates(cands));
        }
        let mut primary = Vec::new();
        let mut secondary = Vec::new();
        for &(fid, sid) in locs {
            if !file_idx.scope_file_set.contains(&fid) {
                continue;
            }
            let Some(&pos) = self.file_pos_by_id.get(&fid) else {
                continue;
            };
            let f = &self.files[pos];
            let Some(sym) = f.symbol(sid) else {
                continue;
            };
            if skip_methods && sym.kind == SymbolKind::Method {
                continue;
            }
            if is_primary_callable(sym.kind) {
                primary.push((fid, sid));
                if primary.len() > MAX_AMBIGUOUS_CANDIDATES {
                    break;
                }
            } else if is_secondary_callable(sym.kind) && secondary.len() <= MAX_AMBIGUOUS_CANDIDATES
            {
                secondary.push((fid, sid));
            }
        }
        let cands = if !primary.is_empty() {
            primary
        } else {
            secondary
        };
        (!cands.is_empty()).then(|| finalize_candidates(cands))
    }

    /// Tier 3b: Workspace-wide fallback (preferring same crate for Rust, same language family, and matching receiver).
    fn resolve_tier3b_workspace(
        &self,
        file: &FileIr,
        meta: &FileMeta,
        call: &CallSite,
    ) -> CallTarget {
        let Some(locs) = self.symbols_by_name.get(&call.callee_name) else {
            return CallTarget::External {
                import: None,
                module: None,
            };
        };

        let caller_rust_crate = (file.language == "rust")
            .then_some(meta.rust_crate_root.as_deref())
            .flatten();
        let is_delegated_recv = call.receiver.as_deref().is_some_and(|r| {
            r.starts_with("self.")
                || r.starts_with("this.")
                || r.starts_with("$this.")
                || r.contains('(')
        });
        let recv_has_call = call.receiver.as_deref().is_some_and(|r| r.contains('('));
        let enclosing_type = enclosing_type_name(file, call.enclosing_symbol);

        // Fast O(1) receiver-parent lookup when a receiver is present.
        if let Some(ref recv) = call.receiver {
            let root = receiver_root(recv);
            if let Some(parent_locs) = self
                .symbols_by_parent
                .get(&(root, call.callee_name.as_str()))
                && !parent_locs.is_empty()
            {
                let mut same_crate = Vec::new();
                let mut same_lang_primary = Vec::new();
                let mut any_primary = Vec::new();
                for &(fid, sid) in parent_locs {
                    let Some(&pos) = self.file_pos_by_id.get(&fid) else {
                        continue;
                    };
                    let f = &self.files[pos];
                    if fid != file.file
                        && let Some(sym) = f.symbol(sid)
                        && (sym.visibility == Visibility::Private
                            || (caller_rust_crate.is_some()
                                && sym.kind == SymbolKind::Method
                                && recv_has_call
                                && sym.visibility != Visibility::Public))
                    {
                        continue;
                    }
                    if languages_compatible(file.language, f.language) {
                        if let Some(cc) = caller_rust_crate
                            && self.path_index.meta_for(fid).rust_crate_root.as_deref() == Some(cc)
                        {
                            same_crate.push((fid, sid));
                        }
                        same_lang_primary.push((fid, sid));
                    }
                    any_primary.push((fid, sid));
                }
                let narrowed = if !same_crate.is_empty() {
                    same_crate
                } else if caller_rust_crate.is_some() {
                    // For a Rust crate-rooted file, do not link an unimported receiver call
                    // to a symbol in a different crate.
                    Vec::new()
                } else if !same_lang_primary.is_empty() {
                    same_lang_primary
                } else {
                    any_primary
                };
                if !narrowed.is_empty() {
                    return finalize_candidates(narrowed);
                }
            }
        }

        let mut primary_same_crate = Vec::new();
        let mut secondary_same_crate = Vec::new();
        let mut primary_same = Vec::new();
        let mut secondary_same = Vec::new();
        let mut primary_any = Vec::new();
        let mut secondary_any = Vec::new();
        for &(fid, sid) in locs {
            let Some(&pos) = self.file_pos_by_id.get(&fid) else {
                continue;
            };
            let f = &self.files[pos];
            let Some(sym) = f.symbol(sid) else {
                continue;
            };
            // In languages without implicit `this`, an unqualified free call `foo()` cannot
            // target a method `Type::foo` in another file.
            if call.receiver.is_none()
                && !has_implicit_this(file.language)
                && sym.kind == SymbolKind::Method
            {
                continue;
            }
            // Skip private symbols in other files and non-public inherent methods on
            // unimported call-expression receivers (e.g. `chars.next().unwrap()` -> `Ctx::unwrap`).
            if fid != file.file
                && (sym.visibility == Visibility::Private
                    || (caller_rust_crate.is_some()
                        && sym.kind == SymbolKind::Method
                        && recv_has_call
                        && sym.visibility != Visibility::Public))
            {
                continue;
            }
            // Do not link delegated field/call receivers (`self.field.foo()`, `foo().bar()`)
            // back to the enclosing symbol or enclosing type's own method of the same name.
            if is_delegated_recv
                && fid == file.file
                && (Some(sid) == call.enclosing_symbol
                    || enclosing_type.is_some_and(|et| symbol_matches_parent_name(f, sym, et)))
            {
                continue;
            }
            let same_lang = languages_compatible(file.language, f.language);
            let same_crate = same_lang
                && caller_rust_crate.is_some_and(|cc| {
                    self.path_index.meta_for(fid).rust_crate_root.as_deref() == Some(cc)
                });
            if is_primary_callable(sym.kind) {
                if same_crate && primary_same_crate.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    primary_same_crate.push((fid, sid));
                }
                if same_lang {
                    primary_same.push((fid, sid));
                    if primary_same.len() > MAX_AMBIGUOUS_CANDIDATES && caller_rust_crate.is_none()
                    {
                        break;
                    }
                }
                if primary_any.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    primary_any.push((fid, sid));
                }
            } else if is_secondary_callable(sym.kind) {
                if same_crate && secondary_same_crate.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    secondary_same_crate.push((fid, sid));
                }
                if same_lang && secondary_same.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    secondary_same.push((fid, sid));
                }
                if secondary_any.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    secondary_any.push((fid, sid));
                }
            }
        }

        // For Rust files inside a crate (`.../src/...`), unimported method/receiver calls
        // must not fall back to symbols from unrelated crates (e.g. `.unwrap()` -> `Ctx::unwrap`).
        let cands = if !primary_same_crate.is_empty() {
            primary_same_crate
        } else if !secondary_same_crate.is_empty() {
            secondary_same_crate
        } else if caller_rust_crate.is_some() && call.receiver.is_some() {
            Vec::new()
        } else if !primary_same.is_empty() {
            primary_same
        } else if !secondary_same.is_empty() {
            secondary_same
        } else if !primary_any.is_empty() {
            primary_any
        } else {
            secondary_any
        };

        finalize_candidates(cands)
    }
}

fn is_title_case_ident(s: &str) -> bool {
    if s == "Self" {
        return false;
    }
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_uppercase()
        && s.chars().any(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
