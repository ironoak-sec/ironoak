//! A practical SQL syntax subset for the table-driven assembly parser.

use std::sync::OnceLock;

use ironoak_abi::Grammar;
use ironoak_grammar::{GrammarBuilder, OwnedGrammar, Regex};

/// Returns immutable tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

/// Returns owned compiled SQL grammar tables.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

fn build() -> OwnedGrammar {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    let token = |g: &mut GrammarBuilder, name: &str, regex: Regex| g.terminal(name, regex, false);
    g.skip("whitespace", Regex::bytes(b" \t\r\n").one_or_more());
    g.skip(
        "line_comment",
        Regex::sequence([Regex::literal("--"), not_bytes(b"\r\n").zero_or_more()]),
    );
    let comment_star = Regex::byte(b'*');
    let comment_body = Regex::choice([
        not_bytes(b"*"),
        Regex::sequence([comment_star.clone().one_or_more(), not_bytes(b"*/")]),
    ])
    .zero_or_more();
    g.skip(
        "block_comment",
        Regex::sequence([
            Regex::literal("/*"),
            comment_body,
            comment_star.one_or_more(),
            Regex::byte(b'/'),
        ]),
    );

    let kselect = token(&mut g, "select", ci("select"));
    let kdistinct = token(&mut g, "distinct", ci("distinct"));
    let kfrom = token(&mut g, "from", ci("from"));
    let kwhere = token(&mut g, "where", ci("where"));
    let kjoin = token(&mut g, "join", ci("join"));
    let kinner = token(&mut g, "inner", ci("inner"));
    let kleft = token(&mut g, "left", ci("left"));
    let kright = token(&mut g, "right", ci("right"));
    let kouter = token(&mut g, "outer", ci("outer"));
    let kon = token(&mut g, "on", ci("on"));
    let koff = token(&mut g, "off", ci("off"));
    let kgroup = token(&mut g, "group", ci("group"));
    let kby = token(&mut g, "by", ci("by"));
    let kpartition = token(&mut g, "partition", ci("partition"));
    let kover = token(&mut g, "over", ci("over"));
    let khaving = token(&mut g, "having", ci("having"));
    let korder = token(&mut g, "order", ci("order"));
    let kasc = token(&mut g, "asc", ci("asc"));
    let kdesc = token(&mut g, "desc", ci("desc"));
    let klimit = token(&mut g, "limit", ci("limit"));
    let koffset = token(&mut g, "offset", ci("offset"));
    let kwith = token(&mut g, "with", ci("with"));
    let kas = token(&mut g, "as", ci("as"));
    let kunion = token(&mut g, "union", ci("union"));
    let kall = token(&mut g, "all", ci("all"));
    let kinsert = token(&mut g, "insert", ci("insert"));
    let kinto = token(&mut g, "into", ci("into"));
    let kvalues = token(&mut g, "values", ci("values"));
    let kconflict = token(&mut g, "conflict", ci("conflict"));
    let kdo = token(&mut g, "do", ci("do"));
    let kupdate = token(&mut g, "update", ci("update"));
    let kdelete = token(&mut g, "delete", ci("delete"));
    let kcreate = token(&mut g, "create", ci("create"));
    let ktable = token(&mut g, "table", ci("table"));
    let kindex = token(&mut g, "index", ci("index"));
    let kview = token(&mut g, "view", ci("view"));
    let kalter = token(&mut g, "alter", ci("alter"));
    let kadd = token(&mut g, "add", ci("add"));
    let kcolumn = token(&mut g, "column", ci("column"));
    let kpragma = token(&mut g, "pragma", ci("pragma"));
    let kimmediate = token(&mut g, "immediate", ci("immediate"));
    let kexclusive = token(&mut g, "exclusive", ci("exclusive"));
    let kdeferred = token(&mut g, "deferred", ci("deferred"));
    let kautoincrement = token(
        &mut g,
        "autoincrement",
        Regex::choice([ci("autoincrement"), ci("auto_increment")]),
    );
    let kidentity = token(&mut g, "identity", ci("identity"));
    let kgenerated = token(&mut g, "generated", ci("generated"));
    let kalways = token(&mut g, "always", ci("always"));
    let kclustered = token(&mut g, "clustered", ci("clustered"));
    let knonclustered = token(&mut g, "nonclustered", ci("nonclustered"));
    let kdatabase = token(&mut g, "database", ci("database"));
    let kuse = token(&mut g, "use", ci("use"));
    let koffline = token(&mut g, "offline", ci("offline"));
    let konline = token(&mut g, "online", ci("online"));
    let kgo = token(&mut g, "go", ci("go"));
    let kgrant = token(&mut g, "grant", ci("grant"));
    let kconnect = token(&mut g, "connect", ci("connect"));
    let kexit = token(&mut g, "exit", ci("exit"));
    let kpsql_connect = token(&mut g, "psql_connect", Regex::literal("\\c"));
    let ksavepoint = token(&mut g, "savepoint", ci("savepoint"));
    let krollback = token(&mut g, "rollback", ci("rollback"));
    let krelease = token(&mut g, "release", ci("release"));
    let kto = token(&mut g, "to", ci("to"));
    let kbegin = token(&mut g, "begin", ci("begin"));
    let kcommit = token(&mut g, "commit", ci("commit"));
    let ktransaction = token(&mut g, "transaction", ci("transaction"));
    let kconstraint = token(&mut g, "constraint", ci("constraint"));
    let kforeign = token(&mut g, "foreign", ci("foreign"));
    let kno = token(&mut g, "no", ci("no"));
    let kaction = token(&mut g, "action", ci("action"));
    let kcascade = token(&mut g, "cascade", ci("cascade"));
    let krestrict = token(&mut g, "restrict", ci("restrict"));
    let kset = token(&mut g, "set", ci("set"));
    let kdrop = token(&mut g, "drop", ci("drop"));
    let kif = token(&mut g, "if", ci("if"));
    let kexists = token(&mut g, "exists", ci("exists"));
    let kprimary = token(&mut g, "primary", ci("primary"));
    let kkey = token(&mut g, "key", ci("key"));
    let kunique = token(&mut g, "unique", ci("unique"));
    let kdefault = token(&mut g, "default", ci("default"));
    let kcheck = token(&mut g, "check", ci("check"));
    let kreferences = token(&mut g, "references", ci("references"));
    let kcase = token(&mut g, "case", ci("case"));
    let kwhen = token(&mut g, "when", ci("when"));
    let kthen = token(&mut g, "then", ci("then"));
    let kelse = token(&mut g, "else", ci("else"));
    let kend = token(&mut g, "end", ci("end"));
    let kcast = token(&mut g, "cast", ci("cast"));
    let kis = token(&mut g, "is", ci("is"));
    let kin = token(&mut g, "in", ci("in"));
    let klike = token(&mut g, "like", ci("like"));
    let kbetween = token(&mut g, "between", ci("between"));
    let kand = token(&mut g, "and", ci("and"));
    let kor = token(&mut g, "or", ci("or"));
    let knot = token(&mut g, "not", ci("not"));

    let kint = token(
        &mut g,
        "int_type",
        Regex::choice([ci("integer"), ci("int"), ci("bigint")]),
    );
    let ktext = token(
        &mut g,
        "text_type",
        Regex::choice([ci("text"), ci("varchar"), ci("varchar2")]),
    );
    let kbool_type = token(&mut g, "bool_type", ci("boolean"));
    let ktimestamp = token(&mut g, "timestamp_type", ci("timestamp"));
    let knvarchar = token(&mut g, "nvarchar_type", ci("nvarchar"));
    let knchar = token(&mut g, "nchar_type", ci("nchar"));
    let kchar = token(&mut g, "char_type", ci("char"));
    let kblob = token(&mut g, "blob_type", ci("blob"));
    let kdatetime = token(&mut g, "datetime_type", ci("datetime"));
    let kfloat = token(
        &mut g,
        "float_type",
        Regex::choice([ci("float"), ci("double")]),
    );
    let krename = token(&mut g, "rename", ci("rename"));
    let kcollate = token(&mut g, "collate", ci("collate"));
    let knumeric = token(
        &mut g,
        "numeric_type",
        Regex::choice([ci("numeric"), ci("decimal"), ci("real"), ci("number")]),
    );

    let ktrue = g.terminal("true", ci("true"), true);
    let kfalse = g.terminal("false", ci("false"), true);
    let knull = g.terminal("null", ci("null"), true);

    let neq = token(
        &mut g,
        "!=",
        Regex::choice([Regex::literal("!="), Regex::literal("<>")]),
    );
    let lte = token(&mut g, "<=", Regex::literal("<="));
    let gte = token(&mut g, ">=", Regex::literal(">="));
    let concat = token(&mut g, "||", Regex::literal("||"));
    let coloncolon = token(&mut g, "::", Regex::literal("::"));
    let tilde = token(&mut g, "~", Regex::literal("~"));
    let eq = token(&mut g, "=", Regex::literal("="));
    let lt = token(&mut g, "<", Regex::literal("<"));
    let gt = token(&mut g, ">", Regex::literal(">"));
    let plus = token(&mut g, "+", Regex::literal("+"));
    let minus = token(&mut g, "-", Regex::literal("-"));
    let star = token(&mut g, "*", Regex::literal("*"));
    let slash = token(&mut g, "/", Regex::literal("/"));
    let percent = token(&mut g, "%", Regex::literal("%"));
    let comma = token(&mut g, ",", Regex::literal(","));
    let dot = token(&mut g, ".", Regex::literal("."));
    let at_sign = token(&mut g, "@", Regex::literal("@"));
    let semi = token(&mut g, ";", Regex::literal(";"));
    let lp = token(&mut g, "(", Regex::literal("("));
    let rp = token(&mut g, ")", Regex::literal(")"));

    let id = g.terminal("identifier", identifier_pattern(), true);
    let number = g.terminal("number", number_pattern(), true);
    let string = g.terminal("string", single_quoted_string(), true);

    let script = g.nonterminal("source_file", true);
    let stmts = g.nonterminal("statements", false);
    let stmt = g.nonterminal("statement", false);
    let block_stmts = g.nonterminal("block_statements", false);
    let block_stmt = g.nonterminal("block_statement", false);
    let opt_semi = g.nonterminal("optional_semicolon", false);
    let qualified_name = g.nonterminal("qualified_name", false);

    let select_stmt = g.nonterminal("select_statement", true);
    let with_clause = g.nonterminal("with_clause", true);
    let cte_list = g.nonterminal("cte_list", false);
    let cte = g.nonterminal("common_table_expression", true);
    let query_expr = g.nonterminal("query_expression", false);
    let query_core = g.nonterminal("query_specification", true);
    let opt_distinct = g.nonterminal("optional_distinct", false);
    let select_list = g.nonterminal("select_list", true);
    let select_item = g.nonterminal("select_item", true);
    let opt_from = g.nonterminal("optional_from_clause", false);
    let from_clause = g.nonterminal("from_clause", true);
    let table_ref = g.nonterminal("table_reference", true);
    let join_clauses = g.nonterminal("join_clauses", false);
    let join_clause = g.nonterminal("join_clause", true);
    let join_type = g.nonterminal("join_type", false);
    let opt_where = g.nonterminal("optional_where_clause", false);
    let where_clause = g.nonterminal("where_clause", true);
    let opt_group = g.nonterminal("optional_group_clause", false);
    let group_clause = g.nonterminal("group_by_clause", true);
    let opt_having = g.nonterminal("optional_having_clause", false);
    let having_clause = g.nonterminal("having_clause", true);
    let opt_order = g.nonterminal("optional_order_clause", false);
    let order_clause = g.nonterminal("order_by_clause", true);
    let order_items = g.nonterminal("order_items", false);
    let order_item = g.nonterminal("order_item", true);
    let opt_dir = g.nonterminal("optional_direction", false);
    let opt_limit = g.nonterminal("optional_limit_clause", false);
    let limit_clause = g.nonterminal("limit_clause", true);

    let insert_stmt = g.nonterminal("insert_statement", true);
    let opt_columns = g.nonterminal("optional_column_list", false);
    let id_list = g.nonterminal("identifier_list", false);
    let value_rows = g.nonterminal("value_rows", false);
    let value_row = g.nonterminal("value_row", true);
    let upsert_clause = g.nonterminal("upsert_clause", true);
    let update_stmt = g.nonterminal("update_statement", true);
    let assign_list = g.nonterminal("assignment_list", false);
    let assign_item = g.nonterminal("column_assignment", true);
    let delete_stmt = g.nonterminal("delete_statement", true);
    let create_table_stmt = g.nonterminal("create_table_statement", true);
    let create_index_stmt = g.nonterminal("create_index_statement", true);
    let create_view_stmt = g.nonterminal("create_view_statement", true);
    let alter_table_stmt = g.nonterminal("alter_table_statement", true);
    let pragma_stmt = g.nonterminal("pragma_statement", true);
    let begin_stmt = g.nonterminal("begin_statement", true);
    let commit_stmt = g.nonterminal("commit_statement", true);
    let end_stmt = g.nonterminal("end_statement", true);
    let savepoint_stmt = g.nonterminal("savepoint_statement", true);
    let rollback_stmt = g.nonterminal("rollback_statement", true);
    let release_stmt = g.nonterminal("release_statement", true);
    let opt_if_not_exists = g.nonterminal("optional_if_not_exists", false);
    let col_defs = g.nonterminal("column_definitions", false);
    let col_def = g.nonterminal("column_definition", true);
    let data_type = g.nonterminal("data_type", true);
    let col_constraints = g.nonterminal("column_constraints", false);
    let col_constraint = g.nonterminal("column_constraint", true);
    let table_constraint = g.nonterminal("table_constraint", true);
    let opt_constraint_name = g.nonterminal("optional_constraint_name", false);
    let reference_actions = g.nonterminal("reference_actions", false);
    let reference_action = g.nonterminal("reference_action", false);
    let index_columns = g.nonterminal("index_column_list", false);
    let drop_table_stmt = g.nonterminal("drop_table_statement", true);
    let create_database_stmt = g.nonterminal("create_database_statement", true);
    let drop_database_stmt = g.nonterminal("drop_database_statement", true);
    let alter_database_stmt = g.nonterminal("alter_database_statement", true);
    let use_stmt = g.nonterminal("use_statement", true);
    let if_exists_block_stmt = g.nonterminal("if_exists_block_statement", true);
    let go_stmt = g.nonterminal("go_statement", true);
    let grant_stmt = g.nonterminal("grant_statement", true);
    let grant_privilege = g.nonterminal("grant_privilege", false);
    let connect_stmt = g.nonterminal("connect_statement", true);
    let exit_stmt = g.nonterminal("exit_statement", true);
    let psql_connect_stmt = g.nonterminal("psql_connect_statement", true);
    let opt_clustered = g.nonterminal("optional_clustered", false);
    let opt_if_exists = g.nonterminal("optional_if_exists", false);
    let transaction_mode = g.nonterminal("transaction_mode", true);
    let check_constraint = g.nonterminal("check_constraint", true);
    let autoincrement_constraint = g.nonterminal("autoincrement_constraint", true);

    let expr = g.nonterminal("expression", true);
    let expr_list = g.nonterminal("expression_list", false);
    let logical_or = g.nonterminal("or_expression", true);
    let logical_and = g.nonterminal("and_expression", true);
    let logical_not = g.nonterminal("not_expression", true);
    let predicate = g.nonterminal("predicate_expression", true);
    let comp_op = g.nonterminal("comparison_operator", false);
    let additive = g.nonterminal("additive_expression", true);
    let add_op = g.nonterminal("additive_operator", false);
    let multiplicative = g.nonterminal("multiplicative_expression", true);
    let mul_op = g.nonterminal("multiplicative_operator", false);
    let unary = g.nonterminal("unary_expression", true);
    let unary_op = g.nonterminal("unary_operator", false);
    let primary = g.nonterminal("primary_expression", false);
    let column_ref = g.nonterminal("column_reference", true);
    let func_call = g.nonterminal("function_call", true);
    let case_expr = g.nonterminal("case_expression", true);
    let when_clauses = g.nonterminal("when_clauses", false);
    let when_clause = g.nonterminal("when_clause", true);
    let opt_else = g.nonterminal("optional_else_clause", false);
    let cast_expr = g.nonterminal("cast_expression", true);
    let subquery_expr = g.nonterminal("subquery_expression", true);
    let exists_expr = g.nonterminal("exists_expression", true);
    let window_function = g.nonterminal("window_function", true);
    let window_spec = g.nonterminal("window_specification", true);

    g.production(script, [stmts]);
    g.production(stmts, []);
    g.production(stmts, [stmts, stmt, opt_semi]);
    g.production(block_stmts, []);
    g.production(block_stmts, [block_stmts, block_stmt, opt_semi]);
    g.production(opt_semi, []);
    g.production(opt_semi, [semi]);

    g.production(qualified_name, [id]);
    g.production(qualified_name, [id, dot, id]);
    g.production(qualified_name, [id, dot, id, dot, id]);

    for s in [
        select_stmt,
        insert_stmt,
        update_stmt,
        delete_stmt,
        create_table_stmt,
        drop_table_stmt,
        create_database_stmt,
        drop_database_stmt,
        alter_database_stmt,
        use_stmt,
        if_exists_block_stmt,
        go_stmt,
        grant_stmt,
        connect_stmt,
        exit_stmt,
        psql_connect_stmt,
        create_index_stmt,
        create_view_stmt,
        alter_table_stmt,
        pragma_stmt,
        begin_stmt,
        commit_stmt,
        savepoint_stmt,
        rollback_stmt,
        release_stmt,
    ] {
        g.production(stmt, [s]);
        g.production(block_stmt, [s]);
    }
    g.production(stmt, [end_stmt]);

    g.production(select_stmt, [query_expr]);
    g.production(select_stmt, [with_clause, query_expr]);
    g.production(create_view_stmt, [kcreate, kview, id, kas, select_stmt]);
    g.production(with_clause, [kwith, cte_list]);
    g.production(cte_list, [cte]);
    g.production(cte_list, [cte_list, comma, cte]);
    g.production(cte, [id, kas, lp, query_expr, rp]);

    g.production(query_expr, [query_core]);
    g.production(query_expr, [query_expr, kunion, query_core]);
    g.production(query_expr, [query_expr, kunion, kall, query_core]);

    g.production(
        query_core,
        [
            kselect,
            opt_distinct,
            select_list,
            opt_from,
            opt_where,
            opt_group,
            opt_having,
            opt_order,
            opt_limit,
        ],
    );
    g.production(opt_distinct, []);
    g.production(opt_distinct, [kdistinct]);

    g.production(select_list, [select_item]);
    g.production(select_list, [select_list, comma, select_item]);
    g.production(select_item, [star]);
    g.production(select_item, [id, dot, star]);
    g.production(select_item, [expr]);
    g.production(select_item, [expr, kas, id]);
    g.production(select_item, [expr, id]);

    g.production(opt_from, []);
    g.production(opt_from, [from_clause]);
    g.production(from_clause, [kfrom, table_ref, join_clauses]);
    g.production(table_ref, [qualified_name]);
    g.production(table_ref, [qualified_name, id]);
    g.production(table_ref, [qualified_name, kas, id]);

    g.production(join_clauses, []);
    g.production(join_clauses, [join_clauses, join_clause]);
    g.production(join_clause, [join_type, kjoin, table_ref, kon, expr]);
    g.production(join_type, []);
    g.production(join_type, [kinner]);
    g.production(join_type, [kleft]);
    g.production(join_type, [kleft, kouter]);
    g.production(join_type, [kright]);
    g.production(join_type, [kright, kouter]);

    g.production(opt_where, []);
    g.production(opt_where, [where_clause]);
    g.production(where_clause, [kwhere, expr]);

    g.production(opt_group, []);
    g.production(opt_group, [group_clause]);
    g.production(group_clause, [kgroup, kby, expr_list]);

    g.production(opt_having, []);
    g.production(opt_having, [having_clause]);
    g.production(having_clause, [khaving, expr]);

    g.production(opt_order, []);
    g.production(opt_order, [order_clause]);
    g.production(order_clause, [korder, kby, order_items]);
    g.production(order_items, [order_item]);
    g.production(order_items, [order_items, comma, order_item]);
    g.production(order_item, [expr, opt_dir]);
    g.production(opt_dir, []);
    g.production(opt_dir, [kasc]);
    g.production(opt_dir, [kdesc]);

    g.production(opt_limit, []);
    g.production(opt_limit, [limit_clause]);
    g.production(limit_clause, [klimit, expr]);
    g.production(limit_clause, [klimit, expr, koffset, expr]);

    g.production(
        insert_stmt,
        [
            kinsert,
            kinto,
            qualified_name,
            opt_columns,
            kvalues,
            value_rows,
        ],
    );
    g.production(
        insert_stmt,
        [
            kinsert,
            kinto,
            qualified_name,
            opt_columns,
            kvalues,
            value_rows,
            upsert_clause,
        ],
    );
    g.production(
        insert_stmt,
        [kinsert, kinto, qualified_name, kdefault, kvalues],
    );
    g.production(
        insert_stmt,
        [kinsert, kinto, qualified_name, opt_columns, select_stmt],
    );
    g.production(opt_columns, []);
    g.production(opt_columns, [lp, id_list, rp]);
    g.production(id_list, [id]);
    g.production(id_list, [id_list, comma, id]);
    g.production(value_rows, [value_row]);
    g.production(value_rows, [value_rows, comma, value_row]);
    g.production(value_row, [lp, expr_list, rp]);
    g.production(
        upsert_clause,
        [
            kon,
            kconflict,
            lp,
            id_list,
            rp,
            kdo,
            kupdate,
            kset,
            assign_list,
        ],
    );

    g.production(
        update_stmt,
        [kupdate, qualified_name, kset, assign_list, opt_where],
    );
    g.production(assign_list, [assign_item]);
    g.production(assign_list, [assign_list, comma, assign_item]);
    g.production(assign_item, [id, eq, expr]);

    g.production(delete_stmt, [kdelete, kfrom, qualified_name, opt_where]);

    g.production(
        create_table_stmt,
        [
            kcreate,
            ktable,
            opt_if_not_exists,
            qualified_name,
            lp,
            col_defs,
            rp,
        ],
    );
    g.production(opt_if_not_exists, []);
    g.production(opt_if_not_exists, [kif, knot, kexists]);
    g.production(col_defs, [col_def]);
    g.production(col_defs, [col_defs, comma, col_def]);
    g.production(col_defs, [col_defs, comma, table_constraint]);
    g.production(table_constraint, [check_constraint]);
    g.production(col_def, [id, data_type, col_constraints]);
    g.production(opt_clustered, []);
    g.production(opt_clustered, [kclustered]);
    g.production(opt_clustered, [knonclustered]);
    g.production(
        table_constraint,
        [
            opt_constraint_name,
            kprimary,
            kkey,
            opt_clustered,
            lp,
            id_list,
            rp,
        ],
    );
    g.production(
        table_constraint,
        [
            opt_constraint_name,
            kforeign,
            kkey,
            lp,
            id_list,
            rp,
            kreferences,
            qualified_name,
            lp,
            id_list,
            rp,
            reference_actions,
        ],
    );
    g.production(opt_constraint_name, []);
    g.production(opt_constraint_name, [kconstraint, id]);
    g.production(reference_actions, []);
    g.production(reference_actions, [reference_actions, reference_action]);
    g.production(reference_action, [kon, kdelete, kno, kaction]);
    g.production(reference_action, [kon, kupdate, kno, kaction]);
    g.production(reference_action, [kon, kdelete, kcascade]);
    g.production(reference_action, [kon, kupdate, kcascade]);
    g.production(reference_action, [kon, kdelete, krestrict]);
    g.production(reference_action, [kon, kupdate, krestrict]);
    g.production(reference_action, [kon, kdelete, kset, knull]);
    g.production(reference_action, [kon, kupdate, kset, knull]);
    g.production(reference_action, [kon, kdelete, kset, kdefault]);
    g.production(reference_action, [kon, kupdate, kset, kdefault]);

    for t in [
        kint, ktext, kbool_type, ktimestamp, knumeric, knvarchar, kdatetime, kfloat,
    ] {
        g.production(data_type, [t]);
    }
    g.production(data_type, [id]);
    g.production(data_type, [kint, lp, number, rp]);
    g.production(data_type, [ktext, lp, number, rp]);
    g.production(data_type, [knumeric, lp, number, rp]);
    g.production(data_type, [knumeric, lp, number, comma, number, rp]);
    g.production(data_type, [knvarchar, lp, number, rp]);
    g.production(data_type, [knchar]);
    g.production(data_type, [kchar]);
    g.production(data_type, [kblob]);
    g.production(data_type, [knchar, lp, number, rp]);
    g.production(data_type, [kchar, lp, number, rp]);

    g.production(col_constraints, []);
    g.production(col_constraints, [col_constraints, col_constraint]);
    g.production(col_constraint, [kprimary, kkey]);
    g.production(autoincrement_constraint, [kautoincrement]);
    g.production(col_constraint, [autoincrement_constraint]);
    g.production(col_constraint, [kidentity]);
    g.production(col_constraint, [kidentity, lp, number, comma, number, rp]);
    g.production(col_constraint, [kgenerated, kalways, kas, kidentity]);
    g.production(col_constraint, [kgenerated, kby, kdefault, kas, kidentity]);
    g.production(col_constraint, [knot, knull]);
    g.production(col_constraint, [kunique]);
    g.production(col_constraint, [kdefault, primary]);
    g.production(
        col_constraint,
        [kreferences, qualified_name, lp, id, rp, reference_actions],
    );
    g.production(check_constraint, [kcheck, lp, expr, rp]);
    g.production(col_constraint, [check_constraint]);

    g.production(
        drop_table_stmt,
        [kdrop, ktable, opt_if_exists, qualified_name],
    );
    g.production(create_database_stmt, [kcreate, kdatabase, id]);
    g.production(drop_database_stmt, [kdrop, kdatabase, opt_if_exists, id]);
    g.production(alter_database_stmt, [kalter, kdatabase, id, kset, konline]);
    g.production(
        alter_database_stmt,
        [
            kalter, kdatabase, id, kset, koffline, kwith, krollback, kimmediate,
        ],
    );
    g.production(use_stmt, [kuse, id]);
    g.production(
        if_exists_block_stmt,
        [kif, kexists, lp, select_stmt, rp, kbegin, block_stmts, kend],
    );
    g.production(go_stmt, [kgo]);
    g.production(grant_stmt, [kgrant, grant_privilege, kto, id]);
    g.production(grant_privilege, [kcreate, ktable]);
    g.production(grant_privilege, [kcreate, kview]);
    g.production(grant_privilege, [id]);
    g.production(grant_privilege, [grant_privilege, id]);
    g.production(connect_stmt, [kconnect, id, slash, id, at_sign, id]);
    g.production(exit_stmt, [kexit]);
    g.production(psql_connect_stmt, [kpsql_connect, id]);
    g.production(
        create_index_stmt,
        [
            kcreate,
            kindex,
            id,
            kon,
            qualified_name,
            lp,
            index_columns,
            rp,
        ],
    );
    g.production(
        create_index_stmt,
        [
            kcreate,
            kunique,
            kindex,
            id,
            kon,
            qualified_name,
            lp,
            index_columns,
            rp,
        ],
    );
    g.production(
        alter_table_stmt,
        [kalter, ktable, qualified_name, kadd, kcolumn, col_def],
    );
    g.production(
        alter_table_stmt,
        [kalter, ktable, qualified_name, kadd, table_constraint],
    );
    g.production(
        alter_table_stmt,
        [kalter, ktable, qualified_name, krename, kto, qualified_name],
    );
    g.production(
        alter_table_stmt,
        [
            kalter,
            ktable,
            qualified_name,
            krename,
            kcolumn,
            id,
            kto,
            id,
        ],
    );
    g.production(
        alter_table_stmt,
        [kalter, ktable, qualified_name, krename, id, kto, id],
    );
    g.production(
        alter_table_stmt,
        [
            kalter,
            ktable,
            qualified_name,
            kdrop,
            kcolumn,
            opt_if_exists,
            id,
        ],
    );
    g.production(
        alter_table_stmt,
        [kalter, ktable, qualified_name, kdrop, opt_if_exists, id],
    );
    g.production(pragma_stmt, [kpragma, id, eq, expr]);
    g.production(pragma_stmt, [kpragma, id, lp, expr, rp]);
    g.production(index_columns, [id]);
    g.production(index_columns, [index_columns, comma, id]);
    g.production(begin_stmt, [kbegin]);
    g.production(begin_stmt, [kbegin, ktransaction]);
    g.production(begin_stmt, [kbegin, transaction_mode]);
    g.production(begin_stmt, [kbegin, transaction_mode, ktransaction]);
    g.production(transaction_mode, [kimmediate]);
    g.production(transaction_mode, [kexclusive]);
    g.production(transaction_mode, [kdeferred]);
    g.production(commit_stmt, [kcommit]);
    g.production(commit_stmt, [kcommit, ktransaction]);
    g.production(end_stmt, [kend]);
    g.production(end_stmt, [kend, ktransaction]);
    g.production(savepoint_stmt, [ksavepoint, id]);
    g.production(rollback_stmt, [krollback]);
    g.production(rollback_stmt, [krollback, ktransaction]);
    g.production(rollback_stmt, [krollback, ktransaction, kto, id]);
    g.production(
        rollback_stmt,
        [krollback, ktransaction, kto, ksavepoint, id],
    );
    g.production(rollback_stmt, [krollback, kto, id]);
    g.production(rollback_stmt, [krollback, kto, ksavepoint, id]);
    g.production(release_stmt, [krelease, id]);
    g.production(release_stmt, [krelease, ksavepoint, id]);
    g.production(opt_if_exists, []);
    g.production(opt_if_exists, [kif, kexists]);

    g.production(expr_list, [expr]);
    g.production(expr_list, [expr_list, comma, expr]);

    g.production(expr, [logical_or]);
    g.production(logical_or, [logical_and]);
    g.production(logical_or, [logical_or, kor, logical_and]);
    g.production(logical_and, [logical_not]);
    g.production(logical_and, [logical_and, kand, logical_not]);
    g.production(logical_not, [knot, logical_not]);
    g.production(logical_not, [predicate]);

    g.production(predicate, [additive]);
    g.production(predicate, [additive, comp_op, additive]);
    for op in [eq, neq, lt, lte, gt, gte, klike] {
        g.production(comp_op, [op]);
    }
    g.production(predicate, [additive, kis, knull]);
    g.production(predicate, [additive, kis, knot, knull]);
    g.production(predicate, [additive, kin, lp, expr_list, rp]);
    g.production(predicate, [additive, kin, subquery_expr]);
    g.production(predicate, [additive, knot, kin, lp, expr_list, rp]);
    g.production(predicate, [additive, kbetween, additive, kand, additive]);

    g.production(additive, [multiplicative]);
    g.production(additive, [additive, add_op, multiplicative]);
    for op in [plus, minus, concat] {
        g.production(add_op, [op]);
    }
    g.production(multiplicative, [unary]);
    g.production(multiplicative, [multiplicative, mul_op, unary]);
    for op in [star, slash, percent] {
        g.production(mul_op, [op]);
    }
    g.production(unary, [primary]);
    g.production(unary, [unary_op, unary]);
    for op in [plus, minus, tilde] {
        g.production(unary_op, [op]);
    }

    g.production(primary, [column_ref]);
    g.production(primary, [primary, coloncolon, data_type]);
    g.production(primary, [primary, kcollate, id]);
    g.production(primary, [number]);
    g.production(primary, [string]);
    g.production(primary, [ktrue]);
    g.production(primary, [kfalse]);
    g.production(primary, [kon]);
    g.production(primary, [koff]);
    g.production(primary, [knull]);
    g.production(primary, [func_call]);
    g.production(primary, [window_function]);
    g.production(primary, [exists_expr]);
    g.production(primary, [case_expr]);
    g.production(primary, [cast_expr]);
    g.production(primary, [subquery_expr]);
    g.production(primary, [lp, expr, rp]);

    g.production(column_ref, [id]);
    g.production(column_ref, [id, dot, id]);

    g.production(func_call, [id, lp, rp]);
    g.production(func_call, [id, lp, star, rp]);
    g.production(func_call, [id, lp, expr_list, rp]);
    g.production(func_call, [id, lp, kdistinct, expr_list, rp]);
    g.production(window_function, [func_call, kover, lp, window_spec, rp]);
    g.production(
        window_spec,
        [kpartition, kby, expr_list, korder, kby, order_items],
    );
    g.production(exists_expr, [kexists, lp, select_stmt, rp]);

    g.production(case_expr, [kcase, when_clauses, opt_else, kend]);
    g.production(case_expr, [kcase, expr, when_clauses, opt_else, kend]);
    g.production(when_clauses, [when_clause]);
    g.production(when_clauses, [when_clauses, when_clause]);
    g.production(when_clause, [kwhen, expr, kthen, expr]);
    g.production(opt_else, []);
    g.production(opt_else, [kelse, expr]);

    g.production(cast_expr, [kcast, lp, expr, kas, data_type, rp]);
    g.production(subquery_expr, [lp, select_stmt, rp]);

    g.start(script);
    g.compile().expect("valid SQL subset grammar")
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

fn identifier_pattern() -> Regex {
    let head = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
    ]);
    let unquoted = Regex::sequence([
        head.clone(),
        Regex::choice([head, Regex::range(b'0', b'9')]).zero_or_more(),
    ]);
    let quoted = Regex::sequence([
        Regex::byte(b'"'),
        Regex::choice([Regex::literal("\"\""), not_bytes(b"\"\r\n")]).one_or_more(),
        Regex::byte(b'"'),
    ]);
    let backtick = Regex::sequence([
        Regex::byte(b'`'),
        Regex::choice([Regex::literal("``"), not_bytes(b"`\r\n")]).one_or_more(),
        Regex::byte(b'`'),
    ]);
    let bracket = Regex::sequence([
        Regex::byte(b'['),
        Regex::choice([Regex::literal("]]"), not_bytes(b"]\r\n")]).one_or_more(),
        Regex::byte(b']'),
    ]);
    Regex::choice([unquoted, quoted, backtick, bracket])
}

fn number_pattern() -> Regex {
    let digits = Regex::range(b'0', b'9').one_or_more();
    Regex::sequence([
        digits.clone(),
        Regex::sequence([Regex::byte(b'.'), digits]).optional(),
    ])
}

fn single_quoted_string() -> Regex {
    let escaped_quote = Regex::literal("''");
    Regex::sequence([
        Regex::bytes(b"nNxX").optional(),
        Regex::byte(b'\''),
        Regex::choice([escaped_quote, not_bytes(b"'\r\n")]).zero_or_more(),
        Regex::byte(b'\''),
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
            "source_file",
            "select_statement",
            "with_clause",
            "common_table_expression",
            "from_clause",
            "join_clause",
            "where_clause",
            "group_by_clause",
            "order_by_clause",
            "limit_clause",
            "insert_statement",
            "upsert_clause",
            "update_statement",
            "delete_statement",
            "create_table_statement",
            "create_index_statement",
            "create_view_statement",
            "alter_table_statement",
            "pragma_statement",
            "table_constraint",
            "check_constraint",
            "begin_statement",
            "commit_statement",
            "end_statement",
            "savepoint_statement",
            "rollback_statement",
            "release_statement",
            "autoincrement_constraint",
            "case_expression",
            "cast_expression",
            "function_call",
            "window_function",
            "window_specification",
            "exists_expression",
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
}
