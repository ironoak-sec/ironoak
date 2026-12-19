//! Java syntax grammar built with the shared assembly grammar compiler.

use std::sync::OnceLock;

use ironoak_abi::Grammar;
use ironoak_grammar::{GrammarBuilder, OwnedGrammar, Regex};

pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

#[allow(unused_variables)]
fn build() -> OwnedGrammar {
    let mut b = GrammarBuilder::new();
    b.merge_compatible_states(true);
    b.limits(ironoak_grammar::Limits {
        max_nfa_states: 65_536,
        max_dfa_states: 16_384,
        max_lr_states: 32_768,
        max_lr_items: 24_000_000,
        max_table_entries: 33_554_432,
        ..ironoak_grammar::Limits::default()
    });

    let punct = |b: &mut GrammarBuilder, s: &'static str| b.terminal(s, Regex::literal(s), false);
    let (lp, rp, lb, rb, lc, rc, semi, comma, dot, colon, question, at, arrow, method_ref) = (
        punct(&mut b, "("),
        punct(&mut b, ")"),
        punct(&mut b, "["),
        punct(&mut b, "]"),
        punct(&mut b, "{"),
        punct(&mut b, "}"),
        punct(&mut b, ";"),
        punct(&mut b, ","),
        punct(&mut b, "."),
        punct(&mut b, ":"),
        punct(&mut b, "?"),
        punct(&mut b, "@"),
        punct(&mut b, "->"),
        punct(&mut b, "::"),
    );
    let array_dims = b.terminal(
        "[]",
        Regex::sequence([
            Regex::byte(b'['),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::byte(b']'),
        ]),
        false,
    );
    let at_interface = b.terminal(
        "@interface",
        Regex::sequence([
            Regex::byte(b'@'),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::literal("interface"),
        ]),
        false,
    );

    let op = |b: &mut GrammarBuilder, s: &'static str| b.terminal(s, Regex::literal(s), false);
    let shl = op(&mut b, "<<");
    let (
        assign,
        plus,
        minus,
        star,
        slash,
        percent,
        bang,
        tilde,
        amp,
        pipe,
        caret,
        lt,
        gt,
        le,
        ge,
        eq,
        ne,
        andand,
        oror,
        inc,
        dec,
        plus_eq,
        minus_eq,
        star_eq,
        slash_eq,
        percent_eq,
        amp_eq,
        pipe_eq,
        caret_eq,
        shl_eq,
        shr_eq,
        ushr_eq,
        ellipsis,
    ) = (
        op(&mut b, "="),
        op(&mut b, "+"),
        op(&mut b, "-"),
        op(&mut b, "*"),
        op(&mut b, "/"),
        op(&mut b, "%"),
        op(&mut b, "!"),
        op(&mut b, "~"),
        op(&mut b, "&"),
        op(&mut b, "|"),
        op(&mut b, "^"),
        op(&mut b, "<"),
        op(&mut b, ">"),
        op(&mut b, "<="),
        op(&mut b, ">="),
        op(&mut b, "=="),
        op(&mut b, "!="),
        op(&mut b, "&&"),
        op(&mut b, "||"),
        op(&mut b, "++"),
        op(&mut b, "--"),
        op(&mut b, "+="),
        op(&mut b, "-="),
        op(&mut b, "*="),
        op(&mut b, "/="),
        op(&mut b, "%="),
        op(&mut b, "&="),
        op(&mut b, "|="),
        op(&mut b, "^="),
        op(&mut b, "<<="),
        op(&mut b, ">>="),
        op(&mut b, ">>>="),
        op(&mut b, "..."),
    );

    let kw = |b: &mut GrammarBuilder, s: &'static str| b.terminal(s, Regex::literal(s), true);
    let (
        k_package,
        k_import,
        static_kw,
        k_class,
        k_interface,
        enum_kw,
        extends,
        implements,
        k_throws,
        public,
        protected,
        private,
        abstract_kw,
        final_kw,
        native,
        synchronized,
        transient,
        volatile,
        strictfp,
        void_kw,
        boolean,
        byte,
        short,
        int,
        long,
        char_kw,
        float,
        double,
        new_kw,
        this_kw,
        super_kw,
        return_kw,
        throw_kw,
        if_kw,
        else_kw,
        while_kw,
        do_kw,
        for_kw,
        break_kw,
        continue_kw,
        switch_kw,
        case_kw,
        default_kw,
        try_kw,
        catch_kw,
        finally_kw,
        instanceof_kw,
        assert_kw,
        true_kw,
        false_kw,
        null_kw,
    ) = (
        kw(&mut b, "package"),
        kw(&mut b, "import"),
        kw(&mut b, "static"),
        kw(&mut b, "class"),
        kw(&mut b, "interface"),
        kw(&mut b, "enum"),
        kw(&mut b, "extends"),
        kw(&mut b, "implements"),
        kw(&mut b, "throws"),
        kw(&mut b, "public"),
        kw(&mut b, "protected"),
        kw(&mut b, "private"),
        kw(&mut b, "abstract"),
        kw(&mut b, "final"),
        kw(&mut b, "native"),
        kw(&mut b, "synchronized"),
        kw(&mut b, "transient"),
        kw(&mut b, "volatile"),
        kw(&mut b, "strictfp"),
        kw(&mut b, "void"),
        kw(&mut b, "boolean"),
        kw(&mut b, "byte"),
        kw(&mut b, "short"),
        kw(&mut b, "int"),
        kw(&mut b, "long"),
        kw(&mut b, "char"),
        kw(&mut b, "float"),
        kw(&mut b, "double"),
        kw(&mut b, "new"),
        kw(&mut b, "this"),
        kw(&mut b, "super"),
        kw(&mut b, "return"),
        kw(&mut b, "throw"),
        kw(&mut b, "if"),
        kw(&mut b, "else"),
        kw(&mut b, "while"),
        kw(&mut b, "do"),
        kw(&mut b, "for"),
        kw(&mut b, "break"),
        kw(&mut b, "continue"),
        kw(&mut b, "switch"),
        kw(&mut b, "case"),
        kw(&mut b, "default"),
        kw(&mut b, "try"),
        kw(&mut b, "catch"),
        kw(&mut b, "finally"),
        kw(&mut b, "instanceof"),
        kw(&mut b, "assert"),
        kw(&mut b, "true"),
        kw(&mut b, "false"),
        kw(&mut b, "null"),
    );

    // Contextual keywords.
    let (
        record_kw,
        yield_kw,
        sealed_kw,
        non_sealed_kw,
        permits_kw,
        when_kw,
        module_kw,
        open_kw,
        requires_kw,
        transitive_kw,
        exports_kw,
        opens_kw,
        to_kw,
        uses_kw,
        provides_kw,
        with_kw,
    ) = (
        kw(&mut b, "record"),
        kw(&mut b, "yield"),
        kw(&mut b, "sealed"),
        kw(&mut b, "non-sealed"),
        kw(&mut b, "permits"),
        kw(&mut b, "when"),
        kw(&mut b, "module"),
        kw(&mut b, "open"),
        kw(&mut b, "requires"),
        kw(&mut b, "transitive"),
        kw(&mut b, "exports"),
        kw(&mut b, "opens"),
        kw(&mut b, "to"),
        kw(&mut b, "uses"),
        kw(&mut b, "provides"),
        kw(&mut b, "with"),
    );

    let raw_id = b.terminal("identifier", identifier(), true);
    let number = b.terminal("number_literal", number(), true);
    let string = b.terminal(
        "string_literal",
        Regex::choice([text_block(), quoted(b'"', true)]),
        true,
    );
    let character = b.terminal("character_literal", char_literal(), true);

    let line_comment = Regex::sequence([
        Regex::literal("//"),
        Regex::Bytes(vec![(0, b'\n' - 1), (b'\n' + 1, 255)]).zero_or_more(),
    ]);
    let not_star = Regex::choice([Regex::range(0, b'*' - 1), Regex::range(b'*' + 1, 0xff)]);
    let not_star_or_slash =
        Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, b'/' - 1), (b'/' + 1, 0xff)]);
    let block_comment = Regex::sequence([
        Regex::literal("/*"),
        Regex::choice([
            not_star,
            Regex::sequence([Regex::byte(b'*').one_or_more(), not_star_or_slash]),
        ])
        .zero_or_more(),
        Regex::byte(b'*').one_or_more(),
        Regex::byte(b'/'),
    ]);
    b.skip("whitespace", Regex::bytes(b" \t\r\n\x0c").one_or_more());
    b.skip("line_comment", line_comment);
    b.skip("block_comment", block_comment);

    let nt = |b: &mut GrammarBuilder, s: &'static str| b.nonterminal(s, true);
    let nt_u = |b: &mut GrammarBuilder, s: &'static str| b.nonterminal(s, false);

    let (
        unit,
        items,
        item,
        package_decl,
        import_decl,
        module_decl,
        module_directives,
        module_directive,
        qualified,
        name,
        id,
        stmt_id,
        modifiers,
        modifier,
        annotation,
        annotation_args,
        annotation_kv_list,
        annotation_kv,
        annotation_val,
        annotation_element,
        annotation_array_values,
        types,
        type_params,
        type_param_list,
        type_param,
        type_bound,
        type_args,
        type_arguments,
        type_argument,
        ty,
        unann_ty,
        primitive,
        dims,
        dim,
        param_list,
        param,
        throws_list,
        members,
        member,
        annotation_members,
        annotation_member,
        enum_constants,
        enum_constant,
        var_decls,
        var_decl,
        var_init,
        array_init,
        array_init_vals,
        field_decl,
        method_decl,
        constructor_decl,
        class_decl,
        interface_decl,
        annotation_type_decl,
        enum_decl,
        record_decl,
        block,
        stmts,
        stmt,
        matched_stmt,
        open_stmt,
        simple_stmt,
        local_decl,
        expr,
        assignment,
        conditional,
        logic_or,
        logic_and,
        bit_or,
        bit_xor,
        bit_and,
        equality,
        relational,
        shift_expr,
        additive,
        multiplicative,
        unary,
        unary_not_pm,
        postfix,
        non_qual_postfix,
        primary,
        args,
        arg_list,
        lambda,
        lambda_body,
        for_header,
        for_init,
        for_update,
        switch_body,
        switch_expr,
        new_expr,
    ) = (
        nt(&mut b, "compilation_unit"),
        nt(&mut b, "type_declarations"),
        nt(&mut b, "type_declaration"),
        nt(&mut b, "package_declaration"),
        nt(&mut b, "import_declaration"),
        nt(&mut b, "module_declaration"),
        nt_u(&mut b, "module_directives"),
        nt(&mut b, "module_directive"),
        nt(&mut b, "qualified_name"),
        nt(&mut b, "name"),
        nt_u(&mut b, "ident"),
        nt_u(&mut b, "stmt_ident"),
        nt(&mut b, "modifiers"),
        nt(&mut b, "modifier"),
        nt(&mut b, "annotation"),
        nt(&mut b, "annotation_arguments"),
        nt_u(&mut b, "annotation_kv_list"),
        nt_u(&mut b, "annotation_kv"),
        nt_u(&mut b, "annotation_val"),
        nt(&mut b, "annotation_element"),
        nt(&mut b, "annotation_array_values"),
        nt(&mut b, "type_list"),
        nt(&mut b, "type_parameters"),
        nt_u(&mut b, "type_parameter_list"),
        nt(&mut b, "type_parameter"),
        nt_u(&mut b, "type_bound"),
        nt(&mut b, "type_arguments"),
        nt(&mut b, "type_argument_list"),
        nt(&mut b, "type_argument"),
        nt(&mut b, "type"),
        nt_u(&mut b, "unann_type"),
        nt(&mut b, "primitive_type"),
        nt_u(&mut b, "dims"),
        nt_u(&mut b, "dim"),
        nt(&mut b, "parameters"),
        nt(&mut b, "parameter"),
        nt(&mut b, "throws_list"),
        nt(&mut b, "class_body"),
        nt(&mut b, "class_member"),
        nt(&mut b, "annotation_members"),
        nt(&mut b, "annotation_member"),
        nt_u(&mut b, "enum_constants"),
        nt(&mut b, "enum_constant"),
        nt_u(&mut b, "var_decls"),
        nt_u(&mut b, "var_decl"),
        nt_u(&mut b, "var_init"),
        nt(&mut b, "array_initializer"),
        nt_u(&mut b, "array_init_vals"),
        nt(&mut b, "field_declaration"),
        nt(&mut b, "method_declaration"),
        nt(&mut b, "constructor_declaration"),
        nt(&mut b, "class_declaration"),
        nt(&mut b, "interface_declaration"),
        nt(&mut b, "annotation_type_declaration"),
        nt(&mut b, "enum_declaration"),
        nt(&mut b, "record_declaration"),
        nt(&mut b, "block"),
        nt(&mut b, "statements"),
        nt(&mut b, "statement"),
        nt_u(&mut b, "matched_statement"),
        nt_u(&mut b, "open_statement"),
        nt_u(&mut b, "simple_statement"),
        nt(&mut b, "local_declaration"),
        nt(&mut b, "expression"),
        nt(&mut b, "assignment_expression"),
        nt(&mut b, "conditional_expression"),
        nt_u(&mut b, "logical_or_expression"),
        nt_u(&mut b, "logical_and_expression"),
        nt_u(&mut b, "bitwise_or_expression"),
        nt_u(&mut b, "bitwise_xor_expression"),
        nt_u(&mut b, "bitwise_and_expression"),
        nt_u(&mut b, "equality_expression"),
        nt_u(&mut b, "relational_expression"),
        nt_u(&mut b, "shift_expression"),
        nt(&mut b, "additive_expression"),
        nt(&mut b, "multiplicative_expression"),
        nt(&mut b, "unary_expression"),
        nt_u(&mut b, "unary_not_pm"),
        nt(&mut b, "postfix_expression"),
        nt_u(&mut b, "non_qual_postfix"),
        nt(&mut b, "primary_expression"),
        nt(&mut b, "arguments"),
        nt(&mut b, "argument_list"),
        nt(&mut b, "lambda_expression"),
        nt_u(&mut b, "lambda_body"),
        nt_u(&mut b, "for_header"),
        nt(&mut b, "for_initializer"),
        nt(&mut b, "for_update"),
        nt(&mut b, "switch_body"),
        nt(&mut b, "switch_expression"),
        nt_u(&mut b, "new_expression"),
    );

    // Identifiers: `stmt_id` excludes contextual declaration-leading keywords (`record`, `sealed`, `module`, `open`, `yield`)
    // so they never collide with statement/type starts; `id` includes all of them after types/dots/etc.
    let non_when_stmt_id = nt_u(&mut b, "non_when_stmt_ident");
    for tok in [
        raw_id,
        permits_kw,
        requires_kw,
        transitive_kw,
        exports_kw,
        opens_kw,
        to_kw,
        uses_kw,
        provides_kw,
        with_kw,
    ] {
        b.production(non_when_stmt_id, [tok]);
    }
    b.production(stmt_id, [non_when_stmt_id]);
    b.production(stmt_id, [when_kw]);
    let non_when_id = nt_u(&mut b, "non_when_ident");
    b.production(non_when_id, [non_when_stmt_id]);
    for tok in [record_kw, yield_kw, sealed_kw, module_kw, open_kw] {
        b.production(non_when_id, [tok]);
    }
    b.production(id, [non_when_id]);
    b.production(id, [when_kw]);

    // Qualified names: `qualified` can start with `stmt_id` (safe in statements & types)
    // and continue with any `id` after `.` (so `StopwatchTest.record` works!).
    let any_qualified = nt_u(&mut b, "any_qualified");
    b.production(qualified, [stmt_id]);
    b.production(qualified, [qualified, dot, id]);
    b.production(any_qualified, [id]);
    b.production(any_qualified, [any_qualified, dot, id]);
    b.production(name, [id]);
    b.production(name, [name, dot, id]);

    // Modifiers & annotations: share a single `annotations` prefix to avoid `@Anno` conflicts.
    let annotations = nt_u(&mut b, "annotations");
    b.production(annotations, [annotation]);
    b.production(annotations, [annotations, annotation]);

    for s in [
        public,
        protected,
        private,
        abstract_kw,
        final_kw,
        static_kw,
        native,
        synchronized,
        transient,
        volatile,
        strictfp,
        sealed_kw,
        non_sealed_kw,
    ] {
        b.production(modifier, [s]);
    }
    let member_modifier = nt_u(&mut b, "member_modifier");
    b.production(member_modifier, [modifier]);
    b.production(member_modifier, [default_kw]);
    let mod_tail = nt_u(&mut b, "mod_tail");
    b.production(mod_tail, [modifier]);
    b.production(mod_tail, [mod_tail, modifier]);
    b.production(mod_tail, [mod_tail, annotation]);

    let modifiers_nonempty = nt_u(&mut b, "modifiers_nonempty");
    b.production(modifiers_nonempty, [annotations]);
    b.production(modifiers_nonempty, [annotations, mod_tail]);
    b.production(modifiers_nonempty, [mod_tail]);
    let member_mod_tail = nt_u(&mut b, "member_mod_tail");
    b.production(member_mod_tail, [member_modifier]);
    b.production(member_mod_tail, [member_mod_tail, member_modifier]);
    b.production(member_mod_tail, [member_mod_tail, annotation]);
    b.production(modifiers, []);
    b.production(modifiers, [annotations]);
    b.production(modifiers, [annotations, member_mod_tail]);
    b.production(modifiers, [member_mod_tail]);

    b.production(annotation, [at, any_qualified]);
    b.production(annotation, [at, any_qualified, annotation_args]);
    b.production(annotation_args, [lp, rp]);
    b.production(annotation_args, [lp, conditional, rp]);
    b.production(annotation_args, [lp, annotation, rp]);
    b.production(annotation_args, [lp, lc, annotation_array_values, rc, rp]);
    b.production(annotation_args, [lp, annotation_kv_list, rp]);
    b.production(annotation_kv_list, [annotation_kv]);
    b.production(
        annotation_kv_list,
        [annotation_kv_list, comma, annotation_kv],
    );
    b.production(annotation_kv, [id, assign, annotation_val]);
    b.production(annotation_val, [conditional]);
    b.production(annotation_val, [annotation]);
    b.production(annotation_val, [lc, annotation_array_values, rc]);
    let annotation_array_list = nt_u(&mut b, "annotation_array_list");
    b.production(annotation_array_list, [annotation_val]);
    b.production(
        annotation_array_list,
        [annotation_array_list, comma, annotation_val],
    );
    b.production(annotation_array_values, []);
    b.production(annotation_array_values, [annotation_array_list]);
    b.production(annotation_array_values, [annotation_array_list, comma]);

    // Compilation unit & top-level items.
    b.production(unit, [items]);
    b.production(items, []);
    b.production(items, [items, package_decl]);
    b.production(items, [items, import_decl]);
    b.production(items, [items, item]);
    b.production(items, [items, stmt]);
    b.production(items, [items, method_decl]);
    b.production(items, [items, modifiers_nonempty, method_decl]);
    b.production(items, [items, module_decl]);

    b.production(package_decl, [k_package, any_qualified, semi]);
    b.production(package_decl, [annotations, k_package, any_qualified, semi]);
    b.production(import_decl, [k_import, any_qualified, semi]);
    b.production(import_decl, [k_import, any_qualified, dot, star, semi]);
    b.production(import_decl, [k_import, module_kw, any_qualified, semi]);
    b.production(import_decl, [k_import, static_kw, any_qualified, semi]);
    b.production(
        import_decl,
        [k_import, static_kw, any_qualified, dot, star, semi],
    );

    // Module declarations (Java 9+).
    b.production(
        module_decl,
        [module_kw, any_qualified, lc, module_directives, rc],
    );
    b.production(
        module_decl,
        [open_kw, module_kw, any_qualified, lc, module_directives, rc],
    );
    b.production(
        module_decl,
        [
            annotations,
            module_kw,
            any_qualified,
            lc,
            module_directives,
            rc,
        ],
    );
    b.production(
        module_decl,
        [
            annotations,
            open_kw,
            module_kw,
            any_qualified,
            lc,
            module_directives,
            rc,
        ],
    );
    b.production(module_directives, []);
    b.production(module_directives, [module_directives, module_directive]);
    let qual_list = nt_u(&mut b, "qualified_list");
    b.production(qual_list, [any_qualified]);
    b.production(qual_list, [qual_list, comma, any_qualified]);
    b.production(module_directive, [requires_kw, any_qualified, semi]);
    b.production(
        module_directive,
        [requires_kw, transitive_kw, any_qualified, semi],
    );
    b.production(
        module_directive,
        [requires_kw, static_kw, any_qualified, semi],
    );
    b.production(
        module_directive,
        [requires_kw, transitive_kw, static_kw, any_qualified, semi],
    );
    b.production(
        module_directive,
        [requires_kw, static_kw, transitive_kw, any_qualified, semi],
    );
    b.production(module_directive, [exports_kw, any_qualified, semi]);
    b.production(
        module_directive,
        [exports_kw, any_qualified, to_kw, qual_list, semi],
    );
    b.production(module_directive, [opens_kw, any_qualified, semi]);
    b.production(
        module_directive,
        [opens_kw, any_qualified, to_kw, qual_list, semi],
    );
    b.production(module_directive, [uses_kw, any_qualified, semi]);
    b.production(
        module_directive,
        [provides_kw, any_qualified, with_kw, qual_list, semi],
    );

    // Optional declaration clauses.
    let opt_type_params = nt_u(&mut b, "opt_type_params");
    b.production(opt_type_params, []);
    b.production(opt_type_params, [type_params]);
    let opt_extends_ty = nt_u(&mut b, "opt_extends_ty");
    b.production(opt_extends_ty, []);
    b.production(opt_extends_ty, [extends, ty]);
    let opt_extends_list = nt_u(&mut b, "opt_extends_list");
    b.production(opt_extends_list, []);
    b.production(opt_extends_list, [extends, types]);
    let opt_implements = nt_u(&mut b, "opt_implements");
    b.production(opt_implements, []);
    b.production(opt_implements, [implements, types]);
    let opt_permits = nt_u(&mut b, "opt_permits");
    b.production(opt_permits, []);
    b.production(opt_permits, [permits_kw, types]);
    let opt_throws = nt_u(&mut b, "opt_throws");
    b.production(opt_throws, []);
    b.production(opt_throws, [throws_list]);
    let opt_dims = nt_u(&mut b, "opt_dims");
    b.production(opt_dims, []);
    b.production(opt_dims, [dims]);

    // Type declarations (without epsilon `modifiers` at `item` start so `stmt` and `item` stay disjoint).
    b.production(item, [modifiers_nonempty, class_decl]);
    b.production(item, [class_decl]);
    b.production(item, [modifiers_nonempty, interface_decl]);
    b.production(item, [interface_decl]);
    b.production(item, [modifiers_nonempty, annotation_type_decl]);
    b.production(item, [annotation_type_decl]);
    b.production(item, [modifiers_nonempty, enum_decl]);
    b.production(item, [enum_decl]);
    b.production(item, [modifiers_nonempty, record_decl]);
    b.production(item, [record_decl]);

    b.production(
        class_decl,
        [
            k_class,
            id,
            opt_type_params,
            opt_extends_ty,
            opt_implements,
            opt_permits,
            lc,
            members,
            rc,
        ],
    );
    b.production(
        interface_decl,
        [
            k_interface,
            id,
            opt_type_params,
            opt_extends_list,
            opt_permits,
            lc,
            members,
            rc,
        ],
    );
    b.production(
        annotation_type_decl,
        [at_interface, id, lc, annotation_members, rc],
    );
    b.production(enum_decl, [enum_kw, id, opt_implements, lc, rc]);
    b.production(
        enum_decl,
        [enum_kw, id, opt_implements, lc, semi, members, rc],
    );
    b.production(
        enum_decl,
        [enum_kw, id, opt_implements, lc, enum_constants, rc],
    );
    b.production(
        enum_decl,
        [enum_kw, id, opt_implements, lc, enum_constants, comma, rc],
    );
    b.production(
        enum_decl,
        [
            enum_kw,
            id,
            opt_implements,
            lc,
            enum_constants,
            semi,
            members,
            rc,
        ],
    );
    b.production(
        enum_decl,
        [
            enum_kw,
            id,
            opt_implements,
            lc,
            enum_constants,
            comma,
            semi,
            members,
            rc,
        ],
    );
    b.production(enum_constants, [enum_constant]);
    b.production(enum_constants, [enum_constants, comma, enum_constant]);
    let opt_enum_args = nt_u(&mut b, "opt_enum_args");
    b.production(opt_enum_args, []);
    b.production(opt_enum_args, [lp, args, rp]);
    let opt_enum_body = nt_u(&mut b, "opt_enum_body");
    b.production(opt_enum_body, []);
    b.production(opt_enum_body, [lc, members, rc]);
    b.production(enum_constant, [id, opt_enum_args, opt_enum_body]);
    b.production(
        enum_constant,
        [annotations, id, opt_enum_args, opt_enum_body],
    );

    let opt_params = nt_u(&mut b, "opt_params");
    b.production(opt_params, []);
    b.production(opt_params, [param_list]);
    b.production(
        record_decl,
        [
            record_kw,
            id,
            opt_type_params,
            lp,
            opt_params,
            rp,
            opt_implements,
            lc,
            members,
            rc,
        ],
    );

    // Class & annotation members (single shared `modifiers` prefix).
    b.production(members, []);
    b.production(members, [members, member]);
    b.production(annotation_members, []);
    b.production(annotation_members, [annotation_members, annotation_member]);

    b.production(annotation_member, [modifiers, annotation_element]);
    b.production(annotation_member, [modifiers, field_decl]);
    b.production(annotation_member, [modifiers, class_decl]);
    b.production(annotation_member, [modifiers, interface_decl]);
    b.production(annotation_member, [modifiers, annotation_type_decl]);
    b.production(annotation_member, [modifiers, enum_decl]);
    b.production(annotation_member, [modifiers, record_decl]);
    b.production(annotation_member, [semi]);

    b.production(member, [modifiers, field_decl]);
    b.production(member, [modifiers, method_decl]);
    b.production(member, [modifiers, type_params, method_decl]);
    b.production(member, [modifiers, type_params, annotations, method_decl]);
    b.production(member, [modifiers, constructor_decl]);
    b.production(member, [modifiers, type_params, constructor_decl]);
    b.production(member, [modifiers, class_decl]);
    b.production(member, [modifiers, interface_decl]);
    b.production(member, [modifiers, annotation_type_decl]);
    b.production(member, [modifiers, enum_decl]);
    b.production(member, [modifiers, record_decl]);
    b.production(member, [modifiers, block]);
    b.production(member, [semi]);

    // Fields & variable declarators.
    b.production(field_decl, [unann_ty, var_decls, semi]);
    b.production(var_decls, [var_decl]);
    b.production(var_decls, [var_decls, comma, var_decl]);
    b.production(var_decl, [id, opt_dims]);
    b.production(var_decl, [id, opt_dims, assign, var_init]);
    b.production(var_init, [expr]);
    b.production(var_init, [array_init]);
    b.production(array_init, [lc, rc]);
    b.production(array_init, [lc, comma, rc]);
    b.production(array_init, [lc, array_init_vals, rc]);
    b.production(array_init, [lc, array_init_vals, comma, rc]);
    b.production(array_init_vals, [var_init]);
    b.production(array_init_vals, [array_init_vals, comma, var_init]);

    // Annotation type elements.
    b.production(annotation_element, [unann_ty, id, lp, rp, opt_dims, semi]);
    b.production(
        annotation_element,
        [
            unann_ty,
            id,
            lp,
            rp,
            opt_dims,
            default_kw,
            annotation_val,
            semi,
        ],
    );

    // Methods & constructors (`type_params` attached on `member` so `method_decl` has no leading `<`).
    let method_body = nt_u(&mut b, "method_body");
    b.production(method_body, [block]);
    b.production(method_body, [semi]);
    b.production(
        method_decl,
        [
            unann_ty,
            id,
            lp,
            opt_params,
            rp,
            opt_dims,
            opt_throws,
            method_body,
        ],
    );
    b.production(
        method_decl,
        [void_kw, id, lp, opt_params, rp, opt_throws, method_body],
    );
    b.production(
        constructor_decl,
        [stmt_id, lp, opt_params, rp, opt_throws, block],
    );
    // Compact record constructor: `public Person { ... }`
    b.production(constructor_decl, [stmt_id, block]);

    b.production(throws_list, [k_throws, ty]);
    b.production(throws_list, [throws_list, comma, ty]);

    // Type parameters & type arguments.
    b.production(type_params, [lt, type_param_list, gt]);
    b.production(type_param_list, [type_param]);
    b.production(type_param_list, [type_param_list, comma, type_param]);
    b.production(type_param, [id]);
    b.production(type_param, [annotations, id]);
    b.production(type_param, [id, extends, type_bound]);
    b.production(type_param, [annotations, id, extends, type_bound]);
    b.production(type_bound, [ty]);
    b.production(type_bound, [type_bound, amp, ty]);

    b.production(types, [ty]);
    b.production(types, [types, comma, ty]);

    let p_type_args_empty = b.production_id(type_args, [lt, gt]);
    let p_type_args_list = b.production_id(type_args, [lt, type_arguments, gt]);
    b.production(type_arguments, [type_argument]);
    b.production(type_arguments, [type_arguments, comma, type_argument]);
    b.production(type_argument, [ty]);
    b.production(type_argument, [question]);
    b.production(type_argument, [annotations, question]);
    b.production(type_argument, [question, extends, ty]);
    b.production(type_argument, [annotations, question, extends, ty]);
    b.production(type_argument, [question, super_kw, ty]);
    b.production(type_argument, [annotations, question, super_kw, ty]);

    // Types sharing `qualified` so `a.b.c` stays unambiguous until after the full name.
    let gen_class_ty = nt_u(&mut b, "generic_class_type");
    let class_ty = nt_u(&mut b, "class_type");
    b.production(gen_class_ty, [qualified, type_args]);
    b.production(gen_class_ty, [qualified, dot, annotations, id]);
    b.production(gen_class_ty, [qualified, dot, annotations, id, type_args]);
    b.production(gen_class_ty, [gen_class_ty, dot, id]);
    b.production(gen_class_ty, [gen_class_ty, dot, id, type_args]);
    b.production(gen_class_ty, [gen_class_ty, dot, annotations, id]);
    b.production(
        gen_class_ty,
        [gen_class_ty, dot, annotations, id, type_args],
    );
    b.production(class_ty, [qualified]);
    b.production(class_ty, [gen_class_ty]);

    b.production(dim, [array_dims]);
    b.production(dim, [annotations, array_dims]);
    b.production(dims, [dim]);
    b.production(dims, [dims, dim]);

    b.production(unann_ty, [primitive]);
    b.production(unann_ty, [class_ty]);
    b.production(unann_ty, [primitive, dims]);
    b.production(unann_ty, [class_ty, dims]);
    b.production(ty, [unann_ty]);
    b.production(ty, [annotations, unann_ty]);

    for s in [boolean, byte, short, int, long, char_kw, float, double] {
        b.production(primitive, [s]);
    }

    // Formal parameters (regular, varargs, annotated, receiver `this` / `Outer.this`).
    b.production(param_list, [param]);
    b.production(param_list, [param_list, comma, param]);
    for pm in [
        vec![],
        vec![annotations],
        vec![mod_tail],
        vec![annotations, mod_tail],
    ] {
        let mut p1 = pm.clone();
        p1.extend([unann_ty, id, opt_dims]);
        b.production(param, p1);
        let mut p2 = pm.clone();
        p2.extend([unann_ty, ellipsis, id]);
        b.production(param, p2);
        let mut p3 = pm.clone();
        p3.extend([unann_ty, ellipsis, annotations, id]);
        b.production(param, p3);
        // Left-factor `unann_ty` so `@` shifts cleanly for both `dim` (`@A []`) and varargs (`@A ...`).
        for base in [primitive, class_ty] {
            let mut p4a = pm.clone();
            p4a.extend([base, annotations, ellipsis, id]);
            b.production(param, p4a);
            let mut p4b = pm.clone();
            p4b.extend([base, dims, annotations, ellipsis, id]);
            b.production(param, p4b);
        }
        let mut p5 = pm.clone();
        p5.extend([unann_ty, this_kw]);
        b.production(param, p5);
        let mut p6 = pm;
        p6.extend([unann_ty, qualified, dot, this_kw]);
        b.production(param, p6);
    }

    // Blocks & statements (dangling-else resolved via matched_stmt / open_stmt).
    b.production(block, [lc, rc]);
    b.production(block, [lc, stmts, rc]);
    b.production(stmts, [stmt]);
    b.production(stmts, [item]);
    b.production(stmts, [type_args, this_kw, lp, args, rp, semi]);
    b.production(stmts, [type_args, super_kw, lp, args, rp, semi]);
    b.production(stmts, [stmts, stmt]);
    b.production(stmts, [stmts, item]);
    b.production(stmts, [stmts, type_args, this_kw, lp, args, rp, semi]);
    b.production(stmts, [stmts, type_args, super_kw, lp, args, rp, semi]);

    b.production(stmt, [matched_stmt]);
    b.production(stmt, [open_stmt]);

    b.production(matched_stmt, [simple_stmt]);
    b.production(
        matched_stmt,
        [if_kw, lp, expr, rp, matched_stmt, else_kw, matched_stmt],
    );
    b.production(matched_stmt, [while_kw, lp, expr, rp, matched_stmt]);
    b.production(matched_stmt, [for_kw, lp, for_header, rp, matched_stmt]);
    b.production(matched_stmt, [stmt_id, colon, matched_stmt]);

    b.production(open_stmt, [if_kw, lp, expr, rp, stmt]);
    b.production(
        open_stmt,
        [if_kw, lp, expr, rp, matched_stmt, else_kw, open_stmt],
    );
    b.production(open_stmt, [while_kw, lp, expr, rp, open_stmt]);
    b.production(open_stmt, [for_kw, lp, for_header, rp, open_stmt]);
    b.production(open_stmt, [stmt_id, colon, open_stmt]);

    let opt_for_init = nt_u(&mut b, "opt_for_init");
    let opt_expr = nt_u(&mut b, "opt_expr");
    let opt_for_update = nt_u(&mut b, "opt_for_update");
    b.production(opt_for_init, []);
    b.production(opt_for_init, [for_init]);
    b.production(opt_expr, []);
    b.production(opt_expr, [expr]);
    b.production(opt_for_update, []);
    b.production(opt_for_update, [for_update]);
    b.production(for_init, [local_decl]);
    b.production(for_init, [arg_list]);
    b.production(for_update, [arg_list]);
    b.production(
        for_header,
        [opt_for_init, semi, opt_expr, semi, opt_for_update],
    );
    b.production(for_header, [unann_ty, id, opt_dims, colon, expr]);
    b.production(
        for_header,
        [modifiers_nonempty, unann_ty, id, opt_dims, colon, expr],
    );

    let stmt_expr = nt_u(&mut b, "statement_expression");
    b.production(simple_stmt, [block]);
    b.production(simple_stmt, [semi]);
    b.production(simple_stmt, [stmt_expr, semi]);
    b.production(simple_stmt, [local_decl, semi]);
    b.production(simple_stmt, [return_kw, semi]);
    b.production(simple_stmt, [return_kw, expr, semi]);
    b.production(simple_stmt, [throw_kw, expr, semi]);
    b.production(simple_stmt, [yield_kw, conditional, semi]);
    b.production(simple_stmt, [yield_kw, lp, rp, semi]);
    b.production(simple_stmt, [yield_kw, lp, expr, comma, arg_list, rp, semi]);
    b.production(simple_stmt, [break_kw, semi]);
    b.production(simple_stmt, [break_kw, id, semi]);
    b.production(simple_stmt, [continue_kw, semi]);
    b.production(simple_stmt, [continue_kw, id, semi]);
    b.production(simple_stmt, [assert_kw, expr, semi]);
    b.production(simple_stmt, [assert_kw, expr, colon, expr, semi]);
    b.production(simple_stmt, [synchronized, lp, expr, rp, block]);
    b.production(simple_stmt, [do_kw, stmt, while_kw, lp, expr, rp, semi]);

    // Try / catch / finally & try-with-resources.
    let catches = nt_u(&mut b, "catches");
    let catch_clause = nt_u(&mut b, "catch_clause");
    let catch_types = nt_u(&mut b, "catch_types");
    let resources = nt_u(&mut b, "resources");
    let resource = nt_u(&mut b, "resource");
    b.production(catch_types, [unann_ty]);
    b.production(catch_types, [catch_types, pipe, ty]);
    b.production(catch_clause, [catch_kw, lp, catch_types, id, rp, block]);
    b.production(
        catch_clause,
        [catch_kw, lp, modifiers_nonempty, catch_types, id, rp, block],
    );
    b.production(catches, [catch_clause]);
    b.production(catches, [catches, catch_clause]);
    b.production(resources, [resource]);
    b.production(resources, [resources, semi, resource]);
    b.production(resource, [unann_ty, id, opt_dims, assign, expr]);
    b.production(
        resource,
        [modifiers_nonempty, unann_ty, id, opt_dims, assign, expr],
    );
    b.production(resource, [qualified]);
    b.production(resource, [this_kw]);
    let try_res = nt_u(&mut b, "try_resources");
    b.production(try_res, [lp, resources, rp]);
    b.production(try_res, [lp, resources, semi, rp]);
    b.production(simple_stmt, [try_kw, block, catches]);
    b.production(simple_stmt, [try_kw, block, finally_kw, block]);
    b.production(simple_stmt, [try_kw, block, catches, finally_kw, block]);
    b.production(simple_stmt, [try_kw, try_res, block]);
    b.production(simple_stmt, [try_kw, try_res, block, catches]);
    b.production(simple_stmt, [try_kw, try_res, block, finally_kw, block]);
    b.production(
        simple_stmt,
        [try_kw, try_res, block, catches, finally_kw, block],
    );

    // Switch statements & expressions (classic `:` and arrow `->`, patterns, `when` guards).
    let switch_groups = nt_u(&mut b, "switch_groups");
    let switch_group = nt_u(&mut b, "switch_group");
    let switch_label = nt_u(&mut b, "switch_label");
    let switch_case_items = nt_u(&mut b, "switch_case_items");
    let switch_case_item = nt_u(&mut b, "switch_case_item");
    let case_const_expr = nt_u(&mut b, "case_const_expr");
    let case_const_atom = nt_u(&mut b, "case_const_atom");
    let pattern = nt_u(&mut b, "pattern");
    let pattern_list = nt_u(&mut b, "pattern_list");
    let guard_expr = nt_u(&mut b, "guard_expr");
    b.production(guard_expr, [logic_or]);
    b.production(guard_expr, [logic_or, question, expr, colon, guard_expr]);
    let opt_guard = nt_u(&mut b, "opt_guard");
    b.production(opt_guard, []);
    b.production(opt_guard, [when_kw, guard_expr]);
    b.production(case_const_atom, [qualified]);
    b.production(case_const_atom, [number]);
    b.production(case_const_atom, [string]);
    b.production(case_const_atom, [character]);
    b.production(case_const_atom, [true_kw]);
    b.production(case_const_atom, [false_kw]);
    b.production(case_const_atom, [null_kw]);
    b.production(case_const_atom, [minus, case_const_atom]);
    b.production(case_const_atom, [plus, case_const_atom]);
    b.production(case_const_atom, [tilde, case_const_atom]);
    b.production(case_const_atom, [bang, case_const_atom]);
    b.production(case_const_atom, [lp, case_const_expr, rp]);
    b.production(case_const_atom, [lp, primitive, rp, case_const_atom]);
    b.production(case_const_expr, [case_const_atom]);
    for cop in [plus, minus, star, slash, percent, pipe, amp, caret, shl] {
        b.production(case_const_expr, [case_const_expr, cop, case_const_atom]);
    }
    b.production(pattern, [unann_ty, non_when_id]);
    b.production(pattern, [annotations, unann_ty, non_when_id]);
    b.production(pattern, [mod_tail, unann_ty, non_when_id]);
    b.production(pattern, [annotations, mod_tail, unann_ty, non_when_id]);
    b.production(pattern, [qualified, lp, rp]);
    b.production(pattern, [qualified, lp, pattern_list, rp]);
    b.production(pattern, [gen_class_ty, lp, rp]);
    b.production(pattern, [gen_class_ty, lp, pattern_list, rp]);
    b.production(pattern_list, [pattern]);
    b.production(pattern_list, [id]);
    b.production(pattern_list, [pattern_list, comma, pattern]);
    b.production(pattern_list, [pattern_list, comma, id]);
    b.production(switch_case_item, [case_const_expr]);
    b.production(switch_case_item, [pattern]);
    b.production(switch_case_item, [default_kw]);
    b.production(switch_case_items, [switch_case_item]);
    b.production(
        switch_case_items,
        [switch_case_items, comma, switch_case_item],
    );
    b.production(switch_label, [case_kw, switch_case_items, opt_guard]);
    b.production(switch_label, [default_kw]);

    b.production(switch_body, [lc, rc]);
    b.production(switch_body, [lc, switch_groups, rc]);
    b.production(switch_groups, [switch_group]);
    b.production(switch_groups, [switch_groups, switch_group]);
    b.production(switch_group, [switch_label, colon]);
    b.production(switch_group, [switch_label, colon, stmts]);
    b.production(switch_group, [switch_label, arrow, expr, semi]);
    b.production(switch_group, [switch_label, arrow, block]);
    b.production(switch_group, [switch_label, arrow, throw_kw, expr, semi]);

    b.production(switch_expr, [switch_kw, lp, expr, rp, switch_body]);
    b.production(simple_stmt, [switch_expr]);

    // Local variable declarations.
    b.production(local_decl, [unann_ty, var_decls]);
    b.production(local_decl, [modifiers_nonempty, unann_ty, var_decls]);

    // Expressions.
    b.production(expr, [assignment]);
    b.production(assignment, [conditional]);
    b.production(assignment, [lambda]);
    for aop in [
        assign, plus_eq, minus_eq, star_eq, slash_eq, percent_eq, amp_eq, pipe_eq, caret_eq,
        shl_eq, shr_eq, ushr_eq,
    ] {
        b.production(assignment, [postfix, aop, assignment]);
    }
    b.production(conditional, [logic_or]);
    b.production(conditional, [logic_or, question, expr, colon, conditional]);
    b.production(conditional, [logic_or, question, expr, colon, lambda]);
    b.production(logic_or, [logic_and]);
    b.production(logic_or, [logic_or, oror, logic_and]);
    b.production(logic_and, [bit_or]);
    b.production(logic_and, [logic_and, andand, bit_or]);
    b.production(bit_or, [bit_xor]);
    b.production(bit_or, [bit_or, pipe, bit_xor]);
    b.production(bit_xor, [bit_and]);
    b.production(bit_xor, [bit_xor, caret, bit_and]);
    b.production(bit_and, [equality]);
    b.production(bit_and, [bit_and, amp, equality]);
    let relational_io = nt_u(&mut b, "relational_io");
    b.production(equality, [relational_io]);
    b.production(equality, [equality, eq, relational_io]);
    b.production(equality, [equality, ne, relational_io]);
    b.production(relational_io, [relational]);
    b.production(relational_io, [relational, instanceof_kw, ty]);
    b.production(relational_io, [relational, instanceof_kw, pattern]);
    b.production(relational, [shift_expr]);
    for rop in [lt, gt, le, ge] {
        b.production(relational, [relational, rop, shift_expr]);
    }
    b.production(relational, [relational, gt, gt, shift_expr]);
    b.production(relational, [relational, gt, gt, gt, shift_expr]);

    b.production(shift_expr, [additive]);
    b.production(shift_expr, [shift_expr, shl, additive]);

    b.production(additive, [multiplicative]);
    b.production(additive, [additive, plus, multiplicative]);
    b.production(additive, [additive, minus, multiplicative]);

    b.production(multiplicative, [unary]);
    b.production(multiplicative, [multiplicative, star, unary]);
    b.production(multiplicative, [multiplicative, slash, unary]);
    b.production(multiplicative, [multiplicative, percent, unary]);

    b.production(unary, [unary_not_pm]);
    b.production(unary, [plus, unary]);
    b.production(unary, [minus, unary]);
    b.production(unary, [inc, unary]);
    b.production(unary, [dec, unary]);

    b.production(unary_not_pm, [postfix]);
    b.production(unary_not_pm, [bang, unary]);
    b.production(unary_not_pm, [tilde, unary]);
    // Cast expressions:
    b.production(unary_not_pm, [lp, primitive, opt_dims, rp, unary]);
    let non_expr_cast_ty = nt_u(&mut b, "non_expr_cast_ty");
    let cast_bounds = nt_u(&mut b, "cast_bounds");
    b.production(cast_bounds, [amp, ty]);
    b.production(cast_bounds, [cast_bounds, amp, ty]);
    b.production(non_expr_cast_ty, [gen_class_ty]);
    b.production(non_expr_cast_ty, [gen_class_ty, cast_bounds]);
    b.production(non_expr_cast_ty, [class_ty, dims]);
    b.production(non_expr_cast_ty, [annotations, unann_ty]);
    b.production(non_expr_cast_ty, [annotations, unann_ty, cast_bounds]);
    b.production(unary_not_pm, [lp, non_expr_cast_ty, rp, unary_not_pm]);
    b.production(unary_not_pm, [lp, expr, rp, unary_not_pm]);
    b.production(assignment, [lp, non_expr_cast_ty, rp, lambda]);
    b.production(assignment, [lp, expr, rp, lambda]);

    // Postfix expressions (keep `qualified.id` inside `qualified` to prevent `.` conflicts).
    let p_postfix_qual = b.production_id(postfix, [qualified]);
    b.allow_conflict(p_postfix_qual, p_type_args_empty, lt);
    b.allow_conflict(p_postfix_qual, p_type_args_list, lt);
    b.production(postfix, [non_qual_postfix]);
    b.production(non_qual_postfix, [primary]);
    let unqual_method_kw = nt_u(&mut b, "unqual_method_kw");
    for tok in [record_kw, sealed_kw, module_kw, open_kw] {
        b.production(unqual_method_kw, [tok]);
    }
    b.production(non_qual_postfix, [qualified, lp, args, rp]);
    b.production(non_qual_postfix, [unqual_method_kw, lp, args, rp]);
    b.production(non_qual_postfix, [this_kw, lp, args, rp]);
    b.production(non_qual_postfix, [super_kw, lp, args, rp]);
    b.production(non_qual_postfix, [postfix, inc]);
    b.production(non_qual_postfix, [postfix, dec]);
    b.production(non_qual_postfix, [postfix, lb, expr, rb]);
    b.production(non_qual_postfix, [non_qual_postfix, dot, id]);
    b.production(non_qual_postfix, [non_qual_postfix, dot, id, lp, args, rp]);
    for dot_base in [qualified, non_qual_postfix] {
        b.production(
            non_qual_postfix,
            [dot_base, dot, type_args, id, lp, args, rp],
        );
        b.production(non_qual_postfix, [dot_base, dot, this_kw]);
        b.production(non_qual_postfix, [dot_base, dot, super_kw]);
        b.production(non_qual_postfix, [dot_base, dot, super_kw, lp, args, rp]);
        b.production(non_qual_postfix, [dot_base, dot, k_class]);
        b.production(non_qual_postfix, [dot_base, dot, new_expr]);
        b.production(non_qual_postfix, [dot_base, dot, string]);
    }
    b.production(non_qual_postfix, [postfix, method_ref, id]);
    b.production(non_qual_postfix, [postfix, method_ref, type_args, id]);
    b.production(non_qual_postfix, [postfix, method_ref, new_kw]);
    b.production(non_qual_postfix, [postfix, method_ref, type_args, new_kw]);

    // Primary expressions (`qualified` lives directly on `postfix`, not `primary`).
    let base_ty = nt_u(&mut b, "base_ty");
    b.production(base_ty, [primitive]);
    b.production(base_ty, [class_ty]);
    b.production(base_ty, [annotations, primitive]);
    b.production(base_ty, [annotations, class_ty]);

    let new_array_exprs = nt_u(&mut b, "new_array_exprs");
    let new_array_full = nt_u(&mut b, "new_array_full");
    let new_array_init = nt_u(&mut b, "new_array_init");
    b.production(new_array_exprs, [lb, expr, rb]);
    b.production(new_array_exprs, [annotations, lb, expr, rb]);
    b.production(new_array_exprs, [new_array_exprs, lb, expr, rb]);
    b.production(
        new_array_exprs,
        [new_array_exprs, annotations, lb, expr, rb],
    );
    b.production(new_array_full, [new_array_exprs, array_dims]);
    b.production(new_array_full, [new_array_exprs, annotations, array_dims]);
    b.production(new_array_full, [new_array_full, dim]);
    b.production(new_array_init, [array_dims, opt_dims, array_init]);
    b.production(
        new_array_init,
        [annotations, array_dims, opt_dims, array_init],
    );

    let opt_anon_body = nt_u(&mut b, "opt_anon_body");
    b.production(opt_anon_body, []);
    b.production(opt_anon_body, [lc, members, rc]);
    let new_array_expr = nt_u(&mut b, "new_array_expr");
    b.production(new_array_expr, [new_kw, base_ty, new_array_exprs]);
    b.production(
        new_expr,
        [new_kw, type_args, base_ty, lp, args, rp, opt_anon_body],
    );
    b.production(new_expr, [new_kw, base_ty, lp, args, rp, opt_anon_body]);
    b.production(new_expr, [new_kw, base_ty, new_array_full]);
    b.production(new_expr, [new_kw, base_ty, new_array_init]);

    b.production(unary_not_pm, [new_array_expr]);
    b.production(non_qual_postfix, [new_array_expr, dot, id]);
    b.production(non_qual_postfix, [new_array_expr, dot, id, lp, args, rp]);

    b.production(primary, [this_kw]);
    b.production(primary, [super_kw]);
    b.production(primary, [record_kw]);
    b.production(primary, [sealed_kw]);
    b.production(primary, [module_kw]);
    b.production(primary, [open_kw]);
    b.production(primary, [yield_kw]);
    b.production(primary, [number]);
    b.production(primary, [string]);
    b.production(primary, [character]);
    b.production(primary, [true_kw]);
    b.production(primary, [false_kw]);
    b.production(primary, [null_kw]);
    b.production(primary, [primitive, opt_dims, dot, k_class]);
    b.production(primary, [void_kw, dot, k_class]);
    b.production(primary, [class_ty, dims, dot, k_class]);
    b.production(primary, [class_ty, dims, method_ref, new_kw]);
    b.production(primary, [class_ty, dims, method_ref, type_args, new_kw]);
    b.production(primary, [primitive, dims, method_ref, new_kw]);
    b.production(primary, [primitive, dims, method_ref, type_args, new_kw]);
    b.production(primary, [gen_class_ty, method_ref, id]);
    b.production(primary, [gen_class_ty, method_ref, type_args, id]);
    b.production(primary, [gen_class_ty, method_ref, new_kw]);
    b.production(primary, [gen_class_ty, method_ref, type_args, new_kw]);
    b.production(primary, [lp, expr, rp]);
    b.production(primary, [new_expr]);
    b.production(primary, [switch_expr]);

    // Statement expression spine: identical to `expr`, except its leftmost primary
    // omits `switch_expr` so `switch (...) {}` statements never conflict with `expr ;`.
    let (
        s_assign,
        s_cond,
        s_or,
        s_and,
        s_bor,
        s_bxor,
        s_band,
        s_eq,
        s_rel,
        s_shift,
        s_add,
        s_mul,
        s_unary,
        s_unary_npm,
        s_postfix,
        s_nq_postfix,
        s_primary,
    ) = (
        nt_u(&mut b, "s_assign"),
        nt_u(&mut b, "s_cond"),
        nt_u(&mut b, "s_or"),
        nt_u(&mut b, "s_and"),
        nt_u(&mut b, "s_bor"),
        nt_u(&mut b, "s_bxor"),
        nt_u(&mut b, "s_band"),
        nt_u(&mut b, "s_eq"),
        nt_u(&mut b, "s_rel"),
        nt_u(&mut b, "s_shift"),
        nt_u(&mut b, "s_add"),
        nt_u(&mut b, "s_mul"),
        nt_u(&mut b, "s_unary"),
        nt_u(&mut b, "s_unary_npm"),
        nt_u(&mut b, "s_postfix"),
        nt_u(&mut b, "s_nq_postfix"),
        nt_u(&mut b, "s_primary"),
    );
    b.production(stmt_expr, [s_assign]);
    b.production(s_assign, [s_cond]);
    b.production(s_assign, [lambda]);
    b.production(s_assign, [lp, non_expr_cast_ty, rp, lambda]);
    b.production(s_assign, [lp, expr, rp, lambda]);
    for aop in [
        assign, plus_eq, minus_eq, star_eq, slash_eq, percent_eq, amp_eq, pipe_eq, caret_eq,
        shl_eq, shr_eq, ushr_eq,
    ] {
        b.production(s_assign, [s_postfix, aop, assignment]);
    }
    b.production(s_cond, [s_or]);
    b.production(s_cond, [s_or, question, expr, colon, conditional]);
    b.production(s_cond, [s_or, question, expr, colon, lambda]);
    b.production(s_or, [s_and]);
    b.production(s_or, [s_or, oror, logic_and]);
    b.production(s_and, [s_bor]);
    b.production(s_and, [s_and, andand, bit_or]);
    b.production(s_bor, [s_bxor]);
    b.production(s_bor, [s_bor, pipe, bit_xor]);
    b.production(s_bxor, [s_band]);
    b.production(s_bxor, [s_bxor, caret, bit_and]);
    b.production(s_band, [s_eq]);
    b.production(s_band, [s_band, amp, equality]);
    let s_rel_io = nt_u(&mut b, "s_rel_io");
    b.production(s_eq, [s_rel_io]);
    b.production(s_eq, [s_eq, eq, relational_io]);
    b.production(s_eq, [s_eq, ne, relational_io]);
    b.production(s_rel_io, [s_rel]);
    b.production(s_rel_io, [s_rel, instanceof_kw, ty]);
    b.production(s_rel_io, [s_rel, instanceof_kw, pattern]);
    b.production(s_rel, [s_shift]);
    for rop in [lt, gt, le, ge] {
        b.production(s_rel, [s_rel, rop, shift_expr]);
    }
    b.production(s_rel, [s_rel, gt, gt, shift_expr]);
    b.production(s_rel, [s_rel, gt, gt, gt, shift_expr]);
    b.production(s_shift, [s_add]);
    b.production(s_shift, [s_shift, shl, additive]);
    b.production(s_add, [s_mul]);
    b.production(s_add, [s_add, plus, multiplicative]);
    b.production(s_add, [s_add, minus, multiplicative]);
    b.production(s_mul, [s_unary]);
    b.production(s_mul, [s_mul, star, unary]);
    b.production(s_mul, [s_mul, slash, unary]);
    b.production(s_mul, [s_mul, percent, unary]);
    b.production(s_unary, [s_unary_npm]);
    b.production(s_unary, [plus, unary]);
    b.production(s_unary, [minus, unary]);
    b.production(s_unary, [inc, unary]);
    b.production(s_unary, [dec, unary]);
    b.production(s_unary_npm, [s_postfix]);
    b.production(s_unary_npm, [new_array_expr]);
    b.production(s_nq_postfix, [new_array_expr, dot, id]);
    b.production(s_nq_postfix, [new_array_expr, dot, id, lp, args, rp]);
    b.production(s_unary_npm, [bang, unary]);
    b.production(s_unary_npm, [tilde, unary]);
    b.production(s_unary_npm, [lp, primitive, opt_dims, rp, unary]);
    b.production(s_unary_npm, [lp, non_expr_cast_ty, rp, unary_not_pm]);
    b.production(s_unary_npm, [lp, expr, rp, unary_not_pm]);
    let p_s_postfix_qual = b.production_id(s_postfix, [qualified]);
    b.allow_conflict(p_s_postfix_qual, p_type_args_empty, lt);
    b.allow_conflict(p_s_postfix_qual, p_type_args_list, lt);
    b.production(s_postfix, [s_nq_postfix]);
    b.production(s_nq_postfix, [s_primary]);
    b.production(s_nq_postfix, [qualified, lp, args, rp]);
    b.production(s_nq_postfix, [unqual_method_kw, lp, args, rp]);
    b.production(s_nq_postfix, [this_kw, lp, args, rp]);
    b.production(s_nq_postfix, [super_kw, lp, args, rp]);
    b.production(s_nq_postfix, [s_postfix, inc]);
    b.production(s_nq_postfix, [s_postfix, dec]);
    b.production(s_nq_postfix, [s_postfix, lb, expr, rb]);
    b.production(s_nq_postfix, [s_nq_postfix, dot, id]);
    b.production(s_nq_postfix, [s_nq_postfix, dot, id, lp, args, rp]);
    for dot_base in [qualified, s_nq_postfix] {
        b.production(s_nq_postfix, [dot_base, dot, type_args, id, lp, args, rp]);
        b.production(s_nq_postfix, [dot_base, dot, this_kw]);
        b.production(s_nq_postfix, [dot_base, dot, super_kw]);
        b.production(s_nq_postfix, [dot_base, dot, super_kw, lp, args, rp]);
        b.production(s_nq_postfix, [dot_base, dot, k_class]);
        b.production(s_nq_postfix, [dot_base, dot, new_expr]);
        b.production(s_nq_postfix, [dot_base, dot, string]);
    }
    b.production(s_nq_postfix, [s_postfix, method_ref, id]);
    b.production(s_nq_postfix, [s_postfix, method_ref, type_args, id]);
    b.production(s_nq_postfix, [s_postfix, method_ref, new_kw]);
    b.production(s_nq_postfix, [s_postfix, method_ref, type_args, new_kw]);
    b.production(s_primary, [this_kw]);
    b.production(s_primary, [super_kw]);
    b.production(s_primary, [record_kw]);
    b.production(s_primary, [sealed_kw]);
    b.production(s_primary, [module_kw]);
    b.production(s_primary, [open_kw]);
    b.production(s_primary, [number]);
    b.production(s_primary, [string]);
    b.production(s_primary, [character]);
    b.production(s_primary, [true_kw]);
    b.production(s_primary, [false_kw]);
    b.production(s_primary, [null_kw]);
    b.production(s_primary, [primitive, opt_dims, dot, k_class]);
    b.production(s_primary, [void_kw, dot, k_class]);
    b.production(s_primary, [class_ty, dims, dot, k_class]);
    b.production(s_primary, [class_ty, dims, method_ref, new_kw]);
    b.production(s_primary, [class_ty, dims, method_ref, type_args, new_kw]);
    b.production(s_primary, [primitive, dims, method_ref, new_kw]);
    b.production(s_primary, [primitive, dims, method_ref, type_args, new_kw]);
    b.production(s_primary, [gen_class_ty, method_ref, id]);
    b.production(s_primary, [gen_class_ty, method_ref, type_args, id]);
    b.production(s_primary, [gen_class_ty, method_ref, new_kw]);
    b.production(s_primary, [gen_class_ty, method_ref, type_args, new_kw]);
    b.production(s_primary, [lp, expr, rp]);
    b.production(s_primary, [new_expr]);

    b.production(args, []);
    b.production(args, [arg_list]);
    b.production(arg_list, [expr]);
    b.production(arg_list, [arg_list, comma, expr]);

    // Lambda expressions.
    b.production(lambda_body, [expr]);
    b.production(lambda_body, [block]);
    let id_list2 = nt_u(&mut b, "id_list2");
    b.production(id_list2, [id, comma, id]);
    b.production(id_list2, [id_list2, comma, id]);
    b.production(lambda, [id, arrow, lambda_body]);
    b.production(lambda, [lp, rp, arrow, lambda_body]);
    b.production(lambda, [lp, expr, rp, arrow, lambda_body]);
    b.production(lambda, [lp, id_list2, rp, arrow, lambda_body]);
    b.production(lambda, [lp, param_list, rp, arrow, lambda_body]);

    b.start(unit);
    b.compile().expect("Java grammar tables must compile")
}

fn identifier() -> Regex {
    let first = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        Regex::byte(b'$'),
        Regex::range(0x80, 0xff),
    ]);
    let rest = Regex::choice([first.clone(), Regex::range(b'0', b'9')]);
    Regex::sequence([first, rest.zero_or_more()])
}

fn quoted(q: u8, is_string: bool) -> Regex {
    let mut ranges = Vec::new();
    let mut start = 0x09u8;
    for byte in 0x09u8..=0xff {
        if [q, b'\\', b'\n', b'\r'].contains(&byte) {
            if start < byte {
                ranges.push(Regex::range(start, byte - 1));
            }
            start = byte.saturating_add(1);
        }
    }
    ranges.push(Regex::range(start, 0xff));
    let normal = Regex::choice(ranges);
    let any_escaped = Regex::Bytes(vec![
        (0, b'\n' - 1),
        (b'\n' + 1, b'\r' - 1),
        (b'\r' + 1, 255),
    ]);
    let escape = Regex::sequence([Regex::byte(b'\\'), any_escaped]);
    let content = Regex::choice([normal, escape]);
    Regex::sequence([
        Regex::byte(q),
        content.repeat(usize::from(!is_string), None),
        Regex::byte(q),
    ])
}

fn char_literal() -> Regex {
    let ascii = Regex::Bytes(vec![
        (0x09, b'\n' - 1),
        (b'\n' + 1, b'\r' - 1),
        (b'\r' + 1, b'\'' - 1),
        (b'\'' + 1, b'\\' - 1),
        (b'\\' + 1, 0x7f),
    ]);
    let utf8_cont = Regex::range(0x80, 0xbf);
    let utf8_char = Regex::choice([
        Regex::sequence([Regex::range(0xc2, 0xdf), utf8_cont.clone()]),
        Regex::sequence([
            Regex::range(0xe0, 0xef),
            utf8_cont.clone(),
            utf8_cont.clone(),
        ]),
        Regex::sequence([
            Regex::range(0xf0, 0xf4),
            utf8_cont.clone(),
            utf8_cont.clone(),
            utf8_cont,
        ]),
    ]);
    let normal = Regex::choice([ascii, utf8_char]);
    let esc_char = Regex::Bytes(vec![
        (0x09, b'\n' - 1),
        (b'\n' + 1, b'\r' - 1),
        (b'\r' + 1, b'\'' - 1),
        (b'\'' + 1, 255),
    ]);
    let escape = Regex::sequence([
        Regex::byte(b'\\'),
        Regex::choice([
            Regex::byte(b'\''),
            Regex::byte(b'\\'),
            esc_char.one_or_more(),
        ]),
    ]);
    Regex::sequence([
        Regex::byte(b'\''),
        Regex::choice([normal, escape]),
        Regex::byte(b'\''),
    ])
}

fn text_block() -> Regex {
    let not_quote_bs = Regex::Bytes(vec![(0, b'"' - 1), (b'"' + 1, b'\\' - 1), (b'\\' + 1, 255)]);
    let escape = Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]);
    let body_char = Regex::choice([not_quote_bs, escape]);
    let one_or_two_quotes = Regex::choice([
        Regex::sequence([Regex::byte(b'"'), body_char.clone()]),
        Regex::sequence([Regex::literal("\"\""), body_char.clone()]),
    ]);
    let ws_newline = Regex::sequence([
        Regex::bytes(b" \t").zero_or_more(),
        Regex::choice([Regex::literal("\r\n"), Regex::byte(b'\n')]),
    ]);
    Regex::sequence([
        Regex::literal("\"\"\""),
        ws_newline,
        Regex::choice([body_char, one_or_two_quotes]).zero_or_more(),
        Regex::byte(b'"').repeat(0, Some(2)),
        Regex::literal("\"\"\""),
    ])
}

fn number() -> Regex {
    let digit = Regex::range(b'0', b'9');
    let decimal_digits = Regex::sequence([
        digit.clone(),
        Regex::choice([digit.clone(), Regex::byte(b'_')]).zero_or_more(),
    ]);
    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let hex_digits = Regex::sequence([
        hex_digit.clone(),
        Regex::choice([hex_digit.clone(), Regex::byte(b'_')]).zero_or_more(),
    ]);
    let oct_digit = Regex::range(b'0', b'7');
    let oct_digits = Regex::sequence([
        oct_digit.clone(),
        Regex::choice([oct_digit, Regex::byte(b'_')]).zero_or_more(),
    ]);
    let binary_digit = Regex::bytes(b"01");
    let binary_digits = Regex::sequence([
        binary_digit.clone(),
        Regex::choice([binary_digit, Regex::byte(b'_')]).zero_or_more(),
    ]);
    let exponent = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        decimal_digits.clone(),
    ]);
    let hex_exponent = Regex::sequence([
        Regex::bytes(b"pP"),
        Regex::bytes(b"+-").optional(),
        decimal_digits.clone(),
    ]);
    let decimal_float = Regex::choice([
        Regex::sequence([
            decimal_digits.clone(),
            Regex::byte(b'.'),
            decimal_digits.clone().optional(),
            exponent.clone().optional(),
            Regex::bytes(b"fFdD").optional(),
        ]),
        Regex::sequence([
            Regex::byte(b'.'),
            decimal_digits.clone(),
            exponent.clone().optional(),
            Regex::bytes(b"fFdD").optional(),
        ]),
        Regex::sequence([
            decimal_digits.clone(),
            exponent,
            Regex::bytes(b"fFdD").optional(),
        ]),
        Regex::sequence([decimal_digits.clone(), Regex::bytes(b"fFdD")]),
    ]);
    let hex_float = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"xX"),
        Regex::choice([
            Regex::sequence([
                hex_digits.clone(),
                Regex::byte(b'.'),
                hex_digits.clone().optional(),
            ]),
            Regex::sequence([Regex::byte(b'.'), hex_digits.clone()]),
            hex_digits.clone(),
        ]),
        hex_exponent.optional(),
        Regex::bytes(b"fFdD").optional(),
    ]);
    let hexadecimal = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"xX"),
        hex_digits,
        Regex::bytes(b"lL").optional(),
    ]);
    let octal_prefixed = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"oO"),
        oct_digits,
        Regex::bytes(b"lL").optional(),
    ]);
    let binary = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"bB"),
        binary_digits,
        Regex::bytes(b"lL").optional(),
    ]);
    Regex::choice([
        hex_float,
        hexadecimal,
        octal_prefixed,
        binary,
        decimal_float,
        Regex::sequence([decimal_digits, Regex::bytes(b"lL").optional()]),
    ])
}

#[cfg(test)]
mod tests;
