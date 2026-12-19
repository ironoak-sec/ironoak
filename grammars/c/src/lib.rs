//! Source-preserving C syntax for the shared assembly parser.

use std::sync::OnceLock;

use ironoak_abi::{ContextGrammar, Grammar, MODE_POP, MODE_PUSH, ModeAction, ModeGrammar};
use ironoak_grammar::{
    GrammarBuilder, LexerMode, Limits, OwnedGrammar, ProductionId, Regex, Symbol,
};
use regex_syntax::{
    hir::{Class, HirKind},
    utf8::Utf8Sequences,
};

/// Returns immutable tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    &context_grammar().modes.common
}

/// Returns the ABI3 prefix for inspection. It is not a valid parser entry.
pub fn context_grammar() -> &'static ContextGrammar {
    tables()
        .as_context_abi()
        .expect("C names and preprocessor directives use ABI3 context tables")
}

/// Returns the owned C grammar tables for ABI validation and conversion.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

/// Returns the ABI2 prefix for inspection. It is not a valid parser entry.
pub fn mode_grammar() -> &'static ModeGrammar {
    &context_grammar().modes
}

fn build() -> OwnedGrammar {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_nfa_states: 65_536,
        max_dfa_states: 16_384,
        max_lr_items: 8_000_000,
        max_lr_states: 16_384,
        ..Limits::default()
    });
    let token = |g: &mut GrammarBuilder, name: &str, regex: Regex| g.terminal(name, regex, false);
    let continuation = continuation_pattern();
    g.skip("whitespace", Regex::bytes(b" \t\r\x0b\x0c").one_or_more());
    let newline_trivia = g.skip("newline_trivia", Regex::byte(b'\n'));
    let line_continuation = g.skip("line_continuation", continuation.clone());
    let line_comment = Regex::sequence([
        Regex::literal("//"),
        Regex::choice([not_bytes(b"\r\n"), continuation.clone()]).zero_or_more(),
    ]);
    g.skip("line_comment", line_comment.clone());
    let comment_star = Regex::byte(b'*');
    let comment_body = Regex::choice([
        not_bytes(b"*"),
        Regex::sequence([comment_star.clone().one_or_more(), not_bytes(b"*/")]),
    ])
    .zero_or_more();
    let block_comment = Regex::sequence([
        Regex::literal("/*"),
        comment_body,
        comment_star.one_or_more(),
        Regex::byte(b'/'),
    ]);
    g.skip("block_comment", block_comment.clone());

    let pp_gap = Regex::bytes(b" \t\x0b\x0c").zero_or_more();
    let directive =
        |word: &str| Regex::sequence([Regex::byte(b'#'), pp_gap.clone(), Regex::literal(word)]);
    let preproc_include_tok = token(&mut g, "include_directive", directive("include"));
    let preproc_define_tok = token(&mut g, "define_directive", directive("define"));
    let preproc_error_tok = token(
        &mut g,
        "error_directive",
        Regex::sequence([
            Regex::byte(b'#'),
            pp_gap.clone(),
            Regex::choice([
                Regex::literal("error"),
                Regex::literal("warning"),
                Regex::literal("line"),
            ]),
        ]),
    );
    let preproc_if_tok = token(&mut g, "if_directive", directive("if"));
    let preproc_ifdef_tok = token(&mut g, "ifdef_directive", directive("ifdef"));
    let preproc_ifndef_tok = token(&mut g, "ifndef_directive", directive("ifndef"));
    let preproc_elif_tok = token(&mut g, "elif_directive", directive("elif"));
    let preproc_elifdef_tok = token(&mut g, "elifdef_directive", directive("elifdef"));
    let preproc_elifndef_tok = token(&mut g, "elifndef_directive", directive("elifndef"));
    let preproc_else_tok = token(&mut g, "else_directive", directive("else"));
    let preproc_endif_tok = token(&mut g, "endif_directive", directive("endif"));
    let preproc_pragma_tok = token(&mut g, "pragma_directive", directive("pragma"));
    let preproc_undef_tok = token(&mut g, "undef_directive", directive("undef"));

    let ktypedef = token(&mut g, "typedef", Regex::literal("typedef"));
    let kstatic = token(&mut g, "static", Regex::literal("static"));
    let kextern = token(&mut g, "extern", Regex::literal("extern"));
    let kinline = token(
        &mut g,
        "inline",
        Regex::choice(["inline", "__inline", "__inline__", "__forceinline"].map(Regex::literal)),
    );
    let kregister = token(&mut g, "register", Regex::literal("register"));
    let kauto = token(&mut g, "auto", Regex::literal("auto"));
    let call_modifier = g.terminal(
        "ms_call_modifier",
        Regex::choice(
            [
                "__cdecl",
                "__clrcall",
                "__stdcall",
                "__fastcall",
                "__thiscall",
                "__vectorcall",
            ]
            .map(Regex::literal),
        ),
        true,
    );
    let kconst = token(&mut g, "const", Regex::literal("const"));
    let kvolatile = token(&mut g, "volatile", Regex::literal("volatile"));
    let krestrict = token(
        &mut g,
        "restrict",
        Regex::choice(["restrict", "__restrict", "__restrict__"].map(Regex::literal)),
    );
    let kthread = token(
        &mut g,
        "thread_local",
        Regex::choice(["__thread", "thread_local", "_Thread_local"].map(Regex::literal)),
    );
    let katomic = token(&mut g, "_Atomic", Regex::literal("_Atomic"));
    let kalign = token(
        &mut g,
        "alignas",
        Regex::choice(["alignas", "_Alignas"].map(Regex::literal)),
    );
    let extra_qualifier = token(
        &mut g,
        "extended_type_qualifier",
        Regex::choice(["constexpr", "_Noreturn", "noreturn", "_Nonnull"].map(Regex::literal)),
    );
    let ms_pointer_modifier = g.terminal(
        "ms_pointer_modifier",
        Regex::choice(
            [
                "__sptr",
                "__uptr",
                "__ptr32",
                "__ptr64",
                "_unaligned",
                "__unaligned",
            ]
            .map(Regex::literal),
        ),
        true,
    );
    let kstruct = token(&mut g, "struct", Regex::literal("struct"));
    let kenum = token(&mut g, "enum", Regex::literal("enum"));
    let kunion = token(&mut g, "union", Regex::literal("union"));
    let kreturn = token(&mut g, "return", Regex::literal("return"));
    let kif = token(&mut g, "if", Regex::literal("if"));
    let kelse = token(&mut g, "else", Regex::literal("else"));
    let kwhile = token(&mut g, "while", Regex::literal("while"));
    let kdo = token(&mut g, "do", Regex::literal("do"));
    let kfor = token(&mut g, "for", Regex::literal("for"));
    let kswitch = token(&mut g, "switch", Regex::literal("switch"));
    let kcase = token(&mut g, "case", Regex::literal("case"));
    let kdefault = token(&mut g, "default", Regex::literal("default"));
    let kbreak = token(&mut g, "break", Regex::literal("break"));
    let kcontinue = token(&mut g, "continue", Regex::literal("continue"));
    let kgoto = token(&mut g, "goto", Regex::literal("goto"));
    let ksizeof = token(&mut g, "sizeof", Regex::literal("sizeof"));
    let k_generic = token(&mut g, "_Generic", Regex::literal("_Generic"));
    let k_builtin_available = token(
        &mut g,
        "__builtin_available",
        Regex::literal("__builtin_available"),
    );
    let k_extension = token(&mut g, "__extension__", Regex::literal("__extension__"));
    let k_attribute = token(
        &mut g,
        "__attribute__",
        Regex::choice([
            Regex::literal("__attribute__"),
            Regex::literal("__attribute"),
        ]),
    );
    let k_declspec = token(&mut g, "__declspec", Regex::literal("__declspec"));
    let k_asm = token(
        &mut g,
        "asm",
        Regex::choice(["asm", "__asm", "__asm__"].map(Regex::literal)),
    );
    let asm_volatile = token(&mut g, "__volatile__", Regex::literal("__volatile__"));
    let k_try = token(&mut g, "__try", Regex::literal("__try"));
    let k_except = token(&mut g, "__except", Regex::literal("__except"));
    let k_finally = token(&mut g, "__finally", Regex::literal("__finally"));
    let k_leave = token(&mut g, "__leave", Regex::literal("__leave"));
    let scope_resolution = token(&mut g, "::", Regex::literal("::"));
    // C23 permits trivia between the opening brackets, unlike an array opener.
    let attribute_open = token(
        &mut g,
        "[[",
        Regex::sequence([
            Regex::byte(b'['),
            Regex::choice([
                Regex::bytes(b" \t\r\n\x0b\x0c").one_or_more(),
                line_comment,
                block_comment,
            ])
            .zero_or_more(),
            Regex::byte(b'['),
        ]),
    );

    let kvoid = token(&mut g, "void", Regex::literal("void"));
    let kchar = token(&mut g, "char", Regex::literal("char"));
    let kshort = token(&mut g, "short", Regex::literal("short"));
    let kint = token(&mut g, "int", Regex::literal("int"));
    let klong = token(&mut g, "long", Regex::literal("long"));
    let kfloat = token(&mut g, "float", Regex::literal("float"));
    let kdouble = token(&mut g, "double", Regex::literal("double"));
    let ksigned = token(&mut g, "signed", Regex::literal("signed"));
    let kunsigned = token(&mut g, "unsigned", Regex::literal("unsigned"));
    let k_bool = token(&mut g, "_Bool", Regex::literal("_Bool"));

    let ktrue = g.terminal("true", Regex::literal("true"), true);
    let kfalse = g.terminal("false", Regex::literal("false"), true);
    let knull = g.terminal("NULL", Regex::literal("NULL"), true);
    let kdefined = token(&mut g, "defined", Regex::literal("defined"));
    let ktypeof = token(
        &mut g,
        "typeof",
        Regex::choice([
            Regex::literal("typeof"),
            Regex::literal("__typeof__"),
            Regex::literal("__typeof"),
        ]),
    );

    let arrow = token(&mut g, "->", Regex::literal("->"));
    let inc = token(&mut g, "++", Regex::literal("++"));
    let dec = token(&mut g, "--", Regex::literal("--"));
    let shl_assign = token(&mut g, "<<=", Regex::literal("<<="));
    let shr_assign = token(&mut g, ">>=", Regex::literal(">>="));
    let plus_assign = token(&mut g, "+=", Regex::literal("+="));
    let minus_assign = token(&mut g, "-=", Regex::literal("-="));
    let star_assign = token(&mut g, "*=", Regex::literal("*="));
    let slash_assign = token(&mut g, "/=", Regex::literal("/="));
    let percent_assign = token(&mut g, "%=", Regex::literal("%="));
    let and_assign = token(&mut g, "&=", Regex::literal("&="));
    let or_assign = token(&mut g, "|=", Regex::literal("|="));
    let xor_assign = token(&mut g, "^=", Regex::literal("^="));
    let eq = token(&mut g, "==", Regex::literal("=="));
    let neq = token(&mut g, "!=", Regex::literal("!="));
    let lte = token(&mut g, "<=", Regex::literal("<="));
    let gte = token(&mut g, ">=", Regex::literal(">="));
    let shl = token(&mut g, "<<", Regex::literal("<<"));
    let shr = token(&mut g, ">>", Regex::literal(">>"));
    let and = token(&mut g, "&&", Regex::literal("&&"));
    let or = token(&mut g, "||", Regex::literal("||"));
    let assign = token(&mut g, "=", Regex::literal("="));
    let question = token(&mut g, "?", Regex::literal("?"));
    let colon = token(&mut g, ":", Regex::literal(":"));
    let semi = token(&mut g, ";", Regex::literal(";"));
    let comma = token(&mut g, ",", Regex::literal(","));
    let dot = token(&mut g, ".", Regex::literal("."));
    let ellipsis = token(&mut g, "...", Regex::literal("..."));
    let hashhash = token(&mut g, "##", Regex::literal("##"));
    let hash = token(&mut g, "#", Regex::literal("#"));
    let lp = token(&mut g, "(", Regex::literal("("));
    let rp = token(&mut g, ")", Regex::literal(")"));
    let lb = token(&mut g, "{", Regex::literal("{"));
    let rb = token(&mut g, "}", Regex::literal("}"));
    let ls = token(&mut g, "[", Regex::literal("["));
    let rs = token(&mut g, "]", Regex::literal("]"));
    let plus = token(&mut g, "+", Regex::literal("+"));
    let minus = token(&mut g, "-", Regex::literal("-"));
    let star = token(&mut g, "*", Regex::literal("*"));
    let slash = token(&mut g, "/", Regex::literal("/"));
    let percent = token(&mut g, "%", Regex::literal("%"));
    let amp = token(&mut g, "&", Regex::literal("&"));
    let pipe = token(&mut g, "|", Regex::literal("|"));
    let caret = token(&mut g, "^", Regex::literal("^"));
    let tilde = token(&mut g, "~", Regex::literal("~"));
    let not = token(&mut g, "!", Regex::literal("!"));
    let lt = token(&mut g, "<", Regex::literal("<"));
    let gt = token(&mut g, ">", Regex::literal(">"));

    let id = g.terminal("identifier", identifier_pattern(), true);
    let ordinary_id = g.terminal("ordinary_identifier", Regex::choice([]), true);
    let pp_id = g.terminal("preprocessor_identifier", identifier_pattern(), false);
    let type_id = g.terminal("type_name", Regex::choice([]), true);
    let (number_pattern, unresolved_number_pattern) = number_patterns();
    let number = g.terminal("number", number_pattern, true);
    let unresolved_number = g.terminal("unresolved_number", unresolved_number_pattern, true);
    let string = g.terminal(
        "string",
        Regex::choice([
            quoted(b'"'),
            Regex::sequence([Regex::literal("L"), quoted(b'"')]),
            Regex::sequence([Regex::literal("u"), quoted(b'"')]),
            Regex::sequence([Regex::literal("U"), quoted(b'"')]),
            Regex::sequence([Regex::literal("u8"), quoted(b'"')]),
        ]),
        true,
    );
    let char_lit = g.terminal(
        "char_literal",
        Regex::choice([
            quoted_nonempty(39),
            Regex::sequence([Regex::literal("L"), quoted_nonempty(39)]),
            Regex::sequence([Regex::literal("u"), quoted_nonempty(39)]),
            Regex::sequence([Regex::literal("U"), quoted_nonempty(39)]),
            Regex::sequence([Regex::literal("u8"), quoted_nonempty(39)]),
        ]),
        true,
    );

    let directive_mode = g.lexer_mode("preprocessor_directive");
    g.copy_lexer_mode(LexerMode::DEFAULT, directive_mode);
    g.set_token_modes(id, &[LexerMode::DEFAULT]);
    g.set_token_modes(pp_id, &[directive_mode]);
    for word_token in [
        ktypedef,
        kstatic,
        kextern,
        kinline,
        kregister,
        kauto,
        kconst,
        kvolatile,
        krestrict,
        kstruct,
        kenum,
        kunion,
        kreturn,
        kif,
        kelse,
        kwhile,
        kdo,
        kfor,
        kswitch,
        kcase,
        kdefault,
        kbreak,
        kcontinue,
        kgoto,
        ksizeof,
        kvoid,
        kchar,
        kshort,
        kint,
        klong,
        kfloat,
        kdouble,
        ksigned,
        kunsigned,
        k_bool,
        ktrue,
        kfalse,
        knull,
        k_generic,
        ktypeof,
        k_builtin_available,
    ] {
        g.set_token_modes(word_token, &[LexerMode::DEFAULT]);
    }
    g.set_token_modes(call_modifier, &[LexerMode::DEFAULT]);
    g.set_token_modes(k_extension, &[LexerMode::DEFAULT]);
    for word in [
        kthread,
        katomic,
        kalign,
        extra_qualifier,
        ms_pointer_modifier,
        k_attribute,
        k_declspec,
        scope_resolution,
        attribute_open,
        k_asm,
        asm_volatile,
        k_try,
        k_except,
        k_finally,
        k_leave,
    ] {
        g.set_token_modes(word, &[LexerMode::DEFAULT]);
    }
    g.set_token_modes(kdefined, &[directive_mode]);
    g.set_token_modes(hashhash, &[directive_mode]);
    g.set_token_modes(hash, &[directive_mode]);
    g.set_token_modes(newline_trivia, &[LexerMode::DEFAULT]);
    g.set_token_modes(line_continuation, &[LexerMode::DEFAULT]);
    let directive_newline = token(&mut g, "preprocessor_newline", Regex::byte(b'\n'));
    g.set_token_modes(directive_newline, &[directive_mode]);
    let directive_continuation = g.skip("preprocessor_line_continuation", continuation.clone());
    g.set_token_modes(directive_continuation, &[directive_mode]);
    let directive_line_comment = g.skip(
        "preprocessor_line_comment",
        Regex::sequence([
            Regex::literal("//"),
            Regex::choice([not_bytes(b"\r\n"), continuation]).zero_or_more(),
        ]),
    );
    g.set_token_modes(directive_line_comment, &[directive_mode]);
    for start in [
        preproc_include_tok,
        preproc_define_tok,
        preproc_error_tok,
        preproc_if_tok,
        preproc_ifdef_tok,
        preproc_ifndef_tok,
        preproc_elif_tok,
        preproc_elifdef_tok,
        preproc_elifndef_tok,
        preproc_else_tok,
        preproc_endif_tok,
        preproc_pragma_tok,
        preproc_undef_tok,
    ] {
        g.set_token_modes(start, &[LexerMode::DEFAULT]);
        g.mode_action(
            LexerMode::DEFAULT,
            start,
            ModeAction {
                operation: MODE_PUSH,
                target: directive_mode.id(),
            },
        );
    }
    g.mode_action(
        directive_mode,
        directive_newline,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );

    let translation_unit = g.nonterminal("source_file", true);
    let top_items = g.nonterminal("top_items", false);
    let top_item = g.nonterminal("top_item", false);
    let preproc_line = g.nonterminal("preprocessor_line", false);
    let conditional_line = g.nonterminal("conditional_directive", false);
    let preproc_lines = g.nonterminal("preprocessor_lines", false);
    let preproc_include = g.nonterminal("preproc_include", true);
    let preproc_def = g.nonterminal("preproc_def", true);
    let preproc_error = g.nonterminal("preproc_error", true);
    let preproc_error_message = g.nonterminal("preprocessor_error_message", true);
    let preproc_error_item = g.nonterminal("preprocessor_error_item", true);
    let preproc_token = g.nonterminal("preprocessor_token", false);
    let preproc_conditional = g.nonterminal("preproc_conditional", true);
    let preproc_pragma = g.nonterminal("preproc_pragma", true);
    let preproc_undef = g.nonterminal("preproc_undef", true);
    let struct_def = g.nonterminal("struct_specifier", true);
    let field_decls = g.nonterminal("field_declaration_list", false);
    let field_decl = g.nonterminal("field_declaration", true);
    let field_declarators = g.nonterminal("field_declarator_list", false);
    let field_declarator = g.nonterminal("field_declarator", true);
    let enum_def = g.nonterminal("enum_specifier", true);
    let enum_field_spec = g.nonterminal("enum_field_specifier", true);
    let enum_decl_spec = g.nonterminal("enum_declaration_specifiers", false);
    let enum_list = g.nonterminal("enumerator_list", false);
    let enumerator = g.nonterminal("enumerator", true);
    let conditional_enumerator = g.nonterminal("conditional_enumerator", true);
    let typedef_decl = g.nonterminal("type_definition", true);
    let func_def = g.nonterminal("function_definition", true);
    let scoped_func_def = g.nonterminal("scoped_function_definition", false);
    let func_decl = g.nonterminal("function_declarator", true);
    let function_pointer = g.nonterminal("ordinary_function_pointer_declarator", true);
    let decl = g.nonterminal("declaration", true);
    let init_declarator_list = g.nonterminal("init_declarator_list", false);
    let init_declarator = g.nonterminal("init_declarator", true);
    let storage = g.nonterminal("storage_class_specifier", false);
    let declaration_specifiers = g.nonterminal("declaration_specifiers", false);
    let declaration_base = g.nonterminal("declaration_base", false);
    let declaration_type_spec = g.nonterminal("declaration_type_specifier", false);
    let unresolved_pointer = g.nonterminal("unresolved_type_pointer", false);
    let type_qualifier = g.nonterminal("type_qualifier", true);
    let type_qualifiers = g.nonterminal("type_qualifier_list", false);
    let include_name = g.nonterminal("include_name", false);
    let type_spec = g.nonterminal("type_specifier", true);
    let type_atom = g.nonterminal("type_atom", false);
    let type_core = g.nonterminal("unqualified_type_specifier", false);
    let param_core = g.nonterminal("unqualified_parameter_type", false);
    let macro_type = g.nonterminal("macro_type_specifier", true);
    let macro_type_items = g.nonterminal("macro_type_arguments", true);
    let conditional_struct_body = g.nonterminal("conditional_struct_body", true);
    let inline_struct = g.nonterminal("inline_struct_specifier", true);
    let atomic_type = g.nonterminal("atomic_type_specifier", true);
    let alignment = g.nonterminal("alignas_qualifier", true);
    let base_type = g.nonterminal("primitive_type", true);
    let param_type_spec = g.nonterminal("parameter_type_specifier", true);
    let ptr_stars = g.nonterminal("pointer_indirection", false);
    let declaration_pointer = g.nonterminal("declaration_pointer_indirection", false);
    let pointer_chain = g.nonterminal("nonempty_pointer_indirection", false);
    let function_pointer_prefix = g.nonterminal("function_pointer_prefix", false);
    let abstract_function_pointer = g.nonterminal("abstract_function_pointer_declarator", true);
    let abstract_parameter_pointer =
        g.nonterminal("abstract_parameter_function_pointer_declarator", true);
    let parenthesized_func_decl = g.nonterminal("parenthesized_function_declarator", true);
    let type_name = g.nonterminal("type_descriptor", true);
    let generic_selection = g.nonterminal("generic_selection", true);
    let builtin_available_expr = g.nonterminal("builtin_available_expression", true);
    let availability_specs = g.nonterminal("availability_specs", false);
    let availability_spec = g.nonterminal("availability_spec", false);
    let availability_version = g.nonterminal("availability_version", false);
    let generic_associations = g.nonterminal("generic_association_list", false);
    let generic_association = g.nonterminal("generic_association", true);
    let params = g.nonterminal("parameter_list", true);
    let param_items = g.nonterminal("parameter_items", false);
    let variadic_param_items = g.nonterminal("variadic_parameter_items", true);
    let param = g.nonterminal("parameter_declaration", true);
    let opt_array = g.nonterminal("optional_array_declarator", false);
    let opt_init = g.nonterminal("optional_initializer", false);
    let init_list = g.nonterminal("initializer_list", true);
    let init_items = g.nonterminal("initializer_items", false);
    let init_item = g.nonterminal("initializer_item", true);
    let init_value = g.nonterminal("initializer_value", false);
    let designators = g.nonterminal("initializer_designators", false);
    let designator = g.nonterminal("initializer_designator", false);
    let range_designator = g.nonterminal("range_designator", true);

    let compound_stmt = g.nonterminal("compound_statement", true);
    let conditional_compound = g.nonterminal("conditional_compound_statement", true);
    let conditional_if_compound = g.nonterminal("conditional_if_compound_statement", true);
    let conditional_plain_compound = g.nonterminal("conditional_plain_compound_statement", true);
    let conditional_do_block = g.nonterminal("conditional_do_block", true);
    let conditional_if_header = g.nonterminal("conditional_if_header", true);
    let block_items = g.nonterminal("block_items", false);
    let stmt = g.nonterminal("statement", false);
    let matched_stmt = g.nonterminal("matched_statement", false);
    let unmatched_stmt = g.nonterminal("unmatched_statement", false);
    let non_if_stmt = g.nonterminal("non_if_statement", false);
    let if_stmt = g.nonterminal("if_statement", true);
    let unmatched_if = g.nonterminal("unmatched_if_statement", true);
    let while_stmt = g.nonterminal("while_statement", true);
    let unmatched_while = g.nonterminal("unmatched_while_statement", true);
    let do_stmt = g.nonterminal("do_statement", true);
    let for_stmt = g.nonterminal("for_statement", true);
    let for_header = g.nonterminal("for_header", true);
    let unmatched_for = g.nonterminal("unmatched_for_statement", true);
    let labeled_matched = g.nonterminal("labeled_statement", true);
    let labeled_unmatched = g.nonterminal("unmatched_labeled_statement", true);
    let conditional_label = g.nonterminal("conditional_label", true);
    let core_matched_stmt = g.nonterminal("unconditional_matched_statement", false);
    let core_unmatched_stmt = g.nonterminal("unconditional_unmatched_statement", false);
    let for_init = g.nonterminal("for_initializer", false);
    let opt_expr = g.nonterminal("optional_expression", false);
    let switch_stmt = g.nonterminal("switch_statement", true);
    let unmatched_switch = g.nonterminal("unmatched_switch_statement", true);
    let case_stmt = g.nonterminal("case_statement", true);
    let unmatched_case = g.nonterminal("unmatched_case_statement", true);
    let return_stmt = g.nonterminal("return_statement", true);
    let break_stmt = g.nonterminal("break_statement", true);
    let continue_stmt = g.nonterminal("continue_statement", true);
    let goto_stmt = g.nonterminal("goto_statement", true);
    let expr_stmt = g.nonterminal("expression_statement", true);

    let expr = g.nonterminal("expression", true);
    let comma_expr = g.nonterminal("comma_expression", true);
    let assign_expr = g.nonterminal("assignment_expression", true);
    let assign_op = g.nonterminal("assignment_operator", false);
    let cond_expr = g.nonterminal("conditional_expression", true);
    let logical_or = g.nonterminal("logical_or_expression", true);
    let logical_and = g.nonterminal("logical_and_expression", true);
    let bit_or = g.nonterminal("bitwise_or_expression", true);
    let bit_xor = g.nonterminal("bitwise_xor_expression", true);
    let bit_and = g.nonterminal("bitwise_and_expression", true);
    let equality = g.nonterminal("equality_expression", true);
    let relational = g.nonterminal("relational_expression", true);
    let shift = g.nonterminal("shift_expression", true);
    let additive = g.nonterminal("additive_expression", true);
    let multiplicative = g.nonterminal("multiplicative_expression", true);
    let unary = g.nonterminal("unary_expression", true);
    let core_unary = g.nonterminal("unconditional_unary_expression", false);
    let cast_expr = g.nonterminal("cast_expression", true);
    let sizeof_expr = g.nonterminal("sizeof_expression", true);
    let sizeof_operand = g.nonterminal("sizeof_operand", false);
    let postfix = g.nonterminal("postfix_expression", true);
    let call_expr = g.nonterminal("call_expression", true);
    let field_expr = g.nonterminal("field_expression", true);
    let subscript_expr = g.nonterminal("subscript_expression", true);
    let update_expr = g.nonterminal("update_expression", true);
    let compound_literal = g.nonterminal("compound_literal", true);
    let gnu_statement_expr = g.nonterminal("gnu_statement_expression", true);
    let string_literal = g.nonterminal("string_literal", true);
    let name_token = g.nonterminal("identifier_name", true);
    let declarator_name = g.nonterminal("declarator_name", true);
    let typedef_declarator_name = g.nonterminal("typedef_declarator_name", true);
    let typedef_alias = g.nonterminal("typedef_alias", false);
    let ordinary_declarator = g.nonterminal("ordinary_declarator", false);
    let typedef_declarator = g.nonterminal("typedef_declarator", false);
    let typedef_declarator_list = g.nonterminal("typedef_declarator_list", false);
    let function_header = g.nonterminal("function_header", false);
    let old_function_header = g.nonterminal("old_style_function_header", true);
    let old_params = g.nonterminal("old_style_parameter_list", true);
    let old_param_items = g.nonterminal("old_style_parameter_items", false);
    let old_param = g.nonterminal("old_style_parameter", true);
    let old_declarations = g.nonterminal("old_style_parameter_declarations", false);
    let parenthesized_header = g.nonterminal("parenthesized_function_header", false);
    let parenthesized_definition_header = g.nonterminal("parenthesized_definition_header", false);
    let function_pointer_body = g.nonterminal("function_pointer_declarator", true);
    let typedef_function_pointer = g.nonterminal("typedef_function_pointer", false);
    let prototype_params = g.nonterminal("prototype_parameters", false);
    let prototype_scope = g.nonterminal("prototype_parameter_scope", false);
    let parameter_wrapper = g.nonterminal("unresolved_parameter_wrapper", true);
    let definition_params = g.nonterminal("definition_parameters", false);
    let named_parameter_declarator = g.nonterminal("named_parameter_declarator", false);
    let abstract_parameter_declarator = g.nonterminal("abstract_parameter_declarator", false);
    let parameter_array = g.nonterminal("parameter_array_declarator", false);
    let for_declarator = g.nonterminal("for_declarator", false);
    let for_declarator_list = g.nonterminal("for_declarator_list", false);
    let preproc_replacement = g.nonterminal("preprocessor_replacement", false);
    let primary = g.nonterminal("primary_expression", false);
    let args = g.nonterminal("argument_list", true);
    let arg_items = g.nonterminal("argument_items", false);
    let type_argument = g.nonterminal("macro_type_argument", true);
    let macro_invocation = g.nonterminal("unresolved_macro_invocation", true);
    let macro_statement = g.nonterminal("unresolved_macro_statement", true);
    let macro_statement_call = g.nonterminal("unresolved_macro_call", true);
    let macro_statement_head = g.nonterminal("unresolved_macro_head", false);
    let operator_argument = g.nonterminal("unresolved_operator_argument", true);
    let macro_definition = g.nonterminal("unresolved_macro_definition", true);
    let conditional_operand = g.nonterminal("conditional_expression_fragment", true);
    let extension_expr = g.nonterminal("extension_expression", true);
    let linkage_spec = g.nonterminal("linkage_specification", true);
    let declaration_list = g.nonterminal("declaration_list", true);
    let attribute_group = g.nonterminal("attribute_group", false);
    let gnu_attribute = g.nonterminal("attribute_specifier", true);
    let c23_attribute = g.nonterminal("attribute_declaration", true);
    let ms_declspec = g.nonterminal("ms_declspec_modifier", true);
    let attribute_list = g.nonterminal("attribute_list", false);
    let attribute = g.nonterminal("attribute", true);
    let attribute_name = g.nonterminal("attribute_name", true);
    let attributes = g.nonterminal("attribute_specifier_sequence", false);
    let optional_attributes = g.nonterminal("optional_attributes", false);
    let conditional_attributes = g.nonterminal("conditional_attribute_specifier", true);
    let unresolved_attribute = g.nonterminal("unresolved_attribute", true);
    let unresolved_attributes = g.nonterminal("unresolved_attribute_sequence", false);
    let unresolved_modifier = g.nonterminal("unresolved_declaration_modifier", true);
    let unresolved_modifiers = g.nonterminal("unresolved_declaration_modifiers", false);
    let attributed_matched = g.nonterminal("attributed_statement", true);
    let attributed_unmatched = g.nonterminal("unmatched_attributed_statement", true);
    let asm_expression = g.nonterminal("gnu_asm_expression", true);
    let asm_qualifiers = g.nonterminal("gnu_asm_qualifiers", false);
    let asm_qualifier = g.nonterminal("gnu_asm_qualifier", true);
    let asm_sections = g.nonterminal("gnu_asm_sections", false);
    let asm_outputs = g.nonterminal("gnu_asm_output_operand_list", true);
    let asm_inputs = g.nonterminal("gnu_asm_input_operand_list", true);
    let asm_operands = g.nonterminal("gnu_asm_operands", false);
    let asm_operand = g.nonterminal("gnu_asm_operand", true);
    let asm_clobbers = g.nonterminal("gnu_asm_clobber_list", true);
    let asm_registers = g.nonterminal("gnu_asm_registers", false);
    let asm_labels = g.nonterminal("gnu_asm_goto_list", true);
    let asm_label_names = g.nonterminal("gnu_asm_label_names", false);
    let asm_empty_operands = g.nonterminal("gnu_asm_empty_operand_sections", true);
    let asm_empty_inputs = g.nonterminal("gnu_asm_empty_input_clobber_prefix", true);
    let asm_empty_clobbers = g.nonterminal("gnu_asm_empty_clobber_goto_prefix", true);
    let terminal_labels = g.nonterminal("terminal_labels", false);
    let terminal_label = g.nonterminal("terminal_label", false);
    let terminal_case = g.nonterminal("terminal_case_label", true);
    let terminal_named = g.nonterminal("terminal_named_label", true);
    let typed_enum_body = g.nonterminal("typed_enumerator_list", true);
    let enum_prefix = g.nonterminal("enumerator_prefix", false);
    let unresolved_typedef = g.nonterminal("unresolved_type_definition", true);
    let typedef_words = g.nonterminal("unresolved_typedef_words", false);
    let typedef_word = g.nonterminal("unresolved_typedef_keyword", true);
    let ms_try = g.nonterminal("ms_try_statement", true);
    let ms_handler = g.nonterminal("ms_exception_handler", false);
    let ms_except = g.nonterminal("ms_except_clause", true);
    let ms_finally = g.nonterminal("ms_finally_clause", true);
    let ms_leave = g.nonterminal("ms_leave_statement", true);

    g.production(enum_prefix, []);
    g.production(enum_prefix, [enum_prefix, enumerator, comma]);
    g.production(enum_prefix, [enum_prefix, preproc_line]);
    g.production(typed_enum_body, [enum_prefix]);
    g.production(typed_enum_body, [enum_prefix, enumerator]);
    g.production(
        enum_def,
        [
            kenum,
            name_token,
            colon,
            base_type,
            lb,
            typed_enum_body,
            rb,
            semi,
        ],
    );
    g.production(enum_def, [kenum, name_token, colon, base_type, semi]);

    g.production(unresolved_typedef, [ktypedef, typedef_words, semi]);
    g.production(typedef_words, [typedef_word, typedef_word]);
    g.production(typedef_words, [typedef_words, typedef_word]);
    let typedef_keyword_rules = [ksigned, kunsigned, kshort, klong, kint]
        .map(|word| (word, g.production_id(typedef_word, [word])));

    g.production(ms_try, [k_try, compound_stmt, ms_handler]);
    g.production(ms_handler, [ms_except]);
    g.production(ms_handler, [ms_finally]);
    g.production(ms_except, [k_except, lp, expr, rp, compound_stmt]);
    g.production(ms_finally, [k_finally, compound_stmt]);
    g.production(ms_leave, [k_leave, semi]);

    g.production(
        asm_expression,
        [k_asm, asm_qualifiers, lp, string_literal, asm_sections, rp],
    );
    g.production(asm_qualifiers, []);
    g.production(asm_qualifiers, [asm_qualifiers, asm_qualifier]);
    for keyword in [kvolatile, asm_volatile, kinline, kgoto] {
        g.production(asm_qualifier, [keyword]);
    }
    g.production(asm_sections, []);
    g.production(asm_sections, [asm_outputs]);
    g.production(asm_sections, [asm_outputs, asm_inputs]);
    g.production(asm_sections, [asm_outputs, asm_inputs, asm_clobbers]);
    g.production(
        asm_sections,
        [asm_outputs, asm_inputs, asm_clobbers, asm_labels],
    );
    for section in [asm_outputs, asm_inputs] {
        g.production(section, [colon]);
        g.production(section, [colon, asm_operands]);
    }
    g.production(asm_operands, [asm_operand]);
    g.production(asm_operands, [asm_operands, comma, asm_operand]);
    g.production(asm_operand, [string_literal, lp, expr, rp]);
    g.production(
        asm_operand,
        [ls, name_token, rs, string_literal, lp, expr, rp],
    );
    g.production(asm_clobbers, [colon]);
    g.production(asm_clobbers, [colon, asm_registers]);
    g.production(asm_registers, [string_literal]);
    g.production(asm_registers, [asm_registers, comma, string_literal]);
    g.production(asm_labels, [colon]);
    g.production(asm_labels, [colon, asm_label_names]);
    g.production(asm_label_names, [name_token]);
    g.production(asm_label_names, [asm_label_names, comma, name_token]);
    // The shared lexer keeps adjacent colons in one token.
    g.production(asm_empty_operands, [scope_resolution]);
    g.production(asm_empty_inputs, [scope_resolution]);
    g.production(asm_empty_inputs, [scope_resolution, asm_registers]);
    g.production(asm_empty_clobbers, [scope_resolution]);
    g.production(asm_empty_clobbers, [scope_resolution, asm_label_names]);
    g.production(asm_sections, [asm_empty_operands]);
    g.production(asm_sections, [asm_empty_operands, asm_clobbers]);
    g.production(asm_sections, [asm_empty_operands, asm_clobbers, asm_labels]);
    g.production(asm_sections, [asm_outputs, asm_empty_inputs]);
    g.production(asm_sections, [asm_outputs, asm_empty_inputs, asm_labels]);
    g.production(asm_sections, [asm_outputs, asm_inputs, asm_empty_clobbers]);
    g.production(asm_sections, [asm_empty_operands, asm_empty_clobbers]);

    g.production(terminal_labels, [terminal_label]);
    g.production(terminal_labels, [terminal_labels, terminal_label]);
    g.production(terminal_label, [terminal_case]);
    g.production(terminal_label, [terminal_named]);
    let terminal_label_rules = [
        g.production_id(terminal_case, [kcase, expr, colon]),
        g.production_id(terminal_case, [kcase, expr, ellipsis, expr, colon]),
        g.production_id(terminal_case, [kdefault, colon]),
        g.production_id(terminal_named, [name_token, colon]),
    ];

    let gnu_attribute_rule =
        g.production_id(gnu_attribute, [k_attribute, lp, lp, attribute_list, rp, rp]);
    g.production(gnu_attribute, [k_attribute, lp, lp, rp, rp]);
    let c23_attribute_rule =
        g.production_id(c23_attribute, [attribute_open, attribute_list, rs, rs]);
    let ms_declspec_rule = g.production_id(ms_declspec, [k_declspec, lp, attribute_list, rp]);
    g.production(attribute_group, [gnu_attribute]);
    let c23_attribute_group_rule = g.production_id(attribute_group, [c23_attribute]);
    g.production(attribute_group, [ms_declspec]);
    g.production(attribute_name, [name_token]);
    g.production(attribute_name, [kconst]);
    g.production(attribute_name, [extra_qualifier]);
    g.production(attribute, [attribute_name]);
    g.production(attribute, [attribute_name, args]);
    g.production(attribute, [name_token, scope_resolution, attribute_name]);
    g.production(
        attribute,
        [name_token, scope_resolution, attribute_name, args],
    );
    g.production(attribute_list, [attribute]);
    g.production(attribute_list, [attribute_list, comma, attribute]);
    let attribute_sequence_rule = g.production_id(attributes, [attribute_group]);
    g.production(attributes, [attributes, attribute_group]);
    let empty_optional_attributes_rule = g.production_id(optional_attributes, []);
    g.production(optional_attributes, [attributes]);
    g.production(optional_attributes, [conditional_attributes]);
    let conditional_attributes_rule = g.production_id(
        conditional_attributes,
        [preproc_lines, attributes, preproc_lines],
    );
    g.production(unresolved_attribute, [name_token]);
    g.production(unresolved_attribute, [name_token, args]);
    let field_call_attr = g.nonterminal("field_call_attribute", false);
    let field_call_attrs = g.nonterminal("field_call_attributes", false);
    g.production(field_call_attr, [name_token, args]);
    g.production(field_call_attrs, [field_call_attr]);
    g.production(field_call_attrs, [field_call_attrs, field_call_attr]);
    g.production(unresolved_attributes, [unresolved_attribute]);
    g.production(
        unresolved_attributes,
        [unresolved_attributes, unresolved_attribute],
    );
    let unresolved_modifier_rule = g.production_id(unresolved_modifier, [id]);
    g.production(unresolved_modifiers, [unresolved_modifier]);
    g.production(
        unresolved_modifiers,
        [unresolved_modifiers, unresolved_modifier],
    );

    g.production(translation_unit, [top_items]);
    g.production(top_items, []);
    g.production(top_items, [top_items, top_item]);
    g.production(top_item, [semi]);
    g.production(top_item, [macro_invocation]);
    g.production(top_item, [macro_definition]);
    g.production(top_item, [storage, macro_statement_call]);
    g.production(top_item, [storage, macro_statement_call, compound_stmt]);
    g.production(top_item, [linkage_spec]);
    g.production(top_item, [attributes, semi]);
    g.production(top_item, [asm_expression, semi]);
    g.production(top_item, [unresolved_typedef]);
    // Standalone header/footer macro identifier immediately before `#endif`
    // (e.g. `NON_EMPTY_TRANSLATION_UNIT` or target-pragma guard macros).
    let bare_macro_endif_rule =
        g.production_id(top_item, [id, preproc_endif_tok, directive_newline]);
    g.production(translation_unit, [top_items, id, preproc_endif_tok]);
    g.production(macro_invocation, [call_expr, semi]);
    g.production(macro_invocation, [macro_statement_call]);
    g.production(macro_definition, [macro_statement_call, compound_stmt]);
    let conditional_line_rule =
        g.production_id(conditional_line, [preproc_conditional, directive_newline]);
    g.production(preproc_lines, [conditional_line]);
    g.production(preproc_lines, [preproc_lines, conditional_line]);
    g.production(linkage_spec, [kextern, string, decl]);
    g.production(linkage_spec, [kextern, string, func_def]);
    g.production(linkage_spec, [kextern, string, declaration_list]);
    g.production(declaration_list, [lb, top_items, rb]);
    let mut ordinary_conditional_line = None;
    for directive in [
        preproc_include,
        preproc_def,
        preproc_error,
        preproc_conditional,
        preproc_pragma,
        preproc_undef,
    ] {
        let line_rule = g.production_id(preproc_line, [directive, directive_newline]);
        if directive == preproc_conditional {
            ordinary_conditional_line = Some(line_rule);
        }
        g.production(translation_unit, [top_items, directive]);
    }
    for item in [
        preproc_line,
        struct_def,
        enum_def,
        typedef_decl,
        func_def,
        decl,
    ] {
        g.production(top_item, [item]);
    }

    // Keep angle brackets as operators. A global <...> terminal can win over
    // `<` and swallow a relational expression.
    g.production(preproc_include, [preproc_include_tok, lt, include_name, gt]);
    g.production(preproc_include, [preproc_include_tok, string]);
    g.production(preproc_include, [preproc_include_tok, pp_id]);
    g.production(preproc_include, [preproc_include_tok, pp_id, args]);
    let identifier_name_rule = g.production_id(name_token, [id]);
    let identifier_decl_name_rule = g.production_id(declarator_name, [id]);
    let known_name_rule = g.production_id(name_token, [type_id]);
    let known_decl_name_rule = g.production_id(declarator_name, [type_id]);
    let ordinary_name_rule = g.production_id(name_token, [ordinary_id]);
    let ordinary_decl_name_rule = g.production_id(declarator_name, [ordinary_id]);
    g.production(typedef_declarator_name, [name_token]);
    g.production(preproc_replacement, [preproc_token]);
    g.production(preproc_replacement, [preproc_replacement, preproc_token]);
    g.production(include_name, [pp_id]);
    g.production(include_name, [include_name, slash, pp_id]);
    g.production(include_name, [include_name, dot, pp_id]);
    g.production(include_name, [include_name, minus, pp_id]);
    g.production(
        preproc_def,
        [preproc_define_tok, pp_id, preproc_replacement],
    );
    g.production(preproc_def, [preproc_define_tok, pp_id]);
    g.production(preproc_error, [preproc_error_tok]);
    g.production(preproc_error, [preproc_error_tok, preproc_error_message]);
    g.production(preproc_error_message, [preproc_error_item]);
    g.production(
        preproc_error_message,
        [preproc_error_message, preproc_error_item],
    );
    g.production(preproc_error_item, [preproc_token]);
    let conditional_shift_rules = [
        (
            g.production_id(preproc_conditional, [preproc_if_tok, expr]),
            preproc_if_tok,
        ),
        (
            g.production_id(preproc_conditional, [preproc_ifdef_tok, pp_id]),
            preproc_ifdef_tok,
        ),
        (
            g.production_id(preproc_conditional, [preproc_ifndef_tok, pp_id]),
            preproc_ifndef_tok,
        ),
        (
            g.production_id(preproc_conditional, [preproc_elif_tok, expr]),
            preproc_elif_tok,
        ),
        (
            g.production_id(preproc_conditional, [preproc_elifdef_tok, pp_id]),
            preproc_elifdef_tok,
        ),
        (
            g.production_id(preproc_conditional, [preproc_elifndef_tok, pp_id]),
            preproc_elifndef_tok,
        ),
        (
            g.production_id(preproc_conditional, [preproc_else_tok]),
            preproc_else_tok,
        ),
        (
            g.production_id(preproc_conditional, [preproc_endif_tok]),
            preproc_endif_tok,
        ),
    ];
    let ordinary_conditional_line = ordinary_conditional_line.unwrap();
    for lookahead in [
        id,
        ordinary_id,
        type_id,
        pp_id,
        number,
        unresolved_number,
        string,
        char_lit,
        ktrue,
        kfalse,
        knull,
        k_generic,
        ktypeof,
        k_builtin_available,
        kdefined,
        lp,
        lb,
        rb,
        rp,
        comma,
        semi,
        not,
        tilde,
        minus,
        plus,
        star,
        amp,
        inc,
        dec,
        k_extension,
        ksizeof,
        k_asm,
        kreturn,
        kbreak,
        kcontinue,
        kgoto,
        kif,
        kelse,
        kwhile,
        kdo,
        kfor,
        kswitch,
        kcase,
        kdefault,
        k_try,
        k_leave,
    ] {
        g.allow_conflict(conditional_line_rule, ordinary_conditional_line, lookahead);
    }
    for &(_, lookahead) in &conditional_shift_rules {
        g.allow_conflict(conditional_line_rule, ordinary_conditional_line, lookahead);
    }
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        g.allow_conflict(empty_optional_attributes_rule, shift_rule, lookahead);
        g.allow_conflict(conditional_attributes_rule, shift_rule, lookahead);
    }
    g.production(preproc_undef, [preproc_undef_tok, pp_id]);
    g.production(preproc_pragma, [preproc_pragma_tok, preproc_replacement]);

    for tok in [
        pp_id,
        number,
        unresolved_number,
        string,
        char_lit,
        kdefined,
        arrow,
        inc,
        dec,
        shl_assign,
        shr_assign,
        plus_assign,
        minus_assign,
        star_assign,
        slash_assign,
        percent_assign,
        and_assign,
        or_assign,
        xor_assign,
        eq,
        neq,
        lte,
        gte,
        shl,
        shr,
        and,
        or,
        assign,
        question,
        colon,
        semi,
        comma,
        dot,
        ellipsis,
        hashhash,
        hash,
        lp,
        rp,
        lb,
        rb,
        ls,
        rs,
        plus,
        minus,
        star,
        slash,
        percent,
        amp,
        pipe,
        caret,
        tilde,
        not,
        lt,
        gt,
    ] {
        g.production(preproc_token, [tok]);
    }

    for kw in [kstatic, kextern, kinline, kregister, kauto, kthread] {
        g.production(storage, [kw]);
        g.production(storage, [storage, kw]);
    }
    let qualifier_rules = [
        kconst,
        kvolatile,
        krestrict,
        katomic,
        extra_qualifier,
        ms_pointer_modifier,
    ]
    .map(|kw| (kw, g.production_id(type_qualifier, [kw])));
    g.production(type_qualifier, [alignment]);
    let alignment_expression = g.production_id(alignment, [kalign, lp, assign_expr, rp]);
    g.production(alignment, [kalign, lp, type_name, rp]);
    let type_qualifiers_single = g.production_id(type_qualifiers, [type_qualifier]);
    g.production(type_qualifiers, [type_qualifiers, type_qualifier]);
    let attribute_qualifier_rule = g.production_id(type_qualifiers, [attribute_group]);
    g.production(type_qualifiers, [type_qualifiers, attribute_group]);

    for kw in [kchar, kshort, kint, klong, kfloat, kdouble, ksigned, k_bool] {
        g.production(base_type, [kw]);
    }
    let unsigned_type_rule = g.production_id(base_type, [kunsigned]);
    for words in [
        vec![ksigned, kchar],
        vec![ksigned, kshort],
        vec![ksigned, kshort, kint],
        vec![kshort, kint],
        vec![ksigned, kint],
        vec![ksigned, klong],
        vec![ksigned, klong, kint],
        vec![klong, kint],
        vec![ksigned, klong, klong],
        vec![ksigned, klong, klong, kint],
        vec![klong, klong, kint],
        vec![kunsigned, kshort, kint],
        vec![kunsigned, klong, kint],
        vec![kunsigned, klong, klong, kint],
        vec![kunsigned, kint],
        vec![kunsigned, klong],
        vec![kunsigned, kchar],
        vec![kunsigned, kshort],
        vec![klong, klong],
        vec![klong, kdouble],
        vec![kunsigned, klong, klong],
    ] {
        primitive_orders(
            &mut g,
            base_type,
            &words,
            &mut Vec::new(),
            &typedef_keyword_rules,
        );
    }
    g.production(base_type, [kunsigned, type_qualifiers, kchar]);
    g.production(type_atom, [base_type]);
    let known_type_rule = g.production_id(type_atom, [type_id]);
    for tag in [kstruct, kunion] {
        let tag_type_rule = g.production_id(type_atom, [tag, name_token]);
        for &(shift_rule, lookahead) in &conditional_shift_rules {
            g.allow_conflict(tag_type_rule, shift_rule, lookahead);
        }
    }
    g.production(type_atom, [kenum, name_token]);
    let inline_struct_type_rule = g.production_id(type_atom, [inline_struct]);
    g.production(type_atom, [macro_type]);
    g.production(type_atom, [atomic_type]);
    // C23 §6.7.2.5 / GNU `typeof(expr)` and `typeof(type-name)` type specifier.
    let typeof_type = g.nonterminal("typeof_type_specifier", true);
    g.production(type_atom, [typeof_type]);
    g.production(typeof_type, [ktypeof, lp, expr, rp]);
    g.production(typeof_type, [ktypeof, lp, type_name, rp]);
    g.production(atomic_type, [katomic, lp, type_name, rp]);
    g.production(macro_type, [name_token, lp, type_name, rp]);
    g.production(macro_type, [name_token, lp, macro_type_items, rp]);
    g.production(macro_type_items, [type_name, comma, type_name]);
    g.production(macro_type_items, [comma, type_name]);
    g.production(macro_type_items, [macro_type_items, comma, type_name]);
    g.production(type_core, [type_atom]);
    g.production(type_core, [kvoid]);
    g.production(param_core, [type_atom]);
    let unresolved_parameter_type = g.production_id(param_core, [id]);
    for (qualified, core) in [(type_spec, type_core), (param_type_spec, param_core)] {
        g.production(qualified, [core]);
        g.production(qualified, [type_qualifiers, core]);
        g.production(qualified, [core, type_qualifiers]);
        g.production(qualified, [type_qualifiers, core, type_qualifiers]);
    }
    // ISO C11 §6.10.1 preprocessor directives between qualifier and type in parameter lists
    // (handled via `spec_prefix` below to share the exact same LR prefix state).
    g.production(declaration_type_spec, [type_spec]);
    let unresolved_pointer_rule = g.production_id(unresolved_pointer, [star]);
    g.production(unresolved_pointer, [unresolved_pointer, star]);
    g.production(unresolved_pointer, [star, type_qualifiers]);
    g.production(
        unresolved_pointer,
        [unresolved_pointer, star, type_qualifiers],
    );

    let empty_pointer_rule = g.production_id(ptr_stars, []);
    g.allow_conflict(empty_pointer_rule, unresolved_pointer_rule, star);
    g.production(ptr_stars, [ptr_stars, star]);
    g.production(ptr_stars, [ptr_stars, star, type_qualifiers]);
    let declaration_pointer_rule = g.production_id(declaration_pointer, [ptr_stars]);
    let modified_pointer_rule =
        g.production_id(declaration_pointer, [ptr_stars, unresolved_modifiers]);
    // Qualifier macro before pointer stars, e.g. `struct connection __maybe_unused *conn;`.
    g.production(declaration_pointer, [unresolved_modifiers, pointer_chain]);
    for rule in [
        g.production_id(pointer_chain, [star]),
        g.production_id(pointer_chain, [star, type_qualifiers]),
    ] {
        g.allow_conflict(empty_pointer_rule, rule, star);
    }
    g.production(pointer_chain, [pointer_chain, star]);
    g.production(pointer_chain, [pointer_chain, star, type_qualifiers]);
    g.production(function_pointer_prefix, [declaration_pointer]);
    g.production(function_pointer_prefix, [call_modifier, ptr_stars]);
    g.production(function_pointer_prefix, [unresolved_modifiers, ptr_stars]);
    // ISO C11 §6.7.6 non-empty array declarator suffix (shared by `function_pointer`,
    // pointer-to-array parameters like `int (*pipes)[2]`, and abstract pointer-to-array casts).
    let nonempty_param_array = g.nonterminal("nonempty_parameter_array_declarator", false);
    g.production(
        abstract_function_pointer,
        [lp, pointer_chain, rp, prototype_params],
    );
    g.production(
        abstract_function_pointer,
        [lp, pointer_chain, rp, nonempty_param_array],
    );
    // Parameter declarators share their outer scope with named function pointers.
    g.production(
        abstract_parameter_pointer,
        [lp, pointer_chain, rp, prototype_params],
    );
    g.production(
        abstract_function_pointer,
        [lp, call_modifier, pointer_chain, rp, prototype_params],
    );
    g.production(
        abstract_function_pointer,
        [
            lp,
            unresolved_modifiers,
            pointer_chain,
            rp,
            prototype_params,
        ],
    );

    g.production(type_name, [type_spec, ptr_stars]);
    g.production(type_name, [unresolved_modifiers, type_spec, ptr_stars]);
    g.production(type_name, [type_spec, ptr_stars, prototype_params]);
    g.production(type_name, [type_spec, ptr_stars, ls, rs]);
    g.production(type_name, [type_spec, ptr_stars, ls, assign_expr, rs]);
    g.production(type_name, [type_spec, ptr_stars, abstract_function_pointer]);
    g.production(compound_literal, [lp, type_name, rp, init_list]);

    for tag in [kstruct, kunion] {
        g.production(inline_struct, [tag, name_token, lb, field_decls, rb]);
        g.production(inline_struct, [tag, name_token, conditional_struct_body]);
        g.production(inline_struct, [tag, lb, field_decls, rb]);
        g.production(
            inline_struct,
            [tag, attributes, name_token, lb, field_decls, rb],
        );
        g.production(inline_struct, [tag, attributes, lb, field_decls, rb]);
    }
    let conditional_struct_body_rule = g.production_id(
        conditional_struct_body,
        [preproc_lines, lb, field_decls, rb, preproc_lines],
    );
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        g.allow_conflict(conditional_struct_body_rule, shift_rule, lookahead);
    }
    g.production(struct_def, [inline_struct, semi]);
    g.production(struct_def, [inline_struct, attributes, semi]);
    // Macro call attributes after a struct/union body (e.g. `struct s { ... } ALIGNED(64);`).
    // Call-only so `struct s { ... } var;` remains unambiguously a variable declaration.
    g.production(struct_def, [inline_struct, field_call_attrs, semi]);
    g.production(field_decls, []);
    g.production(field_decls, [field_decls, field_decl]);
    g.production(field_decls, [field_decls, preproc_line]);
    g.production(field_decl, [declaration_type_spec, field_declarators, semi]);
    g.production(field_decl, [call_expr, semi]);
    g.production(
        field_decl,
        [
            unresolved_modifiers,
            declaration_type_spec,
            field_declarators,
            semi,
        ],
    );
    g.production(field_decl, [enum_field_spec, name_token, semi]);
    g.production(field_declarators, [field_declarator]);
    g.production(
        field_declarators,
        [field_declarators, comma, field_declarator],
    );
    g.production(
        field_declarator,
        [declaration_pointer, name_token, optional_attributes],
    );
    g.production(
        field_declarator,
        [
            declaration_pointer,
            name_token,
            opt_array,
            optional_attributes,
        ],
    );
    g.production(
        field_declarator,
        [
            declaration_pointer,
            name_token,
            opt_array,
            unresolved_attributes,
        ],
    );
    g.production(
        field_declarator,
        [declaration_pointer, name_token, field_call_attrs],
    );
    g.production(
        field_declarator,
        [declaration_pointer, function_pointer_body],
    );
    g.production(
        field_declarator,
        [declaration_pointer, name_token, colon, assign_expr],
    );
    g.production(field_declarator, [colon, assign_expr]);
    g.production(
        field_declarator,
        [
            declaration_pointer,
            lp,
            function_pointer_prefix,
            name_token,
            rp,
            optional_attributes,
        ],
    );
    g.production(
        field_declarator,
        [
            declaration_pointer,
            lp,
            function_pointer_prefix,
            name_token,
            rp,
            opt_array,
            optional_attributes,
        ],
    );
    g.production(field_decl, [inline_struct, semi]);

    g.production(enum_def, [kenum, name_token, lb, enum_list, rb, semi]);
    g.production(
        enum_def,
        [kenum, name_token, lb, enum_list, comma, rb, semi],
    );
    g.production(enum_def, [kenum, lb, enum_list, rb, semi]);
    g.production(enum_def, [kenum, lb, enum_list, comma, rb, semi]);
    g.production(enum_def, [kenum, name_token, semi]);
    g.production(enum_def, [enum_field_spec, attributes, semi]);
    g.production(enum_def, [enum_field_spec, field_call_attrs, semi]);
    g.production(enum_list, [enumerator]);
    g.production(enum_list, [enum_list, comma, enumerator]);
    g.production(conditional_enumerator, [preproc_lines, enumerator]);
    g.production(enum_list, [conditional_enumerator]);
    g.production(enum_list, [enum_list, comma, conditional_enumerator]);
    g.production(enum_list, [enum_list, conditional_line]);
    let conditional_enumerator_tail_rule =
        g.production_id(enum_list, [enum_list, comma, preproc_lines]);
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        g.allow_conflict(conditional_enumerator_tail_rule, shift_rule, lookahead);
    }
    g.production(enumerator, [name_token]);
    g.production(enumerator, [name_token, assign, assign_expr]);
    g.production(enum_field_spec, [kenum, lb, enum_list, rb]);
    g.production(enum_field_spec, [kenum, lb, enum_list, comma, rb]);
    g.production(enum_field_spec, [kenum, name_token, lb, enum_list, rb]);
    g.production(
        enum_field_spec,
        [kenum, name_token, lb, enum_list, comma, rb],
    );

    g.production(
        typedef_decl,
        [
            ktypedef,
            declaration_type_spec,
            typedef_declarator_list,
            semi,
        ],
    );
    g.production(typedef_decl, [k_extension, typedef_decl]);
    g.production(typedef_declarator_list, [typedef_declarator]);
    g.production(
        typedef_declarator_list,
        [typedef_declarator_list, comma, typedef_declarator],
    );
    g.production(typedef_declarator_list, [typedef_function_pointer]);
    g.production(
        typedef_declarator_list,
        [unresolved_pointer, typedef_function_pointer],
    );
    g.production(
        typedef_declarator_list,
        [typedef_declarator_list, comma, typedef_function_pointer],
    );
    g.production(
        typedef_declarator_list,
        [
            typedef_declarator_list,
            comma,
            unresolved_pointer,
            typedef_function_pointer,
        ],
    );
    g.production(
        typedef_decl,
        [
            ktypedef,
            kenum,
            name_token,
            lb,
            enum_list,
            rb,
            typedef_alias,
            semi,
        ],
    );
    g.production(
        typedef_decl,
        [ktypedef, kenum, lb, enum_list, rb, typedef_alias, semi],
    );
    g.production(
        typedef_decl,
        [
            ktypedef,
            kenum,
            name_token,
            lb,
            enum_list,
            comma,
            rb,
            typedef_alias,
            semi,
        ],
    );
    g.production(
        typedef_decl,
        [
            ktypedef,
            kenum,
            lb,
            enum_list,
            comma,
            rb,
            typedef_alias,
            semi,
        ],
    );

    let conditional_func_def = g.nonterminal("conditional_function_definition", false);
    g.production(func_def, [scoped_func_def]);
    g.production(func_def, [conditional_func_def]);
    g.production(scoped_func_def, [function_header, compound_stmt]);
    g.production(
        scoped_func_def,
        [function_header, preproc_lines, compound_stmt],
    );
    // Two function headers sharing one body across `#if` / `#else` / `#endif`.
    // Each `function_header` opens a parameter scope, so `conditional_func_def` pops 2.
    let conditional_func_header_else_rule = g.production_id(
        conditional_func_def,
        [
            function_header,
            preproc_else_tok,
            directive_newline,
            function_header,
            conditional_line,
            compound_stmt,
        ],
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            g.allow_conflict(
                directive_rule,
                conditional_func_header_else_rule,
                directive_newline,
            );
        }
    }
    g.production(
        scoped_func_def,
        [old_function_header, old_declarations, compound_stmt],
    );
    g.production(
        old_function_header,
        [
            declaration_specifiers,
            declaration_pointer,
            declarator_name,
            old_params,
        ],
    );
    g.production(old_params, [lp, old_param_items, rp]);
    g.production(old_param_items, [old_param]);
    g.production(old_param_items, [old_param_items, comma, old_param]);
    let old_parameter_name = g.production_id(old_param, [id]);
    g.production(old_param, [ordinary_id]);
    g.production(old_declarations, [decl]);
    g.production(old_declarations, [old_declarations, decl]);
    g.production(
        scoped_func_def,
        [parenthesized_definition_header, compound_stmt],
    );
    g.production(func_def, [parenthesized_header, compound_stmt]);
    g.production(
        parenthesized_header,
        [
            declaration_specifiers,
            lp,
            function_pointer_prefix,
            declarator_name,
            rp,
        ],
    );
    g.production(
        parenthesized_definition_header,
        [
            declaration_specifiers,
            lp,
            function_pointer_prefix,
            declarator_name,
            rp,
            definition_params,
        ],
    );
    // ISO C11 §6.7.6.3 / §6.9.1: function returning a pointer to function.
    g.production(
        parenthesized_definition_header,
        [
            declaration_specifiers,
            lp,
            function_pointer_prefix,
            declarator_name,
            params,
            rp,
            prototype_params,
        ],
    );
    g.production(declaration_base, [declaration_type_spec]);
    g.production(declaration_base, [storage, declaration_type_spec]);
    g.production(
        declaration_base,
        [storage, preproc_lines, declaration_type_spec],
    );
    g.production(
        declaration_base,
        [
            storage,
            preproc_lines,
            type_qualifier,
            preproc_lines,
            declaration_type_spec,
        ],
    );
    g.production(declaration_base, [declaration_type_spec, storage]);
    g.production(declaration_base, [storage, declaration_type_spec, storage]);
    g.production(
        declaration_base,
        [type_qualifiers, storage, declaration_type_spec],
    );
    g.production(
        declaration_base,
        [
            type_qualifiers,
            storage,
            unresolved_modifiers,
            declaration_type_spec,
        ],
    );
    g.production(
        declaration_base,
        [storage, type_qualifiers, storage, declaration_type_spec],
    );
    g.production(
        declaration_base,
        [storage, unresolved_modifiers, declaration_type_spec],
    );
    g.production(
        declaration_base,
        [
            storage,
            unresolved_modifiers,
            storage,
            declaration_type_spec,
        ],
    );
    g.production(
        declaration_base,
        [k_extension, storage, declaration_type_spec],
    );
    let spec_prefix = g.nonterminal("conditional_specifier_prefix", false);
    g.production(spec_prefix, [type_qualifier, preproc_lines]);
    g.production(spec_prefix, [gnu_attribute, preproc_lines]);
    g.production(spec_prefix, [spec_prefix, type_qualifier, preproc_lines]);
    g.production(spec_prefix, [spec_prefix, gnu_attribute, preproc_lines]);
    g.production(
        spec_prefix,
        [spec_prefix, unresolved_modifiers, preproc_lines],
    );
    g.production(declaration_specifiers, [declaration_base]);
    // ISO C11 §6.10.1 qualifier followed by `#endif` / `#if` before parameter type
    // (the leading `#if` is already consumed by `param_items -> ... preproc_lines param`).
    g.production(param_type_spec, [type_qualifier, preproc_lines, param_core]);
    g.production(declaration_specifiers, [spec_prefix, declaration_base]);
    g.production(
        declaration_specifiers,
        [spec_prefix, unresolved_modifiers, declaration_base],
    );
    g.production(
        declaration_specifiers,
        [unresolved_modifiers, declaration_base],
    );
    g.production(
        declaration_specifiers,
        [
            unresolved_modifiers,
            preproc_lines,
            spec_prefix,
            declaration_base,
        ],
    );
    g.production(
        declaration_specifiers,
        [
            unresolved_modifiers,
            preproc_lines,
            spec_prefix,
            unresolved_modifiers,
            declaration_base,
        ],
    );
    g.production(
        declaration_specifiers,
        [unresolved_modifiers, preproc_lines, declaration_base],
    );
    g.production(declaration_specifiers, [call_modifier, declaration_base]);
    g.production(declaration_specifiers, [declaration_base, call_modifier]);
    g.production(
        declaration_specifiers,
        [unresolved_modifiers, declaration_base, call_modifier],
    );
    g.production(
        declaration_specifiers,
        [call_modifier, declaration_base, call_modifier],
    );
    g.production(
        function_header,
        [
            declaration_specifiers,
            declaration_pointer,
            declarator_name,
            definition_params,
        ],
    );
    g.production(
        function_header,
        [
            enum_decl_spec,
            declaration_pointer,
            declarator_name,
            definition_params,
        ],
    );
    g.production(
        func_decl,
        [declaration_pointer, declarator_name, prototype_params],
    );
    g.production(
        func_decl,
        [
            declaration_pointer,
            declarator_name,
            attributes,
            prototype_params,
        ],
    );
    g.production(
        function_header,
        [
            declaration_specifiers,
            declaration_pointer,
            declarator_name,
            attributes,
            definition_params,
        ],
    );
    g.production(params, [lp, rp]);
    g.production(params, [lp, kvoid, rp]);
    g.production(params, [lp, param_items, rp]);
    g.production(params, [lp, variadic_param_items, rp]);
    let prototype_scope_rule = g.production_id(prototype_scope, [params]);
    let wrapped_prototype_scope_rule = g.production_id(prototype_scope, [parameter_wrapper]);
    g.production(parameter_wrapper, [name_token, lp, params, rp]);
    g.production(prototype_params, [prototype_scope, optional_attributes]);
    g.production(prototype_params, [prototype_scope, unresolved_attributes]);
    g.production(
        prototype_params,
        [prototype_scope, asm_expression, optional_attributes],
    );
    let definition_params_rule = g.production_id(definition_params, [params]);
    g.production(definition_params, [params, unresolved_attributes]);
    for &(_, lookahead) in &conditional_shift_rules {
        g.allow_conflict(prototype_scope_rule, definition_params_rule, lookahead);
    }
    g.production(param_items, [param]);
    g.production(param_items, [preproc_lines, param]);
    g.production(param_items, [param_items, comma, param]);
    g.production(param_items, [param_items, comma, preproc_lines, param]);
    g.production(param_items, [param_items, conditional_line]);
    g.production(variadic_param_items, [param_items, comma, ellipsis]);
    g.production(variadic_param_items, [ellipsis]);
    g.production(param, [param_type_spec, named_parameter_declarator]);
    g.production(
        param,
        [kregister, param_type_spec, named_parameter_declarator],
    );
    g.production(
        param,
        [kregister, param_type_spec, abstract_parameter_declarator],
    );
    g.production(
        param,
        [
            unresolved_modifiers,
            param_type_spec,
            named_parameter_declarator,
        ],
    );
    g.production(param, [param_type_spec, abstract_parameter_declarator]);
    g.production(param, [param_type_spec, ptr_stars, function_pointer]);
    g.production(
        param,
        [param_type_spec, ptr_stars, abstract_parameter_pointer],
    );
    g.production(param, [kvoid, ptr_stars, function_pointer]);
    g.production(param, [kvoid, ptr_stars, abstract_parameter_pointer]);
    let const_void_fn_ptr_param =
        g.production_id(param, [type_qualifier, kvoid, ptr_stars, function_pointer]);
    g.production(
        param,
        [type_qualifier, kvoid, ptr_stars, abstract_parameter_pointer],
    );
    g.production(param, [kvoid, type_qualifier, ptr_stars, function_pointer]);
    g.production(
        param,
        [kvoid, type_qualifier, ptr_stars, abstract_parameter_pointer],
    );
    for rule in [
        g.production_id(param, [kvoid, star, named_parameter_declarator]),
        g.production_id(param, [kvoid, star, abstract_parameter_declarator]),
        g.production_id(
            param,
            [kvoid, star, type_qualifiers, named_parameter_declarator],
        ),
        g.production_id(
            param,
            [kvoid, star, type_qualifiers, abstract_parameter_declarator],
        ),
    ] {
        g.allow_conflict(empty_pointer_rule, rule, star);
    }
    for rule in [
        g.production_id(
            param,
            [type_qualifier, kvoid, star, named_parameter_declarator],
        ),
        g.production_id(
            param,
            [type_qualifier, kvoid, star, abstract_parameter_declarator],
        ),
        g.production_id(
            param,
            [
                type_qualifier,
                kvoid,
                star,
                type_qualifiers,
                named_parameter_declarator,
            ],
        ),
        g.production_id(
            param,
            [
                type_qualifier,
                kvoid,
                star,
                type_qualifiers,
                abstract_parameter_declarator,
            ],
        ),
        g.production_id(
            param,
            [kvoid, type_qualifier, star, named_parameter_declarator],
        ),
        g.production_id(
            param,
            [kvoid, type_qualifier, star, abstract_parameter_declarator],
        ),
    ] {
        g.allow_conflict(empty_pointer_rule, rule, star);
    }
    g.production(
        named_parameter_declarator,
        [ptr_stars, declarator_name, parameter_array],
    );
    g.production(
        named_parameter_declarator,
        [ptr_stars, declarator_name, parameter_array, attributes],
    );
    g.production(
        named_parameter_declarator,
        [
            ptr_stars,
            declarator_name,
            parameter_array,
            unresolved_attributes,
        ],
    );
    g.production(nonempty_param_array, [ls, rs]);
    g.production(nonempty_param_array, [ls, assign_expr, rs]);
    g.production(nonempty_param_array, [ls, star, rs]);
    g.production(nonempty_param_array, [nonempty_param_array, ls, rs]);
    g.production(
        nonempty_param_array,
        [nonempty_param_array, ls, assign_expr, rs],
    );
    g.production(nonempty_param_array, [nonempty_param_array, ls, star, rs]);
    g.production(abstract_parameter_declarator, [ptr_stars, parameter_array]);
    g.production(parameter_array, []);
    g.production(parameter_array, [parameter_array, ls, rs]);
    g.production(parameter_array, [parameter_array, ls, assign_expr, rs]);
    g.production(parameter_array, [parameter_array, ls, star, rs]);
    g.production(
        parameter_array,
        [parameter_array, ls, kstatic, assign_expr, rs],
    );
    g.production(
        parameter_array,
        [parameter_array, ls, type_qualifier, assign_expr, rs],
    );
    g.production(
        parameter_array,
        [parameter_array, ls, type_qualifier, star, rs],
    );
    g.production(
        parameter_array,
        [
            parameter_array,
            ls,
            kstatic,
            type_qualifier,
            assign_expr,
            rs,
        ],
    );
    g.production(
        parameter_array,
        [
            parameter_array,
            ls,
            type_qualifier,
            kstatic,
            assign_expr,
            rs,
        ],
    );

    let enum_decl_spec_rule = g.production_id(enum_decl_spec, [enum_field_spec]);
    g.production(enum_decl_spec, [storage, enum_field_spec]);
    g.production(enum_decl_spec, [type_qualifiers, enum_field_spec]);
    g.production(enum_decl_spec, [storage, type_qualifiers, enum_field_spec]);
    g.production(decl, [declaration_specifiers, init_declarator_list, semi]);
    // Top-level/block initialized declarator with `#if` / `#elif` / `#else` branches
    // where each branch carries its own terminating `;`.
    let cond_init_branch = g.nonterminal("conditional_initializer_branch", false);
    let cond_init_branches = g.nonterminal("conditional_initializer_branches", false);
    let cond_init_elif_rule = g.production_id(
        cond_init_branch,
        [preproc_elif_tok, expr, directive_newline, assign_expr, semi],
    );
    let cond_init_elifdef_rule = g.production_id(
        cond_init_branch,
        [
            preproc_elifdef_tok,
            pp_id,
            directive_newline,
            assign_expr,
            semi,
        ],
    );
    let cond_init_elifndef_rule = g.production_id(
        cond_init_branch,
        [
            preproc_elifndef_tok,
            pp_id,
            directive_newline,
            assign_expr,
            semi,
        ],
    );
    let cond_init_else_rule = g.production_id(
        cond_init_branch,
        [preproc_else_tok, directive_newline, assign_expr, semi],
    );
    let cond_init_else_error_rule = g.production_id(
        cond_init_branch,
        [
            preproc_else_tok,
            directive_newline,
            preproc_error,
            directive_newline,
        ],
    );
    g.production(cond_init_branches, [cond_init_branch]);
    g.production(cond_init_branches, [cond_init_branches, cond_init_branch]);
    let cond_init_decl_rule = g.production_id(
        decl,
        [
            declaration_specifiers,
            declaration_pointer,
            declarator_name,
            assign,
            assign_expr,
            semi,
            cond_init_branches,
            preproc_endif_tok,
            directive_newline,
        ],
    );
    g.allow_conflict(empty_optional_attributes_rule, cond_init_decl_rule, assign);
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        match lookahead {
            t if t == preproc_elif_tok => {
                g.allow_conflict(directive_rule, cond_init_elif_rule, lp);
            }
            t if t == preproc_elifdef_tok => {
                g.allow_conflict(directive_rule, cond_init_elifdef_rule, pp_id);
            }
            t if t == preproc_elifndef_tok => {
                g.allow_conflict(directive_rule, cond_init_elifndef_rule, pp_id);
            }
            t if t == preproc_else_tok => {
                g.allow_conflict(directive_rule, cond_init_else_rule, directive_newline);
                g.allow_conflict(directive_rule, cond_init_else_error_rule, directive_newline);
            }
            _ => {}
        }
    }
    g.production(decl, [enum_decl_spec, init_declarator_list, semi]);
    g.production(decl, [kstruct, name_token, semi]);
    g.production(decl, [kunion, name_token, semi]);
    g.production(
        decl,
        [declaration_specifiers, function_pointer, opt_init, semi],
    );
    g.production(
        decl,
        [
            declaration_specifiers,
            lp,
            declarator_name,
            nonempty_param_array,
            rp,
            opt_init,
            semi,
        ],
    );
    for prefix in [pointer_chain, unresolved_modifiers] {
        g.production(
            decl,
            [
                declaration_specifiers,
                prefix,
                function_pointer,
                opt_init,
                semi,
            ],
        );
        g.production(
            decl,
            [
                declaration_specifiers,
                prefix,
                lp,
                declarator_name,
                nonempty_param_array,
                rp,
                opt_init,
                semi,
            ],
        );
    }
    let unresolved_type = g.nonterminal("unresolved_type_specifier", true);
    let unresolved_type_rule = g.production_id(unresolved_type, [id]);
    // Known ordinary names cannot become unresolved type candidates.
    let identifier_expression = g.production_id(primary, [id]);
    let ordinary_expression = g.production_id(primary, [ordinary_id]);
    // Unresolved syntax does not add a typedef binding.
    g.production(type_name, [unresolved_type, ptr_stars]);
    // C99 §6.5.2.5 unsized array compound literal type, e.g. `(size_t[]){count}`.
    // Intentionally omits sized `[assign_expr]` so `fn(arr[i])` never enters ABI v4 search.
    g.production(type_name, [unresolved_type, ptr_stars, ls, rs]);
    g.production(
        type_name,
        [unresolved_modifiers, unresolved_type, ptr_stars],
    );
    g.production(
        type_name,
        [unresolved_type, ptr_stars, abstract_function_pointer],
    );
    g.production(type_name, [type_qualifiers, unresolved_type, ptr_stars]);
    g.production(
        type_name,
        [
            unresolved_modifiers,
            type_qualifiers,
            unresolved_type,
            ptr_stars,
        ],
    );
    g.production(type_name, [unresolved_type, type_qualifiers, ptr_stars]);
    g.production(
        type_name,
        [type_qualifiers, unresolved_type, type_qualifiers, ptr_stars],
    );
    let unresolved_declaration_type = g.production_id(declaration_type_spec, [unresolved_type]);
    g.production(declaration_type_spec, [type_qualifiers, unresolved_type]);
    g.production(declaration_type_spec, [unresolved_type, type_qualifiers]);
    g.production(
        declaration_type_spec,
        [type_qualifiers, unresolved_type, type_qualifiers],
    );
    g.production(
        decl,
        [
            unresolved_type,
            unresolved_pointer,
            function_pointer,
            opt_init,
            semi,
        ],
    );
    g.production(
        function_pointer,
        [
            lp,
            function_pointer_prefix,
            declarator_name,
            rp,
            prototype_params,
        ],
    );
    // ISO C11 §6.7.6: array of pointers to functions, e.g. `int (*const f[N])(int)`.
    g.production(
        function_pointer,
        [
            lp,
            function_pointer_prefix,
            declarator_name,
            nonempty_param_array,
            rp,
            prototype_params,
        ],
    );
    g.production(function_pointer, [lp, pointer_chain, declarator_name, rp]);
    g.production(
        function_pointer,
        [
            lp,
            function_pointer_prefix,
            declarator_name,
            rp,
            nonempty_param_array,
        ],
    );
    g.production(
        typedef_function_pointer,
        [
            lp,
            function_pointer_prefix,
            typedef_declarator_name,
            rp,
            prototype_params,
        ],
    );
    g.production(
        function_pointer_body,
        [
            lp,
            function_pointer_prefix,
            name_token,
            rp,
            prototype_params,
        ],
    );
    g.production(init_declarator_list, [init_declarator]);
    g.production(
        init_declarator_list,
        [init_declarator_list, comma, init_declarator],
    );
    g.production(
        init_declarator_list,
        [init_declarator_list, comma, attributes, init_declarator],
    );
    g.production(init_declarator, [ordinary_declarator, opt_init]);
    g.production(
        init_declarator,
        [ordinary_declarator, asm_expression, opt_init],
    );
    // ISO C11 §6.7.6.3: `declaration_pointer` with qualifier macro before `*`.
    // let sec_attr = g.nonterminal("unresolved_call_attribute", false);
    // g.production(sec_attr, [name_token, args]);
    // g.production(init_declarator, [ordinary_declarator, sec_attr, opt_init]);
    g.production(init_declarator, [func_decl]);
    g.production(init_declarator, [parenthesized_func_decl]);
    // ISO C11 §6.7.6.3: declaration of function returning pointer to function.
    // The inner `params` opens a scope that this declaration must pop on reduce.
    let parenthesized_fn_ptr_decl =
        g.nonterminal("parenthesized_function_pointer_declaration", true);
    let parenthesized_fn_ptr_head = g.nonterminal("parenthesized_function_pointer_head", false);
    g.production(init_declarator, [parenthesized_fn_ptr_decl]);
    for (decl_rule, lookahead) in [
        (identifier_decl_name_rule, id),
        (known_decl_name_rule, type_id),
        (ordinary_decl_name_rule, ordinary_id),
    ] {
        g.allow_conflict(empty_pointer_rule, decl_rule, lookahead);
    }
    g.production(
        parenthesized_func_decl,
        [
            lp,
            function_pointer_prefix,
            declarator_name,
            prototype_params,
            rp,
        ],
    );
    let parenthesized_fn_ptr_decl_rule = g.production_id(
        parenthesized_fn_ptr_head,
        [
            lp,
            function_pointer_prefix,
            declarator_name,
            params,
            rp,
            prototype_params,
        ],
    );
    g.production(parenthesized_fn_ptr_decl, [parenthesized_fn_ptr_head]);
    g.allow_conflict(prototype_scope_rule, parenthesized_fn_ptr_decl_rule, rp);
    g.production(
        ordinary_declarator,
        [declaration_pointer, declarator_name, optional_attributes],
    );
    g.production(
        ordinary_declarator,
        [
            declaration_pointer,
            declarator_name,
            opt_array,
            optional_attributes,
        ],
    );
    // Generic attribute/section macros between array declarator and `=` / `;`
    // (e.g. `int x[] __read_mostly = ...;`, `char _license[] SEC("license") = ...;`).
    g.production(
        ordinary_declarator,
        [
            declaration_pointer,
            declarator_name,
            opt_array,
            unresolved_attributes,
        ],
    );
    g.production(
        typedef_declarator,
        [
            declaration_pointer,
            typedef_declarator_name,
            optional_attributes,
        ],
    );
    g.production(
        typedef_declarator,
        [
            declaration_pointer,
            typedef_declarator_name,
            opt_array,
            optional_attributes,
        ],
    );
    g.production(
        typedef_declarator,
        [
            declaration_pointer,
            typedef_declarator_name,
            prototype_params,
        ],
    );
    g.production(typedef_alias, [typedef_declarator_name]);
    g.production(for_declarator, [declaration_pointer, declarator_name]);
    g.production(
        for_declarator,
        [declaration_pointer, declarator_name, opt_array],
    );
    g.production(opt_array, [ls, rs]);
    g.production(opt_array, [ls, assign_expr, rs]);
    g.production(opt_array, [ls, star, rs]);
    g.production(opt_array, [opt_array, ls, rs]);
    g.production(opt_array, [opt_array, ls, assign_expr, rs]);
    g.production(opt_array, [opt_array, ls, star, rs]);
    g.production(opt_init, []);
    g.production(opt_init, [assign, init_value]);
    let conditional_else_expr = g.nonterminal("conditional_else_expression", false);
    let cond_else_expr_rule = g.production_id(
        conditional_else_expr,
        [preproc_else_tok, directive_newline, assign_expr],
    );
    let cond_else_expr_rules = [(cond_else_expr_rule, preproc_else_tok)];
    let opt_init_else_rule =
        g.production_id(opt_init, [assign, assign_expr, conditional_else_expr]);
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        g.allow_conflict(opt_init_else_rule, shift_rule, lookahead);
    }
    g.production(
        opt_init,
        [assign, assign_expr, conditional_else_expr, conditional_line],
    );
    let init_value_expr_rule = g.production_id(init_value, [assign_expr]);
    g.allow_conflict(init_value_expr_rule, cond_else_expr_rule, preproc_else_tok);
    g.allow_conflict(opt_init_else_rule, cond_else_expr_rule, preproc_else_tok);
    g.production(init_value, [init_list]);
    g.production(init_list, [lb, rb]);
    g.production(init_list, [lb, preproc_lines, rb]);
    g.production(init_list, [lb, preproc_line, rb]);
    g.production(init_list, [lb, init_items, rb]);
    g.production(init_list, [lb, init_items, comma, rb]);
    g.production(init_items, [init_item]);
    // X-macro expansion without trailing comma immediately before a brace initializer
    // (e.g. `FOREACH_ITEM(GEN) { NULL, -1 }`).
    g.production(init_items, [call_expr, init_list]);
    g.production(init_items, [init_items, comma, call_expr, init_list]);
    g.production(init_items, [init_items, comma, init_item]);
    g.production(init_items, [init_items, conditional_line]);
    let conditional_else_init_rule = g.production_id(
        init_items,
        [init_items, preproc_else_tok, directive_newline, init_item],
    );
    for directive in [preproc_def, preproc_undef, preproc_error] {
        g.production(init_items, [init_items, directive, directive_newline]);
    }
    g.production(
        init_items,
        [init_items, comma, preproc_error, directive_newline],
    );
    let init_comma_pp_error_rule = g.production_id(
        init_items,
        [
            init_items,
            comma,
            preproc_lines,
            preproc_error,
            directive_newline,
        ],
    );
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        g.allow_conflict(init_comma_pp_error_rule, shift_rule, lookahead);
    }
    g.production(
        init_items,
        [
            init_items,
            comma,
            preproc_lines,
            preproc_error,
            directive_newline,
            conditional_operand,
        ],
    );
    g.production(init_list, [lb, init_items, comma, preproc_lines, rb]);
    for directive in [preproc_def, preproc_undef] {
        g.production(
            init_list,
            [lb, init_items, comma, directive, directive_newline, rb],
        );
        g.production(
            init_list,
            [
                lb,
                init_items,
                comma,
                preproc_lines,
                directive,
                directive_newline,
                rb,
            ],
        );
    }
    g.production(init_item, [init_value]);
    // C99 §6.10.3 function-like macro invocation with trailing empty arguments
    // inside an initializer list (e.g. `CS_ENTRY(0x1301, A, B, C,,,)`),
    // keeping ordinary `call(,);` and `#include MACRO(a,, b)` strictly rejected.
    let trailing_commas = g.nonterminal("trailing_empty_arguments", false);
    g.production(trailing_commas, [comma]);
    g.production(trailing_commas, [trailing_commas, comma]);
    g.production(init_item, [name_token, lp, arg_items, trailing_commas, rp]);
    g.production(
        init_item,
        [
            preproc_lines,
            name_token,
            lp,
            arg_items,
            trailing_commas,
            rp,
        ],
    );
    g.production(init_item, [preproc_lines, init_list]);
    g.production(init_item, [preproc_lines, designators, assign, init_value]);
    for directive in [preproc_def, preproc_undef] {
        g.production(init_item, [directive, directive_newline, init_item]);
    }
    g.production(init_item, [designators, assign, init_value]);
    g.production(init_item, [name_token, colon, init_value]);
    g.production(designators, [designator]);
    g.production(designators, [designators, designator]);
    g.production(designator, [dot, name_token]);
    g.production(designator, [ls, assign_expr, rs]);
    g.production(designator, [range_designator]);
    g.production(
        range_designator,
        [ls, assign_expr, ellipsis, assign_expr, rs],
    );

    g.production(compound_stmt, [lb, rb]);
    g.production(compound_stmt, [lb, block_items, rb]);
    g.production(compound_stmt, [lb, terminal_labels, rb]);
    g.production(compound_stmt, [lb, block_items, terminal_labels, rb]);
    g.production(compound_stmt, [conditional_compound]);
    g.production(compound_stmt, [conditional_if_compound]);
    g.production(compound_stmt, [conditional_plain_compound]);
    // Alternative block openings can share one source closing brace.
    let conditional_compound_rule = g.production_id(
        conditional_compound,
        [
            lb,
            block_items,
            preproc_else_tok,
            directive_newline,
            for_header,
            compound_stmt,
        ],
    );
    let conditional_compound_empty_rule = g.production_id(
        conditional_compound,
        [
            lb,
            preproc_else_tok,
            directive_newline,
            for_header,
            compound_stmt,
        ],
    );
    let conditional_if_compound_rule = g.production_id(
        conditional_if_compound,
        [
            lb,
            block_items,
            preproc_else_tok,
            directive_newline,
            kif,
            lp,
            expr,
            rp,
            compound_stmt,
        ],
    );
    let conditional_if_compound_empty_rule = g.production_id(
        conditional_if_compound,
        [
            lb,
            preproc_else_tok,
            directive_newline,
            kif,
            lp,
            expr,
            rp,
            compound_stmt,
        ],
    );
    let conditional_plain_compound_rule = g.production_id(
        conditional_plain_compound,
        [
            lb,
            block_items,
            preproc_else_tok,
            directive_newline,
            compound_stmt,
        ],
    );
    let conditional_plain_compound_empty_rule = g.production_id(
        conditional_plain_compound,
        [lb, preproc_else_tok, directive_newline, compound_stmt],
    );
    let conditional_do_block_rule = g.production_id(
        conditional_do_block,
        [
            lb,
            block_items,
            preproc_else_tok,
            directive_newline,
            kwhile,
            lp,
            expr,
            rp,
            lb,
            block_items,
            rb,
        ],
    );
    let conditional_do_block_empty_rule = g.production_id(
        conditional_do_block,
        [
            lb,
            preproc_else_tok,
            directive_newline,
            kwhile,
            lp,
            expr,
            rp,
            lb,
            block_items,
            rb,
        ],
    );
    let conditional_do_block_empty_tail_rule = g.production_id(
        conditional_do_block,
        [
            lb,
            block_items,
            preproc_else_tok,
            directive_newline,
            kwhile,
            lp,
            expr,
            rp,
            lb,
            rb,
        ],
    );
    let conditional_do_block_both_empty_rule = g.production_id(
        conditional_do_block,
        [
            lb,
            preproc_else_tok,
            directive_newline,
            kwhile,
            lp,
            expr,
            rp,
            lb,
            rb,
        ],
    );
    let conditional_do_statement_rule = g.production_id(
        do_stmt,
        [
            kdo,
            conditional_do_block,
            kwhile,
            lp,
            expr,
            rp,
            semi,
            preproc_else_tok,
            directive_newline,
            rb,
        ],
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            for rule in [
                conditional_compound_rule,
                conditional_compound_empty_rule,
                conditional_if_compound_rule,
                conditional_if_compound_empty_rule,
                conditional_plain_compound_rule,
                conditional_plain_compound_empty_rule,
                conditional_do_block_rule,
                conditional_do_block_empty_rule,
                conditional_do_block_empty_tail_rule,
                conditional_do_block_both_empty_rule,
                conditional_do_statement_rule,
                conditional_else_init_rule,
            ] {
                g.allow_conflict(directive_rule, rule, directive_newline);
            }
        }
        for &(alt_rule, alt_tok) in &cond_else_expr_rules {
            if lookahead == alt_tok {
                let conflict_la = if alt_tok == preproc_else_tok {
                    directive_newline
                } else if alt_tok == preproc_elif_tok {
                    lp
                } else {
                    pp_id
                };
                g.allow_conflict(directive_rule, alt_rule, conflict_la);
            }
        }
    }
    for bi in [
        stmt,
        decl,
        struct_def,
        enum_def,
        typedef_decl,
        unresolved_typedef,
        preproc_line,
    ] {
        g.production(block_items, [bi]);
        g.production(block_items, [block_items, bi]);
    }
    g.production(macro_statement, [macro_statement_call]);
    let bare_macro_statement_rule = g.production_id(macro_statement, [macro_statement_head]);
    let macro_args = g.nonterminal("macro_argument_list", false);
    g.production(macro_statement_call, [macro_statement_head, macro_args]);

    for rule in [
        g.production_id(stmt, [matched_stmt]),
        g.production_id(stmt, [unmatched_stmt]),
    ] {
        for &(shift_rule, lookahead) in &conditional_shift_rules {
            g.allow_conflict(rule, shift_rule, lookahead);
        }
    }
    g.production(matched_stmt, [core_matched_stmt]);
    g.production(unmatched_stmt, [core_unmatched_stmt]);
    g.production(core_matched_stmt, [non_if_stmt]);
    g.production(core_matched_stmt, [if_stmt]);
    g.production(core_matched_stmt, [while_stmt]);
    g.production(core_matched_stmt, [switch_stmt]);
    g.production(core_matched_stmt, [for_stmt]);
    g.production(core_matched_stmt, [case_stmt]);
    g.production(core_matched_stmt, [labeled_matched]);
    g.production(core_unmatched_stmt, [unmatched_if]);
    g.production(core_unmatched_stmt, [unmatched_while]);
    g.production(core_unmatched_stmt, [unmatched_for]);
    g.production(core_unmatched_stmt, [unmatched_switch]);
    g.production(core_unmatched_stmt, [unmatched_case]);
    g.production(core_unmatched_stmt, [labeled_unmatched]);
    g.production(core_matched_stmt, [attributed_matched]);
    g.production(core_unmatched_stmt, [attributed_unmatched]);
    g.production(attributed_matched, [c23_attribute, matched_stmt]);
    g.production(attributed_unmatched, [c23_attribute, unmatched_stmt]);

    for s in [
        compound_stmt,
        macro_statement,
        ms_try,
        ms_leave,
        do_stmt,
        return_stmt,
        break_stmt,
        continue_stmt,
        goto_stmt,
        expr_stmt,
    ] {
        g.production(non_if_stmt, [s]);
    }

    g.production(
        if_stmt,
        [kif, lp, expr, rp, matched_stmt, kelse, matched_stmt],
    );
    g.production(unmatched_if, [kif, lp, expr, rp, stmt]);
    g.production(
        unmatched_if,
        [kif, lp, expr, rp, matched_stmt, kelse, unmatched_stmt],
    );
    let conditional_if_header_rule = g.production_id(
        conditional_if_header,
        [
            kif,
            lp,
            lp,
            expr,
            rp,
            and,
            preproc_else_tok,
            directive_newline,
            kif,
            lp,
            expr,
            rp,
        ],
    );
    // `if (cond && #if alt)) { #else fallback)) { #endif body }`
    // Two `{` tokens push two scopes; the single `}` pops one and reduce pops the other.
    let cond_if_and_block = g.nonterminal("conditional_if_and_block", false);
    g.production(if_stmt, [cond_if_and_block]);
    let cond_if_and_brace_else_rule = g.production_id(
        cond_if_and_block,
        [
            kif,
            lp,
            logical_and,
            and,
            bit_or,
            rp,
            lb,
            preproc_else_tok,
            directive_newline,
            bit_or,
            rp,
            lb,
            conditional_line,
            block_items,
            rb,
        ],
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            g.allow_conflict(
                directive_rule,
                cond_if_and_brace_else_rule,
                directive_newline,
            );
        }
    }
    let conditional_branch_if_header_rule = g.production_id(
        conditional_if_header,
        [
            kif,
            lp,
            expr,
            rp,
            preproc_else_tok,
            directive_newline,
            kif,
            lp,
            expr,
            rp,
            conditional_line,
        ],
    );
    let conditional_branch_decl_if_header_rule = g.production_id(
        conditional_if_header,
        [
            kif,
            lp,
            expr,
            rp,
            preproc_else_tok,
            directive_newline,
            decl,
            kif,
            lp,
            expr,
            rp,
            conditional_line,
        ],
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            g.allow_conflict(
                directive_rule,
                conditional_branch_if_header_rule,
                directive_newline,
            );
            g.allow_conflict(
                directive_rule,
                conditional_branch_decl_if_header_rule,
                directive_newline,
            );
        }
    }
    g.production(unmatched_if, [conditional_if_header, stmt]);
    g.production(
        if_stmt,
        [conditional_if_header, matched_stmt, kelse, matched_stmt],
    );
    g.production(
        unmatched_if,
        [conditional_if_header, matched_stmt, kelse, unmatched_stmt],
    );
    let if_else_preproc_rule = g.production_id(
        if_stmt,
        [
            kif,
            lp,
            expr,
            rp,
            matched_stmt,
            preproc_lines,
            kelse,
            matched_stmt,
        ],
    );
    let conditional_double_else_rule = g.production_id(
        if_stmt,
        [
            kif,
            lp,
            expr,
            rp,
            matched_stmt,
            preproc_lines,
            kelse,
            matched_stmt,
            preproc_else_tok,
            directive_newline,
            kelse,
            matched_stmt,
        ],
    );
    g.allow_conflict(
        if_else_preproc_rule,
        conditional_double_else_rule,
        preproc_else_tok,
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            g.allow_conflict(
                directive_rule,
                conditional_double_else_rule,
                directive_newline,
            );
        }
    }
    g.production(
        unmatched_if,
        [
            kif,
            lp,
            expr,
            rp,
            matched_stmt,
            preproc_lines,
            kelse,
            unmatched_stmt,
        ],
    );

    g.production(while_stmt, [kwhile, lp, expr, rp, matched_stmt]);
    g.production(unmatched_while, [kwhile, lp, expr, rp, unmatched_stmt]);
    g.production(do_stmt, [kdo, stmt, kwhile, lp, expr, rp, semi]);
    let conditional_do_else_rule = g.production_id(
        do_stmt,
        [
            kdo,
            stmt,
            preproc_else_tok,
            directive_newline,
            stmt,
            kwhile,
            lp,
            expr,
            rp,
            semi,
        ],
    );
    let conditional_do_else_endif_rule = g.production_id(
        do_stmt,
        [
            kdo,
            stmt,
            preproc_else_tok,
            directive_newline,
            stmt,
            conditional_line,
            kwhile,
            lp,
            expr,
            rp,
            semi,
        ],
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            g.allow_conflict(directive_rule, conditional_do_else_rule, directive_newline);
            g.allow_conflict(
                directive_rule,
                conditional_do_else_endif_rule,
                directive_newline,
            );
        }
    }

    g.production(
        for_header,
        [kfor, lp, for_init, semi, opt_expr, semi, opt_expr, rp],
    );
    g.production(for_stmt, [for_header, matched_stmt]);
    g.production(unmatched_for, [for_header, unmatched_stmt]);
    g.production(for_init, []);
    g.production(for_init, [expr]);
    g.production(for_init, [declaration_type_spec, for_declarator_list]);
    g.production(for_declarator_list, [for_declarator, opt_init]);
    g.production(
        for_declarator_list,
        [for_declarator_list, comma, for_declarator, opt_init],
    );
    g.production(opt_expr, []);
    g.production(opt_expr, [expr]);

    g.production(switch_stmt, [kswitch, lp, expr, rp, matched_stmt]);
    g.production(unmatched_switch, [kswitch, lp, expr, rp, unmatched_stmt]);
    let matched_case_rule = g.production_id(case_stmt, [kcase, expr, colon, matched_stmt]);
    let matched_default_rule = g.production_id(case_stmt, [kdefault, colon, matched_stmt]);
    // GNU C extension: case ranges (`case 'A' ... 'Z':`).
    g.production(
        case_stmt,
        [kcase, expr, ellipsis, expr, colon, matched_stmt],
    );
    g.production(unmatched_case, [kcase, expr, colon, unmatched_stmt]);
    g.production(
        unmatched_case,
        [kcase, expr, ellipsis, expr, colon, unmatched_stmt],
    );
    g.production(unmatched_case, [kdefault, colon, unmatched_stmt]);
    let case_pragma_block = g.nonterminal("case_pragma_block", false);
    let pragma_line = g.nonterminal("pragma_line", false);
    g.production(pragma_line, [preproc_pragma, directive_newline]);
    g.production(case_pragma_block, [pragma_line]);
    g.production(case_pragma_block, [conditional_line, pragma_line]);
    g.production(case_pragma_block, [case_pragma_block, pragma_line]);
    // g.production(case_pragma_block, [case_pragma_block, conditional_line]);
    g.production(
        case_stmt,
        [kcase, expr, colon, case_pragma_block, matched_stmt],
    );
    g.production(
        unmatched_case,
        [kcase, expr, colon, case_pragma_block, unmatched_stmt],
    );
    g.production(
        case_stmt,
        [kdefault, colon, case_pragma_block, matched_stmt],
    );
    g.production(
        unmatched_case,
        [kdefault, colon, case_pragma_block, unmatched_stmt],
    );

    g.production(return_stmt, [kreturn, semi]);
    g.production(return_stmt, [kreturn, expr, semi]);
    // Return call whose final argument and closing `);` are duplicated across `#if`/`#else`/`#endif`.
    let cond_return_call_else_rule = g.production_id(
        return_stmt,
        [
            kreturn,
            postfix,
            lp,
            arg_items,
            comma,
            assign_expr,
            rp,
            semi,
            preproc_else_tok,
            directive_newline,
            assign_expr,
            rp,
            semi,
            conditional_line,
        ],
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            g.allow_conflict(
                directive_rule,
                cond_return_call_else_rule,
                directive_newline,
            );
        }
    }
    g.production(break_stmt, [kbreak, semi]);
    g.production(continue_stmt, [kcontinue, semi]);
    g.production(goto_stmt, [kgoto, name_token, semi]);
    g.production(labeled_matched, [name_token, colon, core_matched_stmt]);
    g.production(labeled_unmatched, [name_token, colon, core_unmatched_stmt]);
    g.production(conditional_label, [name_token, colon, preproc_lines]);
    for body in [
        compound_stmt,
        ms_try,
        ms_leave,
        do_stmt,
        return_stmt,
        break_stmt,
        continue_stmt,
        goto_stmt,
        if_stmt,
        while_stmt,
        switch_stmt,
        for_stmt,
        case_stmt,
    ] {
        g.production(labeled_matched, [conditional_label, body]);
        g.production(matched_stmt, [preproc_lines, body]);
    }
    for body in [
        unmatched_if,
        unmatched_while,
        unmatched_switch,
        unmatched_for,
        unmatched_case,
    ] {
        g.production(labeled_unmatched, [conditional_label, body]);
        g.production(unmatched_stmt, [preproc_lines, body]);
    }
    g.production(expr_stmt, [expr, semi]);
    g.production(expr_stmt, [semi]);

    g.production(expr, [comma_expr]);
    let comma_expr_base_rule = g.production_id(comma_expr, [assign_expr]);
    g.production(comma_expr, [comma_expr, comma, assign_expr]);
    g.production(assign_expr, [cond_expr]);
    let assign_expr_op_rule = g.production_id(assign_expr, [unary, assign_op, assign_expr]);
    g.allow_conflict(assign_expr_op_rule, cond_else_expr_rule, preproc_else_tok);
    let assign_expr_else_rule = g.production_id(
        assign_expr,
        [unary, assign_op, assign_expr, conditional_else_expr],
    );
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        g.allow_conflict(assign_expr_else_rule, shift_rule, lookahead);
    }
    g.production(
        assign_expr,
        [
            unary,
            assign_op,
            assign_expr,
            conditional_else_expr,
            conditional_line,
        ],
    );
    for op in [
        assign,
        plus_assign,
        minus_assign,
        star_assign,
        slash_assign,
        percent_assign,
        and_assign,
        or_assign,
        xor_assign,
        shl_assign,
        shr_assign,
    ] {
        g.production(assign_op, [op]);
    }

    g.production(cond_expr, [logical_or]);
    g.production(cond_expr, [logical_or, question, expr, colon, cond_expr]);
    let conditional_else_bit_or = g.nonterminal("conditional_else_bitwise_or", false);
    let cond_else_bit_or_rule = g.production_id(
        conditional_else_bit_or,
        [preproc_else_tok, directive_newline, bit_or],
    );
    let logical_or_base_rule = g.production_id(logical_or, [logical_and]);
    let logical_or_chain_rule = g.production_id(logical_or, [logical_or, or, logical_and]);
    let logical_or_else_rule = g.production_id(
        logical_or,
        [logical_or, or, logical_and, conditional_else_bit_or],
    );
    let logical_and_base_rule = g.production_id(logical_and, [bit_or]);
    let logical_and_chain_rule = g.production_id(logical_and, [logical_and, and, bit_or]);
    g.allow_conflict(logical_and_chain_rule, cond_if_and_brace_else_rule, rp);
    let logical_and_else_rule = g.production_id(
        logical_and,
        [logical_and, and, bit_or, conditional_else_bit_or],
    );
    g.production(logical_and, [logical_and, conditional_line]);
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        for base in [
            logical_or_base_rule,
            logical_or_chain_rule,
            logical_or_else_rule,
            logical_and_base_rule,
            logical_and_chain_rule,
            logical_and_else_rule,
        ] {
            if lookahead == preproc_else_tok {
                g.allow_conflict(base, shift_rule, lookahead);
            } else {
                g.commit_shift(base, shift_rule, lookahead);
            }
        }
        if lookahead == preproc_else_tok {
            g.allow_conflict(shift_rule, cond_else_bit_or_rule, directive_newline);
        }
        g.allow_conflict(cond_else_bit_or_rule, shift_rule, lookahead);
    }
    g.allow_conflict(
        logical_or_chain_rule,
        cond_else_bit_or_rule,
        preproc_else_tok,
    );
    g.allow_conflict(
        logical_and_chain_rule,
        cond_else_bit_or_rule,
        preproc_else_tok,
    );
    g.production(bit_or, [bit_xor]);
    g.production(bit_or, [bit_or, pipe, bit_xor]);
    g.production(bit_or, [bit_or, conditional_line]);
    let bit_xor_base_rule = g.production_id(bit_xor, [bit_and]);
    let bit_xor_chain_rule = g.production_id(bit_xor, [bit_xor, caret, bit_and]);
    g.production(bit_and, [equality]);
    g.production(bit_and, [bit_and, amp, equality]);
    g.production(bit_and, [bit_and, conditional_line]);
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        for base in [bit_xor_base_rule, bit_xor_chain_rule] {
            if lookahead == preproc_else_tok {
                g.allow_conflict(base, shift_rule, lookahead);
            } else {
                g.commit_shift(base, shift_rule, lookahead);
            }
        }
    }
    g.production(equality, [relational]);
    for op in [eq, neq] {
        g.production(equality, [equality, op, relational]);
    }
    g.production(relational, [shift]);
    for op in [lt, lte, gt, gte] {
        g.production(relational, [relational, op, shift]);
    }
    let shift_base_rule = g.production_id(shift, [additive]);
    let shift_ops = [shl, shr].map(|op| g.production_id(shift, [shift, op, additive]));
    g.production(additive, [multiplicative]);
    for op in [plus, minus] {
        g.production(additive, [additive, op, multiplicative]);
    }
    g.production(additive, [additive, conditional_line]);
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        for base in [shift_base_rule].into_iter().chain(shift_ops) {
            if lookahead == preproc_else_tok {
                g.allow_conflict(base, shift_rule, lookahead);
            } else {
                g.commit_shift(base, shift_rule, lookahead);
            }
        }
    }
    g.production(multiplicative, [unary]);
    for op in [star, slash, percent] {
        g.production(multiplicative, [multiplicative, op, unary]);
    }

    g.production(unary, [core_unary]);
    g.production(core_unary, [postfix]);
    g.production(core_unary, [cast_expr]);
    g.production(core_unary, [sizeof_expr]);
    g.production(core_unary, [extension_expr]);
    g.production(unary, [conditional_operand]);
    // Keep a directive sequence outside the recursive unary operand.
    g.production(conditional_operand, [preproc_lines, core_unary]);
    g.production(extension_expr, [k_extension, unary]);
    for op in [not, tilde, minus, plus, star, amp, inc, dec] {
        g.production(core_unary, [op, unary]);
        g.production(sizeof_operand, [op, unary]);
    }
    g.production(cast_expr, [lp, type_name, rp, unary]);
    // Generic macro prefix immediately before a cast (e.g. `NGX_KQUEUE_UDATA_T (uintptr_t) 0`).
    // Restricted to `primary` so `MACRO(TYPE) *var = NULL;` stays a declaration (`macro_type_specifier`).
    let macro_cast_expr_rule = g.production_id(cast_expr, [id, lp, type_name, rp, primary]);
    g.production(sizeof_expr, [ksizeof, lp, type_name, rp]);
    // Exclude direct casts so sizeof(int) + value keeps its addition.
    g.production(sizeof_expr, [ksizeof, sizeof_operand]);
    g.production(sizeof_operand, [postfix]);
    g.production(sizeof_operand, [sizeof_expr]);
    g.production(sizeof_operand, [extension_expr]);

    g.production(postfix, [primary]);
    g.production(postfix, [call_expr]);
    g.production(postfix, [field_expr]);
    g.production(postfix, [subscript_expr]);
    g.production(postfix, [update_expr]);
    g.production(postfix, [compound_literal]);
    g.production(gnu_statement_expr, [lp, compound_stmt, rp]);
    g.production(call_expr, [postfix, args]);
    g.production(field_expr, [postfix, dot, name_token]);
    g.production(field_expr, [postfix, arrow, name_token]);
    g.production(subscript_expr, [postfix, ls, expr, rs]);
    g.production(update_expr, [postfix, inc]);
    g.production(update_expr, [postfix, dec]);

    // C99 §6.10.3 argument lists (including empty macro arguments `f(, a)`, `f(a, , b)`, `f(a, )`,
    // `f(,)` while keeping 0-arg `f()` uniquely `[lp, rp]`), plus brace initializers, statements,
    // and declaration arguments passed to function-like macros.
    let arg_item = g.nonterminal("argument_item", false);
    let leading_commas = g.nonterminal("macro_leading_empty_arguments", false);
    let macro_init_arg = g.nonterminal("macro_initializer_argument", false);
    let macro_init_items = g.nonterminal("macro_initializer_items", false);
    let macro_init_item = g.nonterminal("macro_initializer_item", false);
    let macro_init_value = g.nonterminal("macro_initializer_value", false);
    g.production(macro_init_arg, [lb, macro_init_items, rb]);
    g.production(macro_init_arg, [lb, macro_init_items, comma, rb]);
    g.production(macro_init_items, [macro_init_item]);
    g.production(macro_init_items, [macro_init_items, comma, macro_init_item]);
    g.production(macro_init_item, [macro_init_value]);
    g.production(macro_init_item, [designators, assign, macro_init_value]);
    let macro_init_expr_rule = g.production_id(macro_init_value, [assign_expr]);
    g.production(macro_init_value, [macro_init_arg]);
    g.allow_conflict(macro_init_expr_rule, comma_expr_base_rule, comma);
    let argument_start_rules = [
        g.production_id(args, [lp, rp]),
        g.production_id(args, [lp, arg_items, rp]),
    ];
    g.production(macro_args, [args]);
    // C99 §6.10.3 leading empty macro arguments (`ph_gen(, a, b)`, `ph_gen(,, a, b)`)
    // sharing `arg_items` so state count stays bounded while ordinary `call(,);` and
    // `#include MACRO(a,, b)` remain strictly rejected.
    g.production(leading_commas, [comma]);
    g.production(leading_commas, [leading_commas, comma]);
    let macro_empty_args_start_rule =
        g.production_id(macro_args, [lp, leading_commas, arg_items, rp]);
    for rule in argument_start_rules
        .into_iter()
        .chain([macro_empty_args_start_rule])
    {
        g.allow_conflict(bare_macro_statement_rule, rule, lp);
    }
    g.production(arg_items, [arg_item]);
    g.production(arg_items, [arg_items, comma, arg_item]);
    g.production(arg_items, [arg_items, conditional_line]);
    let conditional_else_arg_rule = g.production_id(
        arg_items,
        [arg_items, preproc_else_tok, directive_newline, arg_item],
    );
    for &(directive_rule, lookahead) in &conditional_shift_rules {
        if lookahead == preproc_else_tok {
            g.allow_conflict(directive_rule, conditional_else_arg_rule, directive_newline);
        }
    }
    for operator in [eq, neq, lt, gt, lte, gte] {
        g.production(operator_argument, [operator]);
    }
    let adjacent_strings = g.nonterminal("adjacent_macro_string", true);
    let adjacent_strings_rule = g.production_id(adjacent_strings, [id, id]);
    let adjacent_strings_ordinary_rule = g.production_id(adjacent_strings, [id, ordinary_id]);
    g.production(adjacent_strings, [adjacent_strings, id]);
    g.production(adjacent_strings, [adjacent_strings, string]);
    // Implicit-context macro token immediately before a member/subscript argument
    // (e.g. `fn(aTHX_ obj->field, arg)` in Perl/embedded-C APIs).
    g.production(adjacent_strings, [adjacent_strings, arrow, name_token]);
    g.production(adjacent_strings, [adjacent_strings, dot, name_token]);
    g.production(adjacent_strings, [adjacent_strings, ls, expr, rs]);
    g.production(arg_item, [adjacent_strings]);
    let arg_item_expr_rule = g.production_id(arg_item, [assign_expr]);
    g.allow_conflict(arg_item_expr_rule, cond_return_call_else_rule, rp);
    g.production(arg_item, [assign_expr, semi]);
    g.production(arg_item, [operator_argument]);
    g.production(arg_item, [storage]);
    g.production(arg_item, [compound_stmt]);
    g.production(arg_item, [macro_init_arg]);
    g.production(arg_item, [type_argument]);
    let opt_arg_init = g.nonterminal("optional_argument_initializer", false);
    g.production(opt_arg_init, []);
    g.production(opt_arg_init, [assign, assign_expr]);
    g.production(
        arg_item,
        [type_spec, declarator_name, parameter_array, opt_arg_init],
    );
    g.production(
        arg_item,
        [
            type_spec,
            pointer_chain,
            declarator_name,
            parameter_array,
            opt_arg_init,
        ],
    );
    g.production(
        arg_item,
        [
            unresolved_type,
            declarator_name,
            parameter_array,
            opt_arg_init,
        ],
    );
    g.production(
        arg_item,
        [
            storage,
            type_spec,
            declarator_name,
            parameter_array,
            opt_arg_init,
        ],
    );
    g.production(
        arg_item,
        [
            storage,
            type_spec,
            pointer_chain,
            declarator_name,
            parameter_array,
            opt_arg_init,
        ],
    );
    g.production(
        arg_item,
        [
            storage,
            unresolved_type,
            declarator_name,
            parameter_array,
            opt_arg_init,
        ],
    );
    g.allow_conflict(unresolved_type_rule, adjacent_strings_rule, id);
    g.allow_conflict(
        unresolved_type_rule,
        adjacent_strings_ordinary_rule,
        ordinary_id,
    );
    g.production(type_argument, [type_spec, pointer_chain]);
    g.production(type_argument, [unresolved_type, pointer_chain]);
    g.production(type_argument, [typeof_type]);
    g.production(type_argument, [type_qualifiers, typeof_type]);
    for known in [base_type, kvoid, type_id] {
        g.production(type_argument, [known]);
        g.production(type_argument, [type_qualifiers, known]);
    }
    for tag in [kstruct, kunion, kenum] {
        let tag_argument_rule = g.production_id(type_argument, [tag, name_token]);
        let qual_tag_argument_rule =
            g.production_id(type_argument, [type_qualifiers, tag, name_token]);
        for &(shift_rule, lookahead) in &conditional_shift_rules {
            g.allow_conflict(tag_argument_rule, shift_rule, lookahead);
            g.allow_conflict(qual_tag_argument_rule, shift_rule, lookahead);
        }
    }
    let macro_statement_head_rule = g.production_id(macro_statement_head, [id]);

    g.allow_conflict(unresolved_declaration_type, unresolved_pointer_rule, star);
    for rule in [
        identifier_expression,
        identifier_name_rule,
        unresolved_type_rule,
        unresolved_modifier_rule,
    ] {
        for lookahead in [
            lp,
            lb,
            rb,
            semi,
            id,
            ordinary_id,
            type_id,
            pp_id,
            number,
            unresolved_number,
            string,
            char_lit,
            ktrue,
            kfalse,
            knull,
            k_generic,
            ktypeof,
            k_builtin_available,
            kdefined,
            ksizeof,
            k_asm,
            not,
            tilde,
            minus,
            plus,
            star,
            amp,
            inc,
            dec,
            k_extension,
            kstatic,
            kextern,
            kinline,
            kregister,
            kauto,
            kthread,
            ktypedef,
            kconst,
            kvolatile,
            krestrict,
            katomic,
            kvoid,
            kchar,
            kshort,
            kint,
            klong,
            kfloat,
            kdouble,
            ksigned,
            kunsigned,
            k_bool,
            kstruct,
            kunion,
            kenum,
            kalign,
            extra_qualifier,
            ms_pointer_modifier,
            k_attribute,
            k_declspec,
            attribute_open,
            call_modifier,
            kif,
            kelse,
            kwhile,
            kdo,
            kfor,
            kswitch,
            kcase,
            kdefault,
            kreturn,
            kbreak,
            kcontinue,
            kgoto,
        ] {
            g.allow_conflict(rule, macro_statement_head_rule, lookahead);
        }
        for &(_, lookahead) in &conditional_shift_rules {
            g.allow_conflict(rule, macro_statement_head_rule, lookahead);
        }
        for lookahead in [preproc_define_tok, preproc_undef_tok] {
            g.allow_conflict(rule, macro_statement_head_rule, lookahead);
        }
    }
    for &(_shift_rule, lookahead) in &conditional_shift_rules {
        g.allow_conflict(unresolved_modifier_rule, unresolved_type_rule, lookahead);
        g.allow_conflict(unresolved_modifier_rule, identifier_expression, lookahead);
        if lookahead == preproc_endif_tok {
            g.allow_conflict(unresolved_modifier_rule, bare_macro_endif_rule, lookahead);
            g.allow_conflict(unresolved_type_rule, bare_macro_endif_rule, lookahead);
            g.allow_conflict(identifier_expression, bare_macro_endif_rule, lookahead);
            g.allow_conflict(identifier_name_rule, bare_macro_endif_rule, lookahead);
            g.allow_conflict(macro_statement_head_rule, bare_macro_endif_rule, lookahead);
        }
    }
    g.allow_conflict(empty_pointer_rule, unresolved_modifier_rule, id);
    g.allow_conflict(declaration_pointer_rule, unresolved_modifier_rule, id);
    g.allow_conflict(modified_pointer_rule, unresolved_modifier_rule, id);
    for lookahead in [
        star,
        id,
        ordinary_id,
        type_id,
        lp,
        rp,
        comma,
        kconst,
        kvolatile,
        krestrict,
        katomic,
        extra_qualifier,
        ms_pointer_modifier,
        kalign,
        k_attribute,
        k_declspec,
        attribute_open,
    ] {
        g.allow_conflict(
            unresolved_modifier_rule,
            unresolved_parameter_type,
            lookahead,
        );
    }
    for (rule, lookahead) in [
        (identifier_name_rule, id),
        (ordinary_name_rule, ordinary_id),
        (known_name_rule, type_id),
    ] {
        for scope_rule in [prototype_scope_rule, wrapped_prototype_scope_rule] {
            g.allow_conflict(scope_rule, rule, lookahead);
        }
    }
    for lookahead in [
        kstatic,
        kextern,
        kinline,
        kregister,
        kauto,
        kthread,
        kconst,
        kvolatile,
        krestrict,
        katomic,
        extra_qualifier,
        ms_pointer_modifier,
        kalign,
        k_attribute,
        k_declspec,
        attribute_open,
        id,
        ordinary_id,
        type_id,
        star,
        lp,
        rp,
        comma,
        semi,
        lb,
        rb,
        ls,
        assign,
    ] {
        g.allow_conflict(unresolved_modifier_rule, unresolved_type_rule, lookahead);
    }
    for (qualifier, rule) in qualifier_rules {
        g.allow_conflict(unsigned_type_rule, rule, qualifier);
    }
    g.allow_conflict(unsigned_type_rule, alignment_expression, kalign);
    for rule in terminal_label_rules {
        for (shift, lookahead) in [
            (matched_case_rule, kcase),
            (matched_default_rule, kdefault),
            (identifier_name_rule, id),
            (ordinary_name_rule, ordinary_id),
            (known_name_rule, type_id),
        ] {
            g.allow_conflict(rule, shift, lookahead);
        }
    }
    g.allow_conflict(c23_attribute_group_rule, c23_attribute_rule, attribute_open);
    for (rule, lookahead) in [
        (identifier_expression, id),
        (ordinary_expression, ordinary_id),
        (known_name_rule, type_id),
    ] {
        g.allow_conflict(c23_attribute_group_rule, rule, lookahead);
    }
    for lookahead in [
        k_attribute,
        k_declspec,
        attribute_open,
        id,
        ordinary_id,
        type_id,
        star,
        lp,
    ] {
        g.allow_conflict(attribute_sequence_rule, attribute_qualifier_rule, lookahead);
    }
    for (rule, lookahead) in [
        (gnu_attribute_rule, k_attribute),
        (c23_attribute_rule, attribute_open),
        (ms_declspec_rule, k_declspec),
    ] {
        g.allow_conflict(unsigned_type_rule, rule, lookahead);
        g.allow_conflict(inline_struct_type_rule, rule, lookahead);
    }
    for (rule, lookahead) in [
        (identifier_name_rule, id),
        (ordinary_name_rule, ordinary_id),
        (known_name_rule, type_id),
    ] {
        g.allow_conflict(inline_struct_type_rule, rule, lookahead);
        g.allow_conflict(enum_decl_spec_rule, rule, lookahead);
        g.allow_conflict(empty_optional_attributes_rule, rule, lookahead);
    }
    g.allow_conflict(type_qualifiers_single, const_void_fn_ptr_param, kvoid);
    // Macro types share identifier prefixes with declarations, casts, and calls.
    g.allow_conflict(identifier_name_rule, unresolved_type_rule, lp);
    g.allow_conflict(identifier_expression, macro_cast_expr_rule, lp);
    g.allow_conflict(identifier_name_rule, macro_cast_expr_rule, lp);
    g.allow_conflict(unresolved_type_rule, macro_cast_expr_rule, lp);
    g.allow_conflict(macro_statement_head_rule, macro_cast_expr_rule, lp);
    g.allow_conflict(known_name_rule, known_type_rule, lp);
    g.allow_conflict(identifier_name_rule, identifier_expression, lp);
    g.allow_conflict(ordinary_name_rule, ordinary_expression, lp);
    g.allow_conflict(identifier_name_rule, unresolved_parameter_type, lp);
    for lookahead in [id, ordinary_id, type_id] {
        g.allow_conflict(identifier_name_rule, unresolved_parameter_type, lookahead);
    }
    for lookahead in [comma, rp] {
        g.allow_conflict(unresolved_parameter_type, old_parameter_name, lookahead);
    }
    for (candidate, lookahead) in [
        (unresolved_type_rule, star),
        (unresolved_type_rule, lp),
        (unresolved_type_rule, rp),
        (unresolved_type_rule, ls),
        (unresolved_parameter_type, star),
        (unresolved_parameter_type, id),
        (unresolved_parameter_type, lp),
    ] {
        g.allow_conflict(candidate, identifier_expression, lookahead);
    }
    g.production(primary, [pp_id]);
    g.production(primary, [number]);
    g.production(primary, [unresolved_number]);
    g.production(string_literal, [string]);
    g.production(string_literal, [string_literal, string]);
    g.production(string_literal, [name_token, string]);
    let string_literal_name_rule = g.production_id(string_literal, [string_literal, name_token]);
    g.production(string_literal, [string_literal, name_token, args]);
    for rule in argument_start_rules {
        g.commit_shift(string_literal_name_rule, rule, lp);
    }
    g.production(string_literal, [string_literal, conditional_line]);
    let primary_string_rule = g.production_id(primary, [string_literal]);
    for &(shift_rule, lookahead) in &conditional_shift_rules {
        g.commit_shift(primary_string_rule, shift_rule, lookahead);
    }
    g.production(primary, [char_lit]);
    g.production(primary, [ktrue]);
    g.production(primary, [kfalse]);
    g.production(primary, [knull]);
    g.production(primary, [generic_selection]);
    g.production(primary, [builtin_available_expr]);
    g.production(
        builtin_available_expr,
        [k_builtin_available, lp, availability_specs, comma, star, rp],
    );
    g.production(availability_specs, [availability_spec]);
    g.production(
        availability_specs,
        [availability_specs, comma, availability_spec],
    );
    g.production(availability_spec, [id, availability_version]);
    g.production(availability_version, [number]);
    g.production(availability_version, [number, number]);
    g.production(
        generic_selection,
        [k_generic, lp, assign_expr, comma, generic_associations, rp],
    );
    g.production(generic_associations, [generic_association]);
    g.production(
        generic_associations,
        [generic_associations, comma, generic_association],
    );
    g.production(generic_association, [type_name, colon, assign_expr]);
    g.production(generic_association, [kdefault, colon, assign_expr]);
    g.production(primary, [kdefined, lp, pp_id, rp]);
    g.production(primary, [kdefined, pp_id]);
    let parenthesized_expression_rule = g.production_id(primary, [lp, expr, rp]);
    g.allow_conflict(
        parenthesized_expression_rule,
        conditional_if_header_rule,
        and,
    );
    g.production(primary, [gnu_statement_expr]);
    g.production(primary, [asm_expression]);

    g.classify_names(id);
    for (lhs, child) in [
        (ordinary_declarator, 1),
        (function_pointer, 2),
        (func_decl, 1),
        (function_header, 2),
        (old_function_header, 2),
        (old_param, 0),
        (parenthesized_header, 3),
        (parenthesized_definition_header, 3),
        (parenthesized_func_decl, 2),
        (parenthesized_fn_ptr_head, 2),
        (named_parameter_declarator, 1),
        (for_declarator, 1),
        (enumerator, 0),
    ] {
        g.bind_name(lhs, child, ordinary_id);
    }
    g.bind_name(typedef_declarator, 1, type_id);
    g.bind_name(typedef_function_pointer, 2, type_id);
    g.bind_name(typedef_alias, 0, type_id);

    g.scope_on_shift(compound_stmt, lb, 0, 1);
    g.scope_on_shift(compound_stmt, rb, 1, 0);
    g.scope_on_shift(macro_init_arg, lb, 0, 1);
    g.scope_on_shift(macro_init_arg, rb, 1, 0);
    g.scope_on_shift(conditional_compound, lb, 0, 1);
    // The alternate block and its for header each open a scope.
    g.pop_scope_on_reduce(conditional_compound, 2);
    g.scope_on_shift(conditional_if_compound, lb, 0, 1);
    g.pop_scope_on_reduce(conditional_if_compound, 1);
    g.scope_on_shift(conditional_plain_compound, lb, 0, 1);
    g.pop_scope_on_reduce(conditional_plain_compound, 1);
    g.scope_on_shift(cond_if_and_block, lb, 0, 1);
    g.scope_on_shift(cond_if_and_block, rb, 1, 0);
    g.pop_scope_on_reduce(cond_if_and_block, 1);
    g.scope_on_shift(conditional_do_block, lb, 0, 1);
    g.scope_on_shift(conditional_do_block, rb, 1, 0);
    g.scope_on_shift(do_stmt, rb, 1, 0);
    g.scope_on_shift(params, lp, 0, 1);
    g.scope_on_shift(old_params, lp, 0, 1);
    g.scope_on_shift(abstract_function_pointer, lp, 0, 1);
    g.pop_scope_on_reduce(abstract_function_pointer, 1);
    g.pop_scope_on_reduce(prototype_scope, 1);
    g.pop_scope_on_reduce(parenthesized_fn_ptr_decl, 1);
    g.pop_scope_on_reduce(scoped_func_def, 1);
    g.pop_scope_on_reduce(conditional_func_def, 2);
    g.scope_on_shift(for_header, lp, 0, 1);
    for loop_statement in [for_stmt, unmatched_for] {
        g.pop_scope_on_reduce(loop_statement, 1);
    }

    g.start(translation_unit);
    g.compile().expect("valid C grammar")
}

fn primitive_orders(
    g: &mut GrammarBuilder,
    lhs: Symbol,
    words: &[Symbol],
    prefix: &mut Vec<Symbol>,
    typedef_keywords: &[(Symbol, ProductionId)],
) {
    if words.is_empty() {
        let rule = g.production_id(lhs, prefix.iter().copied());
        for pair in prefix.windows(2) {
            if let Some(&(_, keyword_rule)) =
                typedef_keywords.iter().find(|&&(word, _)| word == pair[0])
            {
                g.allow_conflict(keyword_rule, rule, pair[1]);
            }
        }
        return;
    }
    for (index, &word) in words.iter().enumerate() {
        if words[..index].contains(&word) {
            continue;
        }
        let mut rest = words.to_vec();
        rest.remove(index);
        prefix.push(word);
        primitive_orders(g, lhs, &rest, prefix, typedef_keywords);
        prefix.pop();
    }
}

fn identifier_pattern() -> Regex {
    Regex::sequence([
        Regex::choice([unicode_class(r"\p{XID_Start}"), Regex::bytes(b"_$")]),
        Regex::choice([unicode_class(r"\p{XID_Continue}"), Regex::byte(b'$')]).zero_or_more(),
    ])
}

fn unicode_class(pattern: &str) -> Regex {
    let hir = regex_syntax::Parser::new()
        .parse(pattern)
        .expect("Unicode identifier property");
    let HirKind::Class(Class::Unicode(class)) = hir.kind() else {
        unreachable!("identifier properties are Unicode classes");
    };
    Regex::choice(
        class
            .iter()
            .flat_map(|range| Utf8Sequences::new(range.start(), range.end()))
            .map(|sequence| {
                Regex::sequence(
                    sequence
                        .as_slice()
                        .iter()
                        .map(|range| Regex::range(range.start, range.end)),
                )
            }),
    )
}

fn number_patterns() -> (Regex, Regex) {
    let decimal_digit = Regex::range(b'0', b'9');
    let tail = |digit: Regex| {
        Regex::choice([digit.clone(), Regex::sequence([Regex::byte(b'\''), digit])]).zero_or_more()
    };
    let separated = |digit: Regex| Regex::sequence([digit.clone(), tail(digit)]);
    let digits = separated(decimal_digit.clone());
    let hex_digit = Regex::choice([
        decimal_digit.clone(),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let hex_digits = separated(hex_digit);
    let unsigned = Regex::bytes(b"uU");
    let width = Regex::choice(["l", "L", "ll", "LL", "wb", "WB"].map(Regex::literal));
    let int_suffix = Regex::choice([
        unsigned.clone(),
        width.clone(),
        Regex::sequence([unsigned.clone(), width.clone()]),
        Regex::sequence([width, unsigned]),
    ])
    .optional();
    let float_suffix = Regex::bytes(b"fFlL").optional();
    let decimal_suffix = Regex::choice([
        Regex::bytes(b"fFlL"),
        Regex::choice(["df", "dd", "dl", "DF", "DD", "DL"].map(Regex::literal)),
    ])
    .optional();
    let exponent = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        digits.clone(),
    ]);
    let hex = Regex::sequence([
        Regex::sequence([Regex::byte(b'0'), Regex::bytes(b"xX")]),
        hex_digits.clone(),
        int_suffix.clone(),
    ]);
    let hex_significand = Regex::choice([
        Regex::sequence([
            hex_digits.clone(),
            Regex::byte(b'.'),
            hex_digits.clone().optional(),
        ]),
        Regex::sequence([Regex::byte(b'.'), hex_digits.clone()]),
        hex_digits,
    ]);
    let hex_float = Regex::sequence([
        Regex::sequence([Regex::byte(b'0'), Regex::bytes(b"xX")]),
        hex_significand,
        Regex::bytes(b"pP"),
        Regex::bytes(b"+-").optional(),
        digits.clone(),
        float_suffix.clone(),
    ]);
    let octal = Regex::sequence([
        Regex::byte(b'0'),
        tail(Regex::range(b'0', b'7')),
        int_suffix.clone(),
    ]);
    let decimal_integer = Regex::sequence([
        Regex::range(b'1', b'9'),
        tail(decimal_digit),
        int_suffix.clone(),
    ]);
    let binary = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"bB"),
        separated(Regex::bytes(b"01")),
        int_suffix,
    ]);
    let decimal_significand = Regex::choice([
        Regex::sequence([digits.clone(), Regex::byte(b'.'), digits.clone().optional()]),
        Regex::sequence([Regex::byte(b'.'), digits.clone()]),
    ]);
    let decimal_float = Regex::choice([
        Regex::sequence([
            decimal_significand.clone(),
            exponent.clone().optional(),
            decimal_suffix.clone(),
        ]),
        Regex::sequence([digits.clone(), exponent, decimal_suffix]),
    ]);
    let unresolved = Regex::sequence([
        Regex::choice([decimal_significand, digits]),
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
    ]);
    (
        Regex::choice([
            hex_float,
            hex,
            octal,
            decimal_integer,
            binary,
            decimal_float,
        ]),
        unresolved,
    )
}

fn continuation_pattern() -> Regex {
    Regex::choice([
        Regex::sequence([Regex::byte(b'\\'), Regex::byte(b'\n')]),
        Regex::sequence([Regex::byte(b'\\'), Regex::literal("\r\n")]),
    ])
}

fn quoted(q: u8) -> Regex {
    Regex::sequence([
        Regex::byte(q),
        Regex::choice([
            escape_pattern(),
            continuation_pattern(),
            not_bytes(&[0, b'\\', b'\r', b'\n', q]),
        ])
        .zero_or_more(),
        Regex::byte(q),
    ])
}

fn quoted_nonempty(q: u8) -> Regex {
    Regex::sequence([
        Regex::byte(q),
        Regex::choice([escape_pattern(), not_bytes(&[0, b'\\', b'\r', b'\n', q])]).one_or_more(),
        Regex::byte(q),
    ])
}

fn escape_pattern() -> Regex {
    let hex = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let octal = Regex::range(b'0', b'7');
    Regex::sequence([
        Regex::byte(b'\\'),
        Regex::choice([
            Regex::bytes(b"'\"?abfnrtv\\"),
            Regex::sequence([octal.clone(), octal.clone().optional(), octal.optional()]),
            Regex::sequence([Regex::byte(b'x'), hex.clone().one_or_more()]),
            Regex::sequence([
                Regex::byte(b'u'),
                hex.clone(),
                hex.clone(),
                hex.clone(),
                hex.clone(),
            ]),
            Regex::sequence([
                Regex::byte(b'U'),
                hex.clone(),
                hex.clone(),
                hex.clone(),
                hex.clone(),
                hex.clone(),
                hex.clone(),
                hex.clone(),
                hex,
            ]),
        ]),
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
    fn context_grammar_uses_abi4_and_keeps_active_prefixes() {
        let context = context_grammar();
        assert_eq!(
            context.modes.common.abi_version,
            ironoak_abi::AMBIGUITY_ABI_VERSION
        );
        assert!(tables().as_ambiguity_abi().is_some());
        assert_eq!(context.classifier_count, 1);
        assert!(!context.classifiers.is_null());
        assert_eq!(grammar() as *const _, &context.modes.common as *const _);
        assert_eq!(mode_grammar() as *const _, &context.modes as *const _);
    }

    #[test]
    fn grammar_has_named_syntax_nodes() {
        let owned = tables();
        let names = owned.symbol_names();
        let flags = owned.symbol_flags();
        for name in [
            "source_file",
            "preproc_include",
            "preproc_def",
            "struct_specifier",
            "enum_specifier",
            "type_definition",
            "function_definition",
            "declaration",
            "compound_statement",
            "if_statement",
            "for_statement",
            "while_statement",
            "do_statement",
            "switch_statement",
            "cast_expression",
            "sizeof_expression",
            "call_expression",
            "field_expression",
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
    fn wave2_c_spec_constructs_positive_and_negative() {
        let language = ironoak::Language::from_grammar(tables()).expect("load C grammar");
        let mut parser = ironoak::Parser::new(language);

        let valid = [
            // ISO C11 §6.10.1 #if/#endif inside declaration-specifier sequences
            "#if USE_VOLATILE\nvolatile\n#endif\nstruct foo x;\n",
            "static\n#if USE_VOLATILE\nvolatile\n#endif\nstruct foo x;\n",
            "const\n#if USE_VOLATILE\nvolatile\n#else\nrestrict\n#endif\nint *p;\n",
            "void f(void) {\n#if USE_VOLATILE\nvolatile\n#endif\nstruct foo x;\n}\n",
            // Stacked #if-guarded GNU __attribute__((...)) + attribute macros before function definitions
            "#if __GNUC__ >= 3\n__attribute__((noinline))\n#endif\n#if USE_COLD\n__attribute__((cold))\n#endif\nMY_EXPORT\nstatic int lzf_compress(const void *in, unsigned int len) { return 0; }\n",
            "MY_API\n#if USE_ATTR\n__attribute__((unused))\n#endif\nint helper(void) { return 1; }\n",
            // ISO C11 Phase 6 adjacent macro-identifier string concatenation
            "int f(void) { return strlen(PREFIX SUFFIX); }\n",
            "int f(void) { return strlen(A B \"tail\"); }\n",
            "int f(void) { return strlen(PREFIX \"mid\" SUFFIX); }\n",
            // Clang __builtin_available
            "int f(void) { if (__builtin_available(macOS 10.11, *)) return 1; return 0; }\n",
            "int f(void) { if (__builtin_available(macOS 10.11.2, iOS 12.0, tvOS 13, *)) return 1; return 0; }\n",
            "int f(void) { return !__builtin_available(macOS 14.0, *); }\n",
        ];
        for src in valid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                !tree.root().has_error(),
                "expected clean C parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Verify adjacent macro concatenation does NOT weaken statement/expression syntax
        let invalid = [
            "int f(void) { return a b; }\n",
            "int f(void) { int x = 0 return x; }\n",
            "int f(void) { if (a b) return 1; return 0; }\n",
            "int f(void) { if (__builtin_available()) return 1; return 0; }\n",
            "int f(void) { if (__builtin_available(macOS 10.11)) return 1; return 0; }\n",
            "int f(void) { if (__builtin_available(macOS, *)) return 1; return 0; }\n",
            "int f(void) { if (__builtin_available(*)) return 1; return 0; }\n",
            "int f(void) { return 1 2; }\n",
        ];
        for src in invalid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                tree.root().has_error(),
                "expected C syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn c_family_scan_spec_constructs_positive_and_negative() {
        let language = ironoak::Language::from_grammar(tables()).expect("load C grammar");
        let mut parser = ironoak::Parser::new(language);

        let valid = [
            // MSVC/IBM __ptr32 / __ptr64 pointer-size qualifiers
            "int f(void) { return ((int)((char *__ptr32 *__ptr32 *)0)[4][214]); }\n",
            "void g(char *__ptr64 p) { (void)p; }\n",
            // Unresolved modifier + type + calling-convention modifier
            "MY_IMPORT int __cdecl open_fn(const char *path);\n",
            // ISO C11 §6.7.6 parenthesized declarator and pointer-to-array parameter
            "static int (*ptr_var);\n",
            "static void mat(int (*pipes)[2], char (*dst)[10 + 1]) { (void)pipes; (void)dst; }\n",
            "static void ev(struct epoll_event (*events)[256]);\n",
            // ISO C11 §6.7.2.2 storage-class / qualifier on enum definition + declarators
            "static enum mode { M_UNSET = -1, M_ON = 0, } g_mode = M_UNSET;\n",
            "const enum { K_A = 1, K_B = 2 } k_val = K_A;\n",
            // Qualified tag / base type arguments in function-like macro invocations
            "int f(void *p) { return container_of(p, const struct entry, node); }\n",
            "int f(void) { return sizeof_macro(const int); }\n",
            // Unresolved-type local declaration with initializer inside macro invocation
            "void f(size_t n) { LOG(size_t saved = n); }\n",
        ];
        for src in valid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                !tree.root().has_error(),
                "expected clean C parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Function call statements with a single identifier arg must remain calls, not declarations.
        let call_tree = parser
            .parse("void work(char *p) { free(p); printf(p); }\n")
            .expect("parse C call statements");
        assert!(!call_tree.root().has_error(), "{}", call_tree.sexp());
        assert!(
            !call_tree
                .sexp()
                .contains("ordinary_function_pointer_declarator"),
            "free(p); misparsed as declaration:\n{}",
            call_tree.sexp()
        );

        // Adversarial negative & precedence checks
        let invalid = [
            "static void bad(int (*pipes)[2;\n",
            "static enum { A = } x;\n",
            "void f(void) { call(,); }\n",
            "#include MACRO(a,, b)\n",
            "int f(void) { return container_of(p, const struct, node); }\n",
            "MY_IMPORT int __cdecl (void);\n",
        ];
        for src in invalid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                tree.root().has_error(),
                "expected C syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn deep_c_spec_completeness_positive_and_negative() {
        let language = ironoak::Language::from_grammar(tables()).expect("load C grammar");
        let mut parser = ironoak::Parser::new(language);

        let valid = [
            // Storage-class before macro declarations/invocations and as macro argument
            "static LIST_HEAD(entries);\n",
            "static PATH_FUNC(path_fn, \"file\")\n",
            "DEFINE_LIST_SORT(static, sort_nodes, struct node, next);\n",
            // ISO C11 §6.7.2.2 enum return type with storage class
            "static enum { M_A = 0, M_B = 1 } pick_mode(int x) { return x ? M_A : M_B; }\n",
            // Attributes before storage + unresolved modifier + type
            "__attribute__((unused)) static MY_NORETURN void die_now(const char *msg, ...) { (void)msg; }\n",
            // ISO C11 §6.7.6.3 register parameter storage class
            "static void walk(register struct node const *n, register unsigned int d) { (void)n; (void)d; }\n",
            // ISO C11 §6.7.6 parenthesized array declarator & §6.7.7 abstract pointer-to-array cast
            "void arrays(void *p) {\n  static const char *(matchbuf[1]);\n  struct node *(buckets[16]);\n  char (*b)[64] = (char (*)[64])p;\n  matchbuf[0] = 0;\n  (void)buckets; (void)b;\n}\n",
            // MSVC __declspec with attribute arguments
            "void aligned(void) { __declspec(align(8)) char buf[64]; (void)buf; }\n",
            // Trailing #define and #ifndef/#error inside initializer lists
            "static int table[] = { 1, 2,\n#define TABLE_LAST 2\n};\n",
            "static int features[] = {\n  1,\n#ifndef HAVE_X\n#error \"missing X\"\n#endif\n  2\n};\n",
            // #if/#else/#endif across initializer items, = RHS, call args, ||, &&, do-while, double else
            "static int ops[] = {\n  1,\n#if USE_FAST\n  2,\n  3\n#else\n  4,\n  0\n#endif\n};\n",
            "int init_cond(int a, int b) {\n  int v =\n#ifdef USE_A\n    a\n#else\n    b\n#endif\n    ;\n  v =\n#ifdef USE_A\n    a\n#else\n    b\n#endif\n    ;\n  return v;\n}\n",
            "int arg_cond(int a, int b, int c) {\n  return call(a,\n#ifdef WIN32\n    b & (c | 1)\n#else\n    (int)b\n#endif\n  );\n}\n",
            "int logic_cond(int a, int b, int c) {\n  if (a && (b ||\n#ifdef DBG\n    c\n#else\n    0\n#endif\n  )) return 1;\n  if (a &&\n#ifdef ALT\n    (b || c)\n#else\n    b\n#endif\n  ) return 2;\n  return 0;\n}\n",
            "int arith_cond(int a, int b) {\n  if (a\n#if FLAG\n    & ~b\n#endif\n  ) return 1;\n  if (a\n#if FLAG\n    + b\n#endif\n    > 0) return 2;\n  return 0;\n}\n",
            "void do_cond(int *r, int fd) {\n  do\n#ifdef USE_EX\n    *r = ex_call(fd);\n#else\n    *r = base_call(fd);\n#endif\n  while (*r < 0);\n}\n",
            "int else_cond(int x) {\n  if (x) { return 1; }\n#ifdef A\n  else { return 2; }\n#else\n  else { return 3; }\n#endif\n}\n",
            "int case_pragma(int fam) {\n  switch (fam) {\n  case 1:\n#if defined(__clang__)\n#pragma clang diagnostic push\n#pragma clang diagnostic ignored \"-Wsign-compare\"\n#endif\n    for (;;) { break; }\n    break;\n  default:\n    break;\n  }\n  return 0;\n}\n",
            // extern "C" linkage must remain clean
            "extern \"C\" { int c_api(void); }\n",
        ];
        for src in valid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                !tree.root().has_error(),
                "expected clean C parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Calls with single identifier argument must stay calls, never declarations
        let calls = parser
            .parse("void cleanup(void *p) { free(p); printf(p); }\n")
            .expect("parse C calls");
        assert!(!calls.root().has_error(), "{}", calls.sexp());
        assert!(
            !calls
                .sexp()
                .contains("ordinary_function_pointer_declarator"),
            "call misparsed as declaration:\n{}",
            calls.sexp()
        );

        let invalid = [
            "static int a[] = { 1 2 };\n",
            "void f(void) { call(1 2); }\n",
            "void f(void) { return a b; }\n",
            "void f(void) { call(,); }\n",
            "#include MACRO(a,, b)\n",
            "void f(void) { int v = 0 1; }\n",
            "void f(void) { int v = 0; v = 1 2; }\n",
            "static enum { A = } f(void) { return A; }\n",
            "void f(void *p) { char (*b)[64] = (char (*)[)p; }\n",
            "void f(void) { static const char *(bad[1); }\n",
            "void f(void) { do a = 1; b = 2; while (c); }\n",
            "void f(void) { if (a + ) return; }\n",
            "void f(void) { if (a b) return; }\n",
            "void f(void) { return; }\nstatic enum { X = } y;\n",
        ];
        for src in invalid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                tree.root().has_error(),
                "expected C syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn smart_c_spec_completeness_positive_and_negative() {
        let language = ironoak::Language::from_grammar(tables()).expect("load C grammar");
        let mut parser = ironoak::Parser::new(language);

        let valid = [
            // ISO C11 §6.7.6.3 / §6.9.1: function returning pointer to function (def & decl)
            "int (*get_writer(const void *obj))(void *, const char *, int) { (void)obj; return 0; }\n",
            "int (*get_writer(const void *obj))(void *, const char *, int);\n",
            // ISO C11 §6.7.6: array of (const) pointers to functions
            "int (*const parsers[4])(const char *, int) = { 0 };\n",
            "static void (*callbacks[])(struct ctx *c) = { 0 };\n",
            // ISO C11 §6.7.6.3: qualified void pointer-to-function parameter
            "static int dispatch(const void *(*lookup)(void *ctx, const char *name)) { return lookup != 0; }\n",
            // Generic attribute/section macro between array declarator and `=` / `;`
            "static int slots[8] ATTR_HOT;\n",
            "char _license[] SEC(\"license\") = LICENSE;\n",
            "static const struct item items[] ATTR_UNUSED = { { .id = 1 } };\n",
            // Macro call attributes after struct/enum closing brace and struct fields; macro decls in struct
            "struct cache_tree { int a; MACRO_DECL(int lock); int b ALIGNED(64); } ALIGNED(64);\n",
            "enum mode { M0 = 0 } PACKED(1);\n",
            // Qualifier macro before pointer stars
            "void f(void) { struct node ATTR_UNUSED *n = 0; (void)n; }\n",
            // Storage-class declaration inside macro wrapper argument
            "WRAP_DECL(static int global_lock);\n",
            // GNU C case ranges
            "int classify(unsigned char c) { switch (c) { case 'A'...'Z': case '0'...'9': return 1; default: return 0; } }\n",
            // C23 §6.7.2.5 / GNU typeof(expr) & typeof(type-name), including inside macro args
            "void f(void) { int x = 1; typeof(x) y = *(volatile typeof(&x)*)&x; (void)y; }\n",
            "void f(void) { p = container_of(node, typeof(*elem), link); }\n",
            // C99 §6.5.2.5 unsized array compound literal with unresolved typedef name
            "void f(size_t count) { trace(EV, (size_t[]){count}); }\n",
            // Standalone guard macro identifier immediately before `#endif`
            "#ifndef HAVE_FEATURE\nint impl(void) { return 0; }\n#else\nEMPTY_TRANSLATION_UNIT\n#endif\n",
            // Preprocessor-guarded parameter qualifier (`#if ... const #endif`)
            "static void *get_sess(void *c,\n#if VER >= 2\n  const\n#endif\n  unsigned char *id, int len);\n",
            // Preprocessor `#if` / `#else` / `#endif` between/sharing function headers
            "#if VARIADIC\nvoid log_msg(int lvl, const char *fmt, ...)\n#else\nvoid log_msg(int lvl, const char *fmt)\n#endif\n{ (void)lvl; (void)fmt; }\n",
            "static int build(int x)\n#if USE_V2\n{ return x + 1; }\n#endif\n",
            // Preprocessor `#if` / `#else` / `#endif` sharing `if` header
            "int stat_any(const char *p) {\n#if USE_A\n  struct statvfs b;\n  if (0 != statvfs(p, &b))\n#else\n  struct statfs b;\n  if (0 != statfs(p, &b))\n#endif\n    return -1;\n  return 0;\n}\n",
            // `#ifdef` / `#elif` / `#else #error` / `#endif` initializer declaration branches
            "const struct api *selected_api =\n#ifdef USE_A\n  &api_a;\n#elif defined(USE_B)\n  &api_b;\n#else\n#error \"no backend\"\n#endif\n",
            // Generic macro prefix immediately before a cast
            "void set_udata(void) { ev.udata = CAST_MACRO (uintptr_t) 0; }\n",
            // Trailing `#undef` after `#endif` and trailing empty macro args in initializer lists
            "static const struct ent table[] = {\n#define E(x) { .v = x }\n  E(1),\n#ifdef EXTRA\n  E(2),\n#endif\n#undef E\n};\n",
            "static const struct cs ciphers[] = {\n  CS_ENTRY(1, A, B,,,),\n#ifdef MORE\n  CS_ENTRY(2, C,,,,),\n#endif\n};\n",
            // X-macro expansion without trailing comma immediately before brace initializer
            "static const struct row rows[] = {\n  FOREACH_ROW(MAKE_ROW)\n  { 0, -1 }\n};\n",
            // Implicit-context macro prefix before member/subscript arg (ordinary_id)
            "int run(struct state *st) { if (exec_cmd(CTX_ARG st->list, st->len) != 0) return -1; return 0; }\n",
            // Conditional return call final argument & conditional `if (a && #if b)) { #else c)) { #endif`
            "int init_cfg(int a, int b) { return setup(a,\n#ifndef NO_B\n  &b);\n#else\n  0);\n#endif\n}\n",
            "int pick(int a, int b, int c) {\n  if (a &&\n#ifndef NO_C\n    ((b == 1) || (c == 2))) {\n#else\n    (b == 1)) {\n#endif\n    return 1;\n  }\n  return 0;\n}\n",
        ];
        for src in valid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                !tree.root().has_error(),
                "expected clean C parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Preserve `struct s { int a; } var;` as a variable declaration (not a struct attribute)
        let struct_var = parser
            .parse("struct pair { int a; } p;\n")
            .expect("parse struct var");
        assert!(!struct_var.root().has_error(), "{}", struct_var.sexp());
        assert!(
            struct_var.sexp().contains("init_declarator_list"),
            "struct variable declaration misparsed:\n{}",
            struct_var.sexp()
        );

        // Preserve calls with single identifier arguments as calls, not declarations
        let calls = parser
            .parse("void cleanup(void *p) { free(p); printf(p); }\n")
            .expect("parse C calls");
        assert!(!calls.root().has_error(), "{}", calls.sexp());
        assert!(
            !calls
                .sexp()
                .contains("ordinary_function_pointer_declarator"),
            "call misparsed as declaration:\n{}",
            calls.sexp()
        );

        let invalid = [
            // Guardrails: empty ordinary call args, empty include macro args, adjacent-ident return
            "void f(void) { call(,); }\n",
            "#include MACRO(a,, b)\n",
            "void f(void) { return a b; }\n",
            // Bad GNU case range, bad typeof, bad array compound literal, bad fn-ptr return
            "void f(int c) { switch (c) { case 'A'...: break; } }\n",
            "void f(void) { typeof( x = 1; }\n",
            "void f(void) { trace((size_t[){1}); }\n",
            "int (*get_writer(int))(int { return 0; }\n",
            // Bad trailing-comma call outside initializer list, bad bare id at top level
            "void f(void) { CS_ENTRY(1, A,,,); }\n",
            "RANDOM_BARE_IDENT\n",
            // Bad macro cast with extra adjacent operand
            "void f(void) { x = CAST_MACRO (int) 1 2; }\n",
        ];
        for src in invalid {
            let tree = parser.parse(src).expect("parse C");
            assert!(
                tree.root().has_error(),
                "expected C syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }
}
