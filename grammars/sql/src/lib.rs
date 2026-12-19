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
    g.limits(ironoak_grammar::Limits {
        max_lr_states: 8_192,
        max_lr_items: 8_000_000,
        ..ironoak_grammar::Limits::default()
    });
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

    let ktemp = token(&mut g, "temp", Regex::choice([ci("temporary"), ci("temp")]));
    let kschema = token(&mut g, "schema", ci("schema"));
    let krole = token(&mut g, "role", ci("role"));
    let ktype = token(&mut g, "type", ci("type"));
    let kenum = token(&mut g, "enum", ci("enum"));
    let kextension = token(&mut g, "extension", ci("extension"));
    let kpublication = token(&mut g, "publication", ci("publication"));
    let kfunction = token(&mut g, "function", ci("function"));
    let kreturns = token(&mut g, "returns", ci("returns"));
    let klanguage = token(&mut g, "language", ci("language"));
    let kreplace = token(&mut g, "replace", ci("replace"));
    let kusing = token(&mut g, "using", ci("using"));
    let kconcurrently = token(&mut g, "concurrently", ci("concurrently"));
    let ktables = token(&mut g, "tables", ci("tables"));
    let ksequences = token(&mut g, "sequences", ci("sequences"));
    let kfunctions = token(&mut g, "functions", ci("functions"));
    let kroutines = token(&mut g, "routines", ci("routines"));
    let ktypes = token(&mut g, "types", ci("types"));
    let kschemas = token(&mut g, "schemas", ci("schemas"));
    let kengine = token(&mut g, "engine", ci("engine"));
    let kprivileges = token(&mut g, "privileges", ci("privileges"));
    let kusage = token(&mut g, "usage", ci("usage"));
    let kexecute = token(&mut g, "execute", ci("execute"));
    let ktruncate = token(&mut g, "truncate", ci("truncate"));
    let ktrigger = token(&mut g, "trigger", ci("trigger"));
    let kfor = token(&mut g, "for", ci("for"));
    let kexplain = token(&mut g, "explain", ci("explain"));
    let kanalyze = token(&mut g, "analyze", ci("analyze"));
    let kverbose = token(&mut g, "verbose", ci("verbose"));
    let ksession = token(&mut g, "session", ci("session"));
    let klocal = token(&mut g, "local", ci("local"));
    let kreset = token(&mut g, "reset", ci("reset"));
    let kauthorization = token(&mut g, "authorization", ci("authorization"));
    let kadmin = token(&mut g, "admin", ci("admin"));
    let koption = token(&mut g, "option", ci("option"));
    let konly = token(&mut g, "only", ci("only"));
    let kprecision = token(&mut g, "precision", ci("precision"));
    let ktime = token(&mut g, "time", ci("time"));
    let kzone = token(&mut g, "zone", ci("zone"));
    let kwithout = token(&mut g, "without", ci("without"));
    let kdate = token(&mut g, "date_type", ci("date"));
    let kinterval = token(&mut g, "interval_type", ci("interval"));
    let kjson = token(&mut g, "json_type", ci("json"));
    let kjsonb = token(&mut g, "jsonb_type", ci("jsonb"));
    let kbytea = token(&mut g, "bytea_type", ci("bytea"));
    let kuuid = token(&mut g, "uuid_type", ci("uuid"));
    let kvoid = token(&mut g, "void_type", ci("void"));
    let ksetof = token(&mut g, "setof", ci("setof"));
    let kout = token(&mut g, "out", ci("out"));
    let kinout = token(&mut g, "inout", ci("inout"));
    let kvariadic = token(&mut g, "variadic", ci("variadic"));
    let kimmutable = token(&mut g, "immutable", ci("immutable"));
    let kstable = token(&mut g, "stable", ci("stable"));
    let kvolatile = token(&mut g, "volatile", ci("volatile"));
    let kstrict = token(&mut g, "strict", ci("strict"));
    let kcalled = token(&mut g, "called", ci("called"));
    let kinput = token(&mut g, "input", ci("input"));
    let ksecurity = token(&mut g, "security", ci("security"));
    let kdefiner = token(&mut g, "definer", ci("definer"));
    let kinvoker = token(&mut g, "invoker", ci("invoker"));
    let kparallel = token(&mut g, "parallel", ci("parallel"));
    let kcost = token(&mut g, "cost", ci("cost"));
    let krows = token(&mut g, "rows", ci("rows"));
    let kleakproof = token(&mut g, "leakproof", ci("leakproof"));
    let kversion = token(&mut g, "version", ci("version"));
    let kpassword = token(&mut g, "password", ci("password"));
    let kencrypted = token(&mut g, "encrypted", ci("encrypted"));
    let kvalid = token(&mut g, "valid", ci("valid"));
    let kuntil = token(&mut g, "until", ci("until"));
    let kconnection = token(&mut g, "connection", ci("connection"));
    let ksysid = token(&mut g, "sysid", ci("sysid"));
    let krole_flag = token(
        &mut g,
        "role_flag",
        Regex::choice([
            ci("superuser"),
            ci("nosuperuser"),
            ci("createdb"),
            ci("nocreatedb"),
            ci("createrole"),
            ci("nocreaterole"),
            ci("inherit"),
            ci("noinherit"),
            ci("login"),
            ci("nologin"),
            ci("replication"),
            ci("noreplication"),
            ci("bypassrls"),
            ci("nobypassrls"),
        ]),
    );
    let kint = token(
        &mut g,
        "int_type",
        Regex::choice([ci("integer"), ci("int"), ci("bigint"), ci("smallint")]),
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
    let kfloat = token(&mut g, "float_type", ci("float"));
    let kdouble = token(&mut g, "double_type", ci("double"));
    let krename = token(&mut g, "rename", ci("rename"));
    let kcollate = token(&mut g, "collate", ci("collate"));
    let kpolicy = token(&mut g, "policy", ci("policy"));
    let ksequence = token(&mut g, "sequence", ci("sequence"));
    let kmaterialized = token(&mut g, "materialized", ci("materialized"));
    let krecursive = token(&mut g, "recursive", ci("recursive"));
    let klateral = token(&mut g, "lateral", ci("lateral"));
    let kcross = token(&mut g, "cross", ci("cross"));
    let kfull = token(&mut g, "full", ci("full"));
    let knatural = token(&mut g, "natural", ci("natural"));
    let kreturning = token(&mut g, "returning", ci("returning"));
    let knothing = token(&mut g, "nothing", ci("nothing"));
    let kilike = token(&mut g, "ilike", ci("ilike"));
    let knulls = token(&mut g, "nulls", ci("nulls"));
    let kfirst = token(&mut g, "first", ci("first"));
    let klast = token(&mut g, "last", ci("last"));
    let kpreserve = token(&mut g, "preserve", ci("preserve"));
    let krestart = token(&mut g, "restart", ci("restart"));
    let kdata = token(&mut g, "data", ci("data"));
    let krow = token(&mut g, "row", ci("row"));
    let klevel = token(&mut g, "level", ci("level"));
    let kenable = token(&mut g, "enable", ci("enable"));
    let kdisable = token(&mut g, "disable", ci("disable"));
    let kpermissive = token(&mut g, "permissive", ci("permissive"));
    let krestrictive = token(&mut g, "restrictive", ci("restrictive"));
    let krevoke = token(&mut g, "revoke", ci("revoke"));
    let koverriding = token(&mut g, "overriding", ci("overriding"));
    let ksystem = token(&mut g, "system", ci("system"));
    let kuser = token(&mut g, "user", ci("user"));
    let kvalue = token(&mut g, "value", ci("value"));
    let kleading = token(&mut g, "leading", ci("leading"));
    let ktrailing = token(&mut g, "trailing", ci("trailing"));
    let kboth = token(&mut g, "both", ci("both"));
    let ksubstring = token(&mut g, "substring", ci("substring"));
    let ktrim = token(&mut g, "trim", ci("trim"));
    let krange = token(&mut g, "range", ci("range"));
    let klist = token(&mut g, "list", ci("list"));
    let khash = token(&mut g, "hash", ci("hash"));
    let kordinality = token(&mut g, "ordinality", ci("ordinality"));
    let kbefore = token(&mut g, "before", ci("before"));
    let kafter = token(&mut g, "after", ci("after"));
    let kinstead = token(&mut g, "instead", ci("instead"));
    let kof = token(&mut g, "of", ci("of"));
    let keach = token(&mut g, "each", ci("each"));
    let kstatement = token(&mut g, "statement_kw", ci("statement"));
    let kprocedure = token(&mut g, "procedure", ci("procedure"));
    let kcall = token(&mut g, "call", ci("call"));
    let kowner = token(&mut g, "owner", ci("owner"));
    let karray = token(&mut g, "array", ci("array"));
    let kunbounded = token(&mut g, "unbounded", ci("unbounded"));
    let kpreceding = token(&mut g, "preceding", ci("preceding"));
    let kfollowing = token(&mut g, "following", ci("following"));
    let kcurrent = token(&mut g, "current", ci("current"));
    let kunknown = token(&mut g, "unknown", ci("unknown"));
    let korder_groups = token(&mut g, "groups", ci("groups"));
    let kcomment = token(&mut g, "comment_kw", ci("comment"));
    let kvacuum = token(&mut g, "vacuum", ci("vacuum"));
    let kvalidate_kw = token(&mut g, "validate", ci("validate"));
    let kreplica = token(&mut g, "replica", ci("replica"));
    let kat = token(&mut g, "at", ci("at"));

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
    let empty_brackets = token(&mut g, "[]", Regex::literal("[]"));
    let long_arrow = token(&mut g, "->>", Regex::literal("->>"));
    let arrow = token(&mut g, "->", Regex::literal("->"));
    let hash_long_arrow = token(&mut g, "#>>", Regex::literal("#>>"));
    let hash_arrow = token(&mut g, "#>", Regex::literal("#>"));
    let hash_minus = token(&mut g, "#-", Regex::literal("#-"));
    let qmark_pipe = token(&mut g, "?|", Regex::literal("?|"));
    let qmark_amp = token(&mut g, "?&", Regex::literal("?&"));
    let qmark = token(&mut g, "?", Regex::literal("?"));
    let at_gt = token(&mut g, "@>", Regex::literal("@>"));
    let lt_at = token(&mut g, "<@", Regex::literal("<@"));
    let tilde_star = token(&mut g, "~*", Regex::literal("~*"));
    let bang_tilde_star = token(&mut g, "!~*", Regex::literal("!~*"));
    let bang_tilde = token(&mut g, "!~", Regex::literal("!~"));
    let tilde = token(&mut g, "~", Regex::literal("~"));
    let amp_amp = token(&mut g, "&&", Regex::literal("&&"));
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
    let array_open = token(
        &mut g,
        "array[",
        Regex::sequence([
            ci("array"),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::byte(b'['),
        ]),
    );
    let rbracket = token(&mut g, "]", Regex::literal("]"));
    // Registered before `identifier` so numeric/slice subscripts like `[1]`, `[1:3]`, `[:]`
    // tokenize as subscripts while SQL Server bracket identifiers like `[AlbumId]` and
    // `[Order Details]` continue to tokenize as `identifier`.
    let int_subscript = g.terminal("array_subscript", array_subscript_pattern(), true);

    let id_tok = g.terminal("identifier", identifier_pattern(), true);
    let number = g.terminal("number", number_pattern(), true);
    let string = g.terminal("string", sql_string_literal(), true);
    let id = g.nonterminal("unreserved_identifier", false);

    let script = g.nonterminal("source_file", true);
    let stmts = g.nonterminal("statements", false);
    let stmt_list = g.nonterminal("statement_list", false);
    let stmt_sep = g.nonterminal("statement_separator", false);
    let stmt = g.nonterminal("statement", false);
    let block_stmts = g.nonterminal("block_statements", false);
    let block_stmt = g.nonterminal("block_statement", false);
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
    let from_items = g.nonterminal("from_items", false);
    let from_item = g.nonterminal("from_item", false);
    let table_ref = g.nonterminal("table_reference", true);
    let opt_as_alias = g.nonterminal("optional_as_alias", false);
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
    let opt_nulls = g.nonterminal("optional_nulls_order", false);
    let opt_limit = g.nonterminal("optional_limit_clause", false);
    let limit_clause = g.nonterminal("limit_clause", true);
    let opt_returning = g.nonterminal("optional_returning_clause", false);
    let opt_overriding = g.nonterminal("optional_overriding_clause", false);
    let opt_upsert = g.nonterminal("optional_upsert_clause", false);
    let opt_on_commit = g.nonterminal("optional_on_commit", false);
    let opt_partition_by = g.nonterminal("optional_partition_by", false);
    let opt_using_clause = g.nonterminal("optional_table_using_clause", false);
    let opt_policy_as = g.nonterminal("optional_policy_as", false);
    let opt_policy_for = g.nonterminal("optional_policy_for", false);
    let opt_policy_to = g.nonterminal("optional_policy_to", false);
    let opt_policy_using = g.nonterminal("optional_policy_using", false);
    let opt_policy_check = g.nonterminal("optional_policy_check", false);
    let alter_actions = g.nonterminal("alter_table_actions", false);
    let alter_action = g.nonterminal("alter_table_action", false);
    let opt_column_kw = g.nonterminal("optional_column_keyword", false);
    let opt_materialized = g.nonterminal("optional_materialized", false);
    let opt_recursive = g.nonterminal("optional_recursive", false);
    let drop_index_stmt = g.nonterminal("drop_index_statement", true);
    let drop_view_stmt = g.nonterminal("drop_view_statement", true);
    let drop_sequence_stmt = g.nonterminal("drop_sequence_statement", true);
    let drop_policy_stmt = g.nonterminal("drop_policy_statement", true);
    let drop_type_stmt = g.nonterminal("drop_type_statement", true);
    let drop_function_stmt = g.nonterminal("drop_function_statement", true);
    let drop_publication_stmt = g.nonterminal("drop_publication_statement", true);
    let create_trigger_stmt = g.nonterminal("create_trigger_statement", true);
    let create_procedure_stmt = g.nonterminal("create_procedure_statement", true);
    let alter_function_stmt = g.nonterminal("alter_function_statement", true);
    let call_stmt = g.nonterminal("call_statement", true);
    let comment_stmt = g.nonterminal("comment_statement", true);
    let vacuum_stmt = g.nonterminal("vacuum_statement", true);
    let analyze_stmt = g.nonterminal("analyze_statement", true);
    let reset_stmt = g.nonterminal("reset_statement", true);
    let alter_publication_stmt = g.nonterminal("alter_publication_statement", true);
    let opt_not_valid = g.nonterminal("optional_not_valid", false);
    let comment_target = g.nonterminal("comment_target", false);
    let trigger_timing = g.nonterminal("trigger_timing", false);
    let trigger_events = g.nonterminal("trigger_events", false);
    let trigger_event = g.nonterminal("trigger_event", false);
    let opt_for_each = g.nonterminal("optional_for_each", false);
    let opt_trigger_when = g.nonterminal("optional_trigger_when", false);
    let opt_func_params_paren = g.nonterminal("optional_function_params_paren", false);
    let opt_ordinality = g.nonterminal("optional_with_ordinality", false);
    let opt_table_alias = g.nonterminal("optional_table_alias", false);
    let opt_partition_spec = g.nonterminal("optional_partition_spec", false);
    let opt_window_partition = g.nonterminal("optional_window_partition", false);
    let opt_window_order = g.nonterminal("optional_window_order", false);
    let opt_window_frame = g.nonterminal("optional_window_frame", false);
    let frame_bound = g.nonterminal("window_frame_bound", false);
    let frame_mode = g.nonterminal("window_frame_mode", false);
    let row_exprs = g.nonterminal("row_expressions", false);
    let array_subquery = g.nonterminal("array_subquery_expression", true);
    let array_ctor = g.nonterminal("array_constructor", true);
    let subscript_expr = g.nonterminal("subscript_expression", true);
    let alter_default_privs_stmt = g.nonterminal("alter_default_privileges_statement", true);
    let opt_for_roles = g.nonterminal("optional_for_roles", false);
    let opt_in_schemas = g.nonterminal("optional_in_schemas", false);
    let default_priv_target = g.nonterminal("default_privilege_target", false);
    let opt_with_grant_option = g.nonterminal("optional_with_grant_option", false);
    let opt_grant_option_for = g.nonterminal("optional_grant_option_for", false);
    let opt_table_options = g.nonterminal("optional_table_options", false);
    let opt_with_clause = g.nonterminal("optional_with_clause", false);
    let create_policy_stmt = g.nonterminal("create_policy_statement", true);
    let alter_index_stmt = g.nonterminal("alter_index_statement", true);
    let alter_sequence_stmt = g.nonterminal("alter_sequence_statement", true);
    let revoke_stmt = g.nonterminal("revoke_statement", true);
    let json_expr = g.nonterminal("json_access_expression", true);
    let tz_spec = g.nonterminal("time_zone_spec", false);
    let json_arrow_op = g.nonterminal("json_arrow_operator", false);
    let func_name = g.nonterminal("function_name", false);
    let func_args = g.nonterminal("function_arguments", false);
    let alias_col = g.nonterminal("table_alias_column", false);
    let alias_cols = g.nonterminal("table_alias_columns", false);
    let trim_spec = g.nonterminal("trim_specification", false);
    let index_item = g.nonterminal("index_item", false);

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
    let create_database_stmt = g.nonterminal("create_database_statement", true);
    let create_schema_stmt = g.nonterminal("create_schema_statement", true);
    let drop_schema_stmt = g.nonterminal("drop_schema_statement", true);
    let create_role_stmt = g.nonterminal("create_role_statement", true);
    let alter_role_stmt = g.nonterminal("alter_role_statement", true);
    let create_type_stmt = g.nonterminal("create_type_statement", true);
    let create_extension_stmt = g.nonterminal("create_extension_statement", true);
    let create_publication_stmt = g.nonterminal("create_publication_statement", true);
    let create_function_stmt = g.nonterminal("create_function_statement", true);
    let do_stmt = g.nonterminal("do_statement", true);
    let set_stmt = g.nonterminal("set_statement", true);
    let explain_stmt = g.nonterminal("explain_statement", true);
    let explain_target = g.nonterminal("explain_target", false);
    let explain_options = g.nonterminal("explain_options", false);
    let explain_option = g.nonterminal("explain_option", false);
    let drop_database_stmt = g.nonterminal("drop_database_statement", true);
    let alter_database_stmt = g.nonterminal("alter_database_statement", true);
    let use_stmt = g.nonterminal("use_statement", true);
    let if_exists_block_stmt = g.nonterminal("if_exists_block_statement", true);
    let go_stmt = g.nonterminal("go_statement", true);
    let grant_stmt = g.nonterminal("grant_statement", true);
    let grant_privileges = g.nonterminal("grant_privileges", false);
    let grant_privilege = g.nonterminal("grant_privilege", false);
    let grant_priv_words = g.nonterminal("grant_privilege_words", false);
    let grant_target = g.nonterminal("grant_target", false);
    let connect_stmt = g.nonterminal("connect_statement", true);
    let exit_stmt = g.nonterminal("exit_statement", true);
    let psql_connect_stmt = g.nonterminal("psql_connect_statement", true);
    let opt_temp = g.nonterminal("optional_temporary", false);
    let opt_unique = g.nonterminal("optional_unique", false);
    let opt_concurrently = g.nonterminal("optional_concurrently", false);
    let opt_only = g.nonterminal("optional_only", false);
    let opt_index_name = g.nonterminal("optional_index_name", false);
    let opt_using = g.nonterminal("optional_using_clause", false);
    let opt_with_options = g.nonterminal("optional_with_options", false);
    let option_list = g.nonterminal("option_list", false);
    let option_item = g.nonterminal("option_item", false);
    let opt_cascade_restrict = g.nonterminal("optional_cascade_restrict", false);
    let opt_with = g.nonterminal("optional_with", false);
    let db_options = g.nonterminal("database_options", false);
    let db_option = g.nonterminal("database_option", false);
    let opt_eq = g.nonterminal("optional_eq", false);
    let role_options = g.nonterminal("role_options", false);
    let role_option = g.nonterminal("role_option", false);
    let ext_options = g.nonterminal("extension_options", false);
    let ext_option = g.nonterminal("extension_option", false);
    let opt_string_list = g.nonterminal("optional_string_list", false);
    let string_list = g.nonterminal("string_list", false);
    let qname_list = g.nonterminal("qualified_name_list", false);
    let opt_func_params = g.nonterminal("optional_function_parameters", false);
    let func_params = g.nonterminal("function_parameters", false);
    let func_param = g.nonterminal("function_parameter", true);
    let opt_param_mode = g.nonterminal("optional_parameter_mode", false);
    let opt_param_default = g.nonterminal("optional_parameter_default", false);
    let func_return_type = g.nonterminal("function_return_type", false);
    let func_attrs = g.nonterminal("function_attributes", false);
    let func_attr = g.nonterminal("function_attribute", false);
    let set_op = g.nonterminal("set_operator", false);
    let set_values = g.nonterminal("set_values", false);
    let set_value = g.nonterminal("set_value", false);
    let signed_number = g.nonterminal("signed_number", false);
    let opt_tz = g.nonterminal("optional_time_zone", false);
    let typed_string = g.nonterminal("typed_string_literal", true);
    let literal_type_name = g.nonterminal("literal_type_name", false);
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

    let drop_table_stmt = g.nonterminal("drop_table_statement", true);
    g.production(id, [id_tok]);
    for kw in [
        ktemp,
        kschema,
        krole,
        ktype,
        kenum,
        kextension,
        kpublication,
        kfunction,
        kreturns,
        klanguage,
        kreplace,
        ktables,
        ksequences,
        kfunctions,
        kroutines,
        ktypes,
        kschemas,
        kengine,
        kprivileges,
        kusage,
        kexecute,
        ktruncate,
        ktrigger,
        kfor,
        kexplain,
        kverbose,
        ksession,
        klocal,
        kreset,
        kadmin,
        koption,
        ktime,
        kzone,
        kdate,
        kinterval,
        kjson,
        kjsonb,
        kbytea,
        kuuid,
        kvoid,
        kimmutable,
        kstable,
        kvolatile,
        kstrict,
        kcalled,
        kinput,
        ksecurity,
        kdefiner,
        kinvoker,
        kparallel,
        kcost,
        krows,
        kleakproof,
        kversion,
        kpassword,
        kencrypted,
        kvalid,
        kuntil,
        kconnection,
        ksysid,
        krole_flag,
        kidentity,
        kpolicy,
        ksequence,
        knothing,
        kpreserve,
        krestart,
        kdata,
        krow,
        klevel,
        kenable,
        kdisable,
        kpermissive,
        krestrictive,
        krevoke,
        koverriding,
        ksystem,
        kuser,
        kvalue,
        krange,
        klist,
        khash,
        krelease,
        kdatabase,
        kordinality,
        kbefore,
        kafter,
        kinstead,
        kof,
        keach,
        kstatement,
        kprocedure,
        kcall,
        kowner,
        kcurrent,
        kunknown,
        korder_groups,
        kkey,
        kcomment,
        kvacuum,
        kvalidate_kw,
        kreplica,
    ] {
        g.production(id, [kw]);
    }

    g.production(script, [stmts]);
    g.production(stmts, []);
    g.production(stmts, [stmt_sep]);
    g.production(stmts, [stmt_list]);
    g.production(stmts, [stmt_list, stmt_sep]);
    g.production(stmts, [stmt_sep, stmt_list]);
    g.production(stmts, [stmt_sep, stmt_list, stmt_sep]);
    g.production(stmt_list, [stmt]);
    g.production(stmt_list, [stmt_list, stmt_sep, stmt]);
    g.production(stmt_sep, [semi]);
    g.production(stmt_sep, [go_stmt]);
    g.production(stmt_sep, [stmt_sep, semi]);
    g.production(stmt_sep, [stmt_sep, go_stmt]);
    g.production(block_stmts, []);
    g.production(block_stmts, [block_stmts, block_stmt, semi]);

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
        drop_index_stmt,
        drop_view_stmt,
        drop_sequence_stmt,
        drop_policy_stmt,
        drop_type_stmt,
        drop_function_stmt,
        drop_publication_stmt,
        create_trigger_stmt,
        create_procedure_stmt,
        alter_function_stmt,
        call_stmt,
        comment_stmt,
        vacuum_stmt,
        analyze_stmt,
        reset_stmt,
        alter_publication_stmt,
        create_policy_stmt,
        alter_index_stmt,
        alter_sequence_stmt,
        alter_default_privs_stmt,
        revoke_stmt,
        create_database_stmt,
        drop_database_stmt,
        alter_database_stmt,
        create_schema_stmt,
        drop_schema_stmt,
        create_role_stmt,
        alter_role_stmt,
        create_type_stmt,
        create_extension_stmt,
        create_publication_stmt,
        create_function_stmt,
        do_stmt,
        set_stmt,
        explain_stmt,
        use_stmt,
        if_exists_block_stmt,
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
    g.production(
        create_view_stmt,
        [kcreate, opt_temp, kview, qualified_name, kas, select_stmt],
    );
    g.production(
        create_view_stmt,
        [
            kcreate,
            kor,
            kreplace,
            opt_temp,
            kview,
            qualified_name,
            kas,
            select_stmt,
        ],
    );
    g.production(with_clause, [kwith, opt_recursive, cte_list]);
    g.production(opt_recursive, []);
    g.production(opt_recursive, [krecursive]);
    g.production(cte_list, [cte]);
    g.production(cte_list, [cte_list, comma, cte]);
    g.production(
        cte,
        [id, opt_columns, kas, opt_materialized, lp, query_expr, rp],
    );
    g.production(opt_materialized, []);
    g.production(opt_materialized, [kmaterialized]);
    g.production(opt_materialized, [knot, kmaterialized]);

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
    g.production(opt_distinct, [kdistinct, kon, lp, expr_list, rp]);

    g.production(select_list, [select_item]);
    g.production(select_list, [select_list, comma, select_item]);
    g.production(select_item, [star]);
    g.production(select_item, [id, dot, star]);
    g.production(select_item, [expr]);
    g.production(select_item, [expr, kas, id]);
    g.production(select_item, [expr, kas, string]);
    g.production(select_item, [expr, id]);

    g.production(opt_from, []);
    g.production(opt_from, [from_clause]);
    g.production(from_clause, [kfrom, from_items]);
    g.production(from_items, [from_item]);
    g.production(from_items, [from_items, comma, from_item]);
    g.production(from_item, [table_ref, join_clauses]);
    g.production(opt_as_alias, []);
    g.production(opt_as_alias, [id]);
    g.production(opt_as_alias, [kas, id]);
    g.production(alias_col, [id]);
    g.production(alias_col, [id, data_type]);
    g.production(alias_cols, [alias_col]);
    g.production(alias_cols, [alias_cols, comma, alias_col]);
    g.production(opt_table_alias, [opt_as_alias]);
    g.production(opt_table_alias, [id, lp, alias_cols, rp]);
    g.production(opt_table_alias, [kas, id, lp, alias_cols, rp]);
    g.production(opt_ordinality, []);
    g.production(opt_ordinality, [kwith, kordinality]);
    g.production(table_ref, [id, opt_as_alias]);
    g.production(table_ref, [id, dot, id, opt_as_alias]);
    g.production(table_ref, [id, dot, id, dot, id, opt_as_alias]);
    g.production(table_ref, [lp, select_stmt, rp, opt_table_alias]);
    g.production(table_ref, [klateral, lp, select_stmt, rp, opt_table_alias]);
    g.production(
        table_ref,
        [klateral, func_call, opt_ordinality, opt_table_alias],
    );

    g.production(join_clauses, []);
    g.production(join_clauses, [join_clauses, join_clause]);
    g.production(join_clause, [join_type, kjoin, table_ref, kon, expr]);
    g.production(
        join_clause,
        [join_type, kjoin, table_ref, kusing, lp, id_list, rp],
    );
    g.production(join_clause, [kcross, kjoin, table_ref]);
    g.production(join_clause, [knatural, join_type, kjoin, table_ref]);
    g.production(join_type, []);
    g.production(join_type, [kinner]);
    g.production(join_type, [kleft]);
    g.production(join_type, [kleft, kouter]);
    g.production(join_type, [kright]);
    g.production(join_type, [kright, kouter]);
    g.production(join_type, [kfull]);
    g.production(join_type, [kfull, kouter]);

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
    g.production(order_item, [expr, opt_dir, opt_nulls]);
    g.production(opt_dir, []);
    g.production(opt_dir, [kasc]);
    g.production(opt_dir, [kdesc]);
    g.production(opt_nulls, []);
    g.production(opt_nulls, [knulls, kfirst]);
    g.production(opt_nulls, [knulls, klast]);
    g.production(opt_returning, []);
    g.production(opt_returning, [kreturning, select_list]);

    g.production(opt_limit, []);
    g.production(opt_limit, [limit_clause]);
    g.production(limit_clause, [klimit, expr]);
    g.production(limit_clause, [klimit, expr, koffset, expr]);

    g.production(opt_with_clause, []);
    g.production(opt_with_clause, [with_clause]);
    g.production(opt_overriding, []);
    g.production(opt_overriding, [koverriding, ksystem, kvalue]);
    g.production(opt_overriding, [koverriding, kuser, kvalue]);
    g.production(opt_upsert, []);
    g.production(opt_upsert, [upsert_clause]);
    g.production(
        insert_stmt,
        [
            opt_with_clause,
            kinsert,
            kinto,
            qualified_name,
            opt_columns,
            opt_overriding,
            kvalues,
            value_rows,
            opt_upsert,
            opt_returning,
        ],
    );
    g.production(
        insert_stmt,
        [
            opt_with_clause,
            kinsert,
            kinto,
            qualified_name,
            kdefault,
            kvalues,
            opt_upsert,
            opt_returning,
        ],
    );
    g.production(
        insert_stmt,
        [
            opt_with_clause,
            kinsert,
            kinto,
            qualified_name,
            opt_columns,
            opt_overriding,
            select_stmt,
            opt_upsert,
            opt_returning,
        ],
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
            opt_where,
        ],
    );
    g.production(
        upsert_clause,
        [kon, kconflict, lp, id_list, rp, kdo, knothing],
    );
    g.production(upsert_clause, [kon, kconflict, kdo, knothing]);

    g.production(
        update_stmt,
        [
            opt_with_clause,
            kupdate,
            opt_only,
            qualified_name,
            opt_as_alias,
            kset,
            assign_list,
            opt_from,
            opt_where,
            opt_returning,
        ],
    );
    g.production(assign_list, [assign_item]);
    g.production(assign_list, [assign_list, comma, assign_item]);
    g.production(assign_item, [id, eq, expr]);

    g.production(opt_using_clause, []);
    g.production(opt_using_clause, [kusing, from_items]);
    g.production(
        delete_stmt,
        [
            opt_with_clause,
            kdelete,
            kfrom,
            opt_only,
            qualified_name,
            opt_as_alias,
            opt_using_clause,
            opt_where,
            opt_returning,
        ],
    );

    g.production(opt_partition_by, []);
    g.production(
        opt_partition_by,
        [kpartition, kby, krange, lp, expr_list, rp],
    );
    g.production(
        opt_partition_by,
        [kpartition, kby, klist, lp, expr_list, rp],
    );
    g.production(
        opt_partition_by,
        [kpartition, kby, khash, lp, expr_list, rp],
    );
    g.production(opt_on_commit, []);
    g.production(opt_on_commit, [kon, kcommit, kpreserve, krows]);
    g.production(opt_on_commit, [kon, kcommit, kdelete, krows]);
    g.production(opt_on_commit, [kon, kcommit, kdrop]);
    g.production(
        create_table_stmt,
        [
            kcreate,
            opt_temp,
            ktable,
            opt_if_not_exists,
            qualified_name,
            lp,
            col_defs,
            rp,
            opt_partition_by,
            opt_table_options,
        ],
    );
    g.production(opt_table_options, []);
    g.production(opt_table_options, [kengine, opt_eq, id]);
    g.production(
        create_table_stmt,
        [
            kcreate,
            opt_temp,
            ktable,
            opt_if_not_exists,
            qualified_name,
            opt_on_commit,
            kas,
            select_stmt,
        ],
    );
    g.production(opt_partition_spec, [kfor, kvalues, kin, lp, expr_list, rp]);
    g.production(
        opt_partition_spec,
        [
            kfor, kvalues, kfrom, lp, expr_list, rp, kto, lp, expr_list, rp,
        ],
    );
    g.production(
        opt_partition_spec,
        [kfor, kvalues, kwith, lp, option_list, rp],
    );
    g.production(opt_partition_spec, [kdefault]);
    g.production(
        create_table_stmt,
        [
            kcreate,
            opt_temp,
            ktable,
            opt_if_not_exists,
            qualified_name,
            kpartition,
            kof,
            qualified_name,
            opt_partition_spec,
        ],
    );
    g.production(opt_temp, []);
    g.production(opt_temp, [ktemp]);
    g.production(opt_if_not_exists, []);
    g.production(opt_if_not_exists, [kif, knot, kexists]);
    g.production(col_defs, [col_def]);
    g.production(col_defs, [col_defs, comma, col_def]);
    g.production(col_defs, [col_defs, comma, table_constraint]);
    g.production(table_constraint, [opt_constraint_name, check_constraint]);
    g.production(col_def, [id, data_type, col_constraints]);
    g.production(opt_clustered, []);
    g.production(opt_clustered, [kclustered]);
    g.production(opt_clustered, [knonclustered]);
    g.production(
        table_constraint,
        [opt_constraint_name, kunique, lp, id_list, rp],
    );
    g.production(
        table_constraint,
        [opt_constraint_name, kprimary, kkey, kusing, kindex, id],
    );
    g.production(
        table_constraint,
        [opt_constraint_name, kunique, kusing, kindex, id],
    );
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
    g.production(opt_not_valid, []);
    g.production(opt_not_valid, [knot, kvalid]);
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
            opt_not_valid,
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
        kint, ktext, kbool_type, ktimestamp, knumeric, knvarchar, kdatetime, kfloat, kdouble,
    ] {
        g.production(data_type, [t]);
        g.production(literal_type_name, [t]);
    }
    for t in [kdate, ktime, kinterval, kjson, kjsonb, kbytea, kuuid, kvoid] {
        g.production(literal_type_name, [t]);
    }
    g.production(data_type, [kdouble, kprecision]);
    g.production(literal_type_name, [kdouble, kprecision]);
    g.production(data_type, [ktimestamp, opt_tz]);
    g.production(data_type, [ktime, opt_tz]);
    g.production(opt_tz, [kwith, ktime, kzone]);
    g.production(opt_tz, [kwithout, ktime, kzone]);
    g.production(data_type, [id]);
    g.production(data_type, [id, dot, id]);
    g.production(data_type, [id, lp, number, rp]);
    g.production(data_type, [id, lp, number, comma, number, rp]);
    g.production(data_type, [kint, lp, number, rp]);
    g.production(data_type, [ktext, lp, number, rp]);
    g.production(data_type, [knumeric, lp, number, rp]);
    g.production(data_type, [knumeric, lp, number, comma, number, rp]);
    g.production(data_type, [knvarchar, lp, number, rp]);
    g.production(data_type, [ktimestamp, lp, number, rp]);
    g.production(data_type, [ktimestamp, lp, number, rp, opt_tz]);
    g.production(data_type, [knchar]);
    g.production(data_type, [kchar]);
    g.production(data_type, [kblob]);
    g.production(data_type, [knchar, lp, number, rp]);
    g.production(data_type, [kchar, lp, number, rp]);
    g.production(data_type, [data_type, empty_brackets]);

    g.production(col_constraints, []);
    g.production(col_constraints, [col_constraints, col_constraint]);
    g.production(col_constraint, [kconstraint, id, col_constraint]);
    g.production(col_constraint, [kprimary, kkey]);
    g.production(autoincrement_constraint, [kautoincrement]);
    g.production(col_constraint, [autoincrement_constraint]);
    g.production(col_constraint, [kidentity]);
    g.production(col_constraint, [kidentity, lp, number, comma, number, rp]);
    g.production(col_constraint, [kgenerated, kalways, kas, kidentity]);
    g.production(col_constraint, [kgenerated, kby, kdefault, kas, kidentity]);
    g.production(col_constraint, [knull]);
    g.production(col_constraint, [knot, knull]);
    g.production(col_constraint, [kunique]);
    g.production(col_constraint, [kdefault, primary]);
    g.production(col_constraint, [kdefault, minus, number]);
    g.production(col_constraint, [kdefault, plus, number]);
    g.production(
        col_constraint,
        [kreferences, qualified_name, lp, id, rp, reference_actions],
    );
    g.production(
        col_constraint,
        [kreferences, qualified_name, reference_actions],
    );
    g.production(check_constraint, [kcheck, lp, expr, rp]);
    g.production(col_constraint, [check_constraint]);

    g.production(
        drop_table_stmt,
        [
            kdrop,
            ktable,
            opt_if_exists,
            qname_list,
            opt_cascade_restrict,
        ],
    );
    g.production(
        drop_index_stmt,
        [
            kdrop,
            kindex,
            opt_concurrently,
            opt_if_exists,
            qname_list,
            opt_cascade_restrict,
        ],
    );
    g.production(
        drop_view_stmt,
        [
            kdrop,
            kview,
            opt_if_exists,
            qname_list,
            opt_cascade_restrict,
        ],
    );
    g.production(
        drop_sequence_stmt,
        [
            kdrop,
            ksequence,
            opt_if_exists,
            qname_list,
            opt_cascade_restrict,
        ],
    );
    g.production(
        drop_policy_stmt,
        [
            kdrop,
            kpolicy,
            opt_if_exists,
            id,
            kon,
            qualified_name,
            opt_cascade_restrict,
        ],
    );
    g.production(
        drop_type_stmt,
        [
            kdrop,
            ktype,
            opt_if_exists,
            qname_list,
            opt_cascade_restrict,
        ],
    );
    g.production(opt_func_params_paren, []);
    g.production(opt_func_params_paren, [lp, opt_func_params, rp]);
    g.production(
        drop_function_stmt,
        [
            kdrop,
            kfunction,
            opt_if_exists,
            qualified_name,
            opt_func_params_paren,
            opt_cascade_restrict,
        ],
    );
    g.production(
        drop_publication_stmt,
        [
            kdrop,
            kpublication,
            opt_if_exists,
            id_list,
            opt_cascade_restrict,
        ],
    );
    g.production(trigger_timing, [kbefore]);
    g.production(trigger_timing, [kafter]);
    g.production(trigger_timing, [kinstead, kof]);
    g.production(trigger_event, [kinsert]);
    g.production(trigger_event, [kupdate]);
    g.production(trigger_event, [kupdate, kof, id_list]);
    g.production(trigger_event, [kdelete]);
    g.production(trigger_event, [ktruncate]);
    g.production(trigger_events, [trigger_event]);
    g.production(trigger_events, [trigger_events, kor, trigger_event]);
    g.production(opt_for_each, []);
    g.production(opt_for_each, [kfor, krow]);
    g.production(opt_for_each, [kfor, kstatement]);
    g.production(opt_for_each, [kfor, keach, krow]);
    g.production(opt_for_each, [kfor, keach, kstatement]);
    g.production(opt_trigger_when, []);
    g.production(opt_trigger_when, [kwhen, lp, expr, rp]);
    g.production(
        create_trigger_stmt,
        [
            kcreate,
            ktrigger,
            id,
            trigger_timing,
            trigger_events,
            kon,
            qualified_name,
            opt_for_each,
            opt_trigger_when,
            kexecute,
            kfunction,
            func_call,
        ],
    );
    g.production(
        create_trigger_stmt,
        [
            kcreate,
            ktrigger,
            id,
            trigger_timing,
            trigger_events,
            kon,
            qualified_name,
            opt_for_each,
            opt_trigger_when,
            kexecute,
            kprocedure,
            func_call,
        ],
    );
    g.production(
        create_trigger_stmt,
        [
            kcreate,
            kor,
            kreplace,
            ktrigger,
            id,
            trigger_timing,
            trigger_events,
            kon,
            qualified_name,
            opt_for_each,
            opt_trigger_when,
            kexecute,
            kfunction,
            func_call,
        ],
    );
    g.production(
        create_trigger_stmt,
        [
            kcreate,
            kor,
            kreplace,
            ktrigger,
            id,
            trigger_timing,
            trigger_events,
            kon,
            qualified_name,
            opt_for_each,
            opt_trigger_when,
            kexecute,
            kprocedure,
            func_call,
        ],
    );
    g.production(
        create_procedure_stmt,
        [
            kcreate,
            kprocedure,
            qualified_name,
            lp,
            opt_func_params,
            rp,
            func_attrs,
        ],
    );
    g.production(
        create_procedure_stmt,
        [
            kcreate,
            kor,
            kreplace,
            kprocedure,
            qualified_name,
            lp,
            opt_func_params,
            rp,
            func_attrs,
        ],
    );
    g.production(
        alter_function_stmt,
        [
            kalter,
            kfunction,
            qualified_name,
            lp,
            opt_func_params,
            rp,
            kowner,
            kto,
            id,
        ],
    );
    g.production(call_stmt, [kcall, func_call]);
    g.production(comment_target, [ktable, qualified_name]);
    g.production(comment_target, [kcolumn, qualified_name]);
    g.production(comment_target, [kindex, qualified_name]);
    g.production(comment_target, [kview, qualified_name]);
    g.production(comment_target, [kschema, id]);
    g.production(comment_target, [ktype, qualified_name]);
    g.production(comment_target, [kdatabase, id]);
    g.production(comment_target, [ksequence, qualified_name]);
    g.production(comment_target, [kpolicy, id, kon, qualified_name]);
    g.production(
        comment_target,
        [kfunction, qualified_name, opt_func_params_paren],
    );
    g.production(comment_stmt, [kcomment, kon, comment_target, kis, string]);
    g.production(comment_stmt, [kcomment, kon, comment_target, kis, knull]);
    g.production(vacuum_stmt, [kvacuum]);
    g.production(vacuum_stmt, [kvacuum, kanalyze]);
    g.production(vacuum_stmt, [kvacuum, qname_list]);
    g.production(vacuum_stmt, [kvacuum, kanalyze, qname_list]);
    g.production(analyze_stmt, [kanalyze]);
    g.production(analyze_stmt, [kanalyze, qname_list]);
    g.production(analyze_stmt, [kanalyze, kverbose, qname_list]);
    g.production(reset_stmt, [kreset, kall]);
    g.production(reset_stmt, [kreset, qualified_name]);
    g.production(
        alter_publication_stmt,
        [kalter, kpublication, id, kadd, ktable, qname_list],
    );
    g.production(
        alter_publication_stmt,
        [kalter, kpublication, id, kdrop, ktable, qname_list],
    );
    g.production(
        alter_publication_stmt,
        [kalter, kpublication, id, kset, ktable, qname_list],
    );
    g.production(opt_policy_as, []);
    g.production(opt_policy_as, [kas, kpermissive]);
    g.production(opt_policy_as, [kas, krestrictive]);
    g.production(opt_policy_for, []);
    g.production(opt_policy_for, [kfor, kall]);
    g.production(opt_policy_for, [kfor, kselect]);
    g.production(opt_policy_for, [kfor, kinsert]);
    g.production(opt_policy_for, [kfor, kupdate]);
    g.production(opt_policy_for, [kfor, kdelete]);
    g.production(opt_policy_to, []);
    g.production(opt_policy_to, [kto, id_list]);
    g.production(opt_policy_using, []);
    g.production(opt_policy_using, [kusing, lp, expr, rp]);
    g.production(opt_policy_check, []);
    g.production(opt_policy_check, [kwith, kcheck, lp, expr, rp]);
    g.production(
        create_policy_stmt,
        [
            kcreate,
            kpolicy,
            id,
            kon,
            qualified_name,
            opt_policy_as,
            opt_policy_for,
            opt_policy_to,
            opt_policy_using,
            opt_policy_check,
        ],
    );
    g.production(
        alter_index_stmt,
        [
            kalter,
            kindex,
            opt_if_exists,
            qualified_name,
            krename,
            kto,
            id,
        ],
    );
    g.production(
        alter_sequence_stmt,
        [kalter, ksequence, opt_if_exists, qualified_name, krestart],
    );
    g.production(
        alter_sequence_stmt,
        [
            kalter,
            ksequence,
            opt_if_exists,
            qualified_name,
            krestart,
            kwith,
            signed_number,
        ],
    );
    // PostgreSQL ALTER DEFAULT PRIVILEGES
    g.production(opt_for_roles, []);
    g.production(opt_for_roles, [kfor, krole, id_list]);
    g.production(opt_for_roles, [kfor, kuser, id_list]);
    g.production(opt_in_schemas, []);
    g.production(opt_in_schemas, [kin, kschema, id_list]);
    for obj in [ktables, ksequences, kfunctions, kroutines, ktypes, kschemas] {
        g.production(default_priv_target, [obj]);
    }
    g.production(opt_with_grant_option, []);
    g.production(opt_with_grant_option, [kwith, kgrant, koption]);
    g.production(opt_grant_option_for, []);
    g.production(opt_grant_option_for, [kgrant, koption, kfor]);
    g.production(
        alter_default_privs_stmt,
        [
            kalter,
            kdefault,
            kprivileges,
            opt_for_roles,
            opt_in_schemas,
            kgrant,
            grant_privileges,
            kon,
            default_priv_target,
            kto,
            id_list,
            opt_with_grant_option,
        ],
    );
    g.production(
        alter_default_privs_stmt,
        [
            kalter,
            kdefault,
            kprivileges,
            opt_for_roles,
            opt_in_schemas,
            krevoke,
            opt_grant_option_for,
            grant_privileges,
            kon,
            default_priv_target,
            kfrom,
            id_list,
            opt_cascade_restrict,
        ],
    );
    g.production(
        revoke_stmt,
        [
            krevoke,
            grant_privileges,
            kon,
            grant_target,
            kfrom,
            id_list,
            opt_cascade_restrict,
        ],
    );
    g.production(
        revoke_stmt,
        [
            krevoke,
            grant_privileges,
            kfrom,
            id_list,
            opt_cascade_restrict,
        ],
    );
    g.production(
        create_database_stmt,
        [kcreate, kdatabase, opt_if_not_exists, id],
    );
    g.production(
        create_database_stmt,
        [
            kcreate,
            kdatabase,
            opt_if_not_exists,
            id,
            opt_with,
            db_options,
        ],
    );
    g.production(opt_with, []);
    g.production(opt_with, [kwith]);
    g.production(opt_eq, []);
    g.production(opt_eq, [eq]);
    g.production(db_options, [db_option]);
    g.production(db_options, [db_options, db_option]);
    g.production(db_option, [id, opt_eq, set_value]);
    g.production(db_option, [kdefault, id, opt_eq, set_value]);

    g.production(
        create_schema_stmt,
        [kcreate, kschema, opt_if_not_exists, id],
    );
    g.production(
        create_schema_stmt,
        [kcreate, kschema, opt_if_not_exists, id, kauthorization, id],
    );
    g.production(
        create_schema_stmt,
        [kcreate, kschema, opt_if_not_exists, kauthorization, id],
    );
    g.production(
        drop_schema_stmt,
        [kdrop, kschema, opt_if_exists, id_list, opt_cascade_restrict],
    );
    g.production(opt_cascade_restrict, []);
    g.production(opt_cascade_restrict, [kcascade]);
    g.production(opt_cascade_restrict, [krestrict]);

    g.production(signed_number, [number]);
    g.production(signed_number, [minus, number]);
    g.production(signed_number, [plus, number]);

    g.production(create_role_stmt, [kcreate, krole, id]);
    g.production(
        create_role_stmt,
        [kcreate, krole, id, opt_with, role_options],
    );
    g.production(alter_role_stmt, [kalter, krole, id, krename, kto, id]);
    g.production(alter_role_stmt, [kalter, krole, id, opt_with, role_options]);
    g.production(
        alter_role_stmt,
        [kalter, krole, id, kset, qualified_name, set_op, set_values],
    );
    g.production(alter_role_stmt, [kalter, krole, id, kreset, qualified_name]);
    g.production(alter_role_stmt, [kalter, krole, id, kreset, kall]);
    g.production(
        alter_role_stmt,
        [
            kalter,
            krole,
            kall,
            kset,
            qualified_name,
            set_op,
            set_values,
        ],
    );
    g.production(role_options, [role_option]);
    g.production(role_options, [role_options, role_option]);
    g.production(role_option, [krole_flag]);
    g.production(role_option, [kconnection, klimit, signed_number]);
    g.production(role_option, [kencrypted, kpassword, string]);
    g.production(role_option, [kpassword, string]);
    g.production(role_option, [kpassword, knull]);
    g.production(role_option, [kvalid, kuntil, string]);
    g.production(role_option, [kin, krole, id_list]);
    g.production(role_option, [krole, id_list]);
    g.production(role_option, [kadmin, id_list]);
    g.production(role_option, [ksysid, number]);

    g.production(
        create_type_stmt,
        [
            kcreate,
            ktype,
            qualified_name,
            kas,
            kenum,
            lp,
            opt_string_list,
            rp,
        ],
    );
    g.production(
        create_type_stmt,
        [kcreate, ktype, qualified_name, kas, lp, col_defs, rp],
    );
    g.production(opt_string_list, []);
    g.production(opt_string_list, [string_list]);
    g.production(string_list, [string]);
    g.production(string_list, [string_list, comma, string]);

    g.production(
        create_extension_stmt,
        [kcreate, kextension, opt_if_not_exists, id],
    );
    g.production(
        create_extension_stmt,
        [
            kcreate,
            kextension,
            opt_if_not_exists,
            id,
            opt_with,
            ext_options,
        ],
    );
    g.production(ext_options, [ext_option]);
    g.production(ext_options, [ext_options, ext_option]);
    g.production(ext_option, [kschema, id]);
    g.production(ext_option, [kversion, string]);
    g.production(ext_option, [kversion, id]);
    g.production(ext_option, [kversion, number]);
    g.production(ext_option, [kcascade]);

    g.production(
        create_publication_stmt,
        [kcreate, kpublication, id, opt_with_options],
    );
    g.production(
        create_publication_stmt,
        [
            kcreate,
            kpublication,
            id,
            kfor,
            kall,
            ktables,
            opt_with_options,
        ],
    );
    g.production(
        create_publication_stmt,
        [
            kcreate,
            kpublication,
            id,
            kfor,
            ktable,
            qname_list,
            opt_with_options,
        ],
    );
    g.production(qname_list, [qualified_name]);
    g.production(qname_list, [qname_list, comma, qualified_name]);

    g.production(
        create_function_stmt,
        [
            kcreate,
            kfunction,
            qualified_name,
            lp,
            opt_func_params,
            rp,
            kreturns,
            func_return_type,
            func_attrs,
        ],
    );
    g.production(
        create_function_stmt,
        [
            kcreate,
            kor,
            kreplace,
            kfunction,
            qualified_name,
            lp,
            opt_func_params,
            rp,
            kreturns,
            func_return_type,
            func_attrs,
        ],
    );
    g.production(opt_func_params, []);
    g.production(opt_func_params, [func_params]);
    g.production(func_params, [func_param]);
    g.production(func_params, [func_params, comma, func_param]);
    g.production(
        func_param,
        [opt_param_mode, id, data_type, opt_param_default],
    );
    g.production(func_param, [opt_param_mode, data_type, opt_param_default]);
    g.production(opt_param_mode, []);
    g.production(opt_param_mode, [kin]);
    g.production(opt_param_mode, [kout]);
    g.production(opt_param_mode, [kinout]);
    g.production(opt_param_mode, [kvariadic]);
    g.production(opt_param_default, []);
    g.production(opt_param_default, [kdefault, expr]);
    g.production(opt_param_default, [eq, expr]);
    g.production(func_return_type, [data_type]);
    g.production(func_return_type, [ksetof, data_type]);
    g.production(func_return_type, [ktable, lp, col_defs, rp]);
    g.production(func_attrs, [func_attr]);
    g.production(func_attrs, [func_attrs, func_attr]);
    g.production(func_attr, [klanguage, id]);
    g.production(func_attr, [klanguage, string]);
    g.production(func_attr, [kas, string]);
    g.production(func_attr, [kas, string, comma, string]);
    g.production(func_attr, [kimmutable]);
    g.production(func_attr, [kstable]);
    g.production(func_attr, [kvolatile]);
    g.production(func_attr, [kstrict]);
    g.production(func_attr, [kcalled, kon, knull, kinput]);
    g.production(func_attr, [kreturns, knull, kon, knull, kinput]);
    g.production(func_attr, [ksecurity, kdefiner]);
    g.production(func_attr, [ksecurity, kinvoker]);
    g.production(func_attr, [kparallel, id]);
    g.production(func_attr, [kcost, number]);
    g.production(func_attr, [krows, number]);
    g.production(func_attr, [kleakproof]);
    g.production(func_attr, [knot, kleakproof]);
    g.production(func_attr, [kset, qualified_name, set_op, set_values]);

    g.production(do_stmt, [kdo, string]);
    g.production(do_stmt, [kdo, klanguage, id, string]);
    g.production(do_stmt, [kdo, string, klanguage, id]);

    g.production(set_stmt, [kset, qualified_name, set_op, set_values]);
    g.production(
        set_stmt,
        [kset, ksession, qualified_name, set_op, set_values],
    );
    g.production(set_stmt, [kset, klocal, qualified_name, set_op, set_values]);
    g.production(set_stmt, [kset, ktime, kzone, set_value]);
    g.production(set_stmt, [kset, ksession, ktime, kzone, set_value]);
    g.production(set_stmt, [kset, klocal, ktime, kzone, set_value]);
    g.production(set_op, [kto]);
    g.production(set_op, [eq]);
    g.production(set_values, [set_value]);
    g.production(set_values, [set_values, comma, set_value]);
    g.production(set_value, [id]);
    g.production(set_value, [string]);
    g.production(set_value, [signed_number]);
    g.production(set_value, [ktrue]);
    g.production(set_value, [kfalse]);
    g.production(set_value, [kon]);
    g.production(set_value, [koff]);
    g.production(set_value, [knull]);
    g.production(set_value, [kdefault]);

    g.production(explain_stmt, [kexplain, explain_target]);
    g.production(
        explain_stmt,
        [kexplain, lp, explain_options, rp, explain_target],
    );
    g.production(explain_stmt, [kexplain, kanalyze, explain_target]);
    g.production(explain_stmt, [kexplain, kanalyze, kverbose, explain_target]);
    g.production(explain_stmt, [kexplain, kverbose, explain_target]);
    g.production(explain_options, [explain_option]);
    g.production(explain_options, [explain_options, comma, explain_option]);
    g.production(explain_option, [id]);
    g.production(explain_option, [kanalyze]);
    g.production(explain_option, [kanalyze, set_value]);
    g.production(explain_option, [id, set_value]);
    for target in [
        select_stmt,
        insert_stmt,
        update_stmt,
        delete_stmt,
        create_table_stmt,
        create_index_stmt,
        create_view_stmt,
        do_stmt,
    ] {
        g.production(explain_target, [target]);
    }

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
    g.production(grant_stmt, [kgrant, grant_privileges, kto, id_list]);
    g.production(
        grant_stmt,
        [
            kgrant,
            grant_privileges,
            kto,
            id_list,
            kwith,
            kadmin,
            koption,
        ],
    );
    g.production(
        grant_stmt,
        [kgrant, grant_privileges, kon, grant_target, kto, id_list],
    );
    g.production(
        grant_stmt,
        [
            kgrant,
            grant_privileges,
            kon,
            grant_target,
            kto,
            id_list,
            kwith,
            kgrant,
            koption,
        ],
    );
    g.production(grant_privileges, [grant_privilege]);
    g.production(grant_privileges, [grant_privileges, comma, grant_privilege]);
    g.production(grant_privilege, [kcreate, ktable]);
    g.production(grant_privilege, [kcreate, kview]);
    g.production(grant_privilege, [kall, kprivileges]);
    g.production(grant_privilege, [kall]);
    g.production(grant_privilege, [kselect]);
    g.production(grant_privilege, [kinsert]);
    g.production(grant_privilege, [kupdate]);
    g.production(grant_privilege, [kdelete]);
    g.production(grant_privilege, [kcreate]);
    g.production(grant_privilege, [kreferences]);
    g.production(grant_privilege, [kconnect]);
    g.production(grant_privilege, [grant_priv_words]);
    g.production(grant_priv_words, [id]);
    g.production(grant_priv_words, [grant_priv_words, id]);
    g.production(grant_target, [qname_list]);
    g.production(grant_target, [ktable, qname_list]);
    g.production(grant_target, [kschema, id_list]);
    g.production(grant_target, [kdatabase, id_list]);
    g.production(grant_target, [kfunction, qname_list]);
    g.production(
        grant_target,
        [kfunction, qualified_name, lp, opt_func_params, rp],
    );
    g.production(grant_target, [kall, ktables, kin, kschema, id_list]);
    g.production(grant_target, [kall, ksequences, kin, kschema, id_list]);
    g.production(grant_target, [kall, kfunctions, kin, kschema, id_list]);
    g.production(connect_stmt, [kconnect, id, slash, id, at_sign, id]);
    g.production(exit_stmt, [kexit]);
    g.production(psql_connect_stmt, [kpsql_connect, id]);
    g.production(opt_unique, []);
    g.production(opt_unique, [kunique]);
    g.production(opt_concurrently, []);
    g.production(opt_concurrently, [kconcurrently]);
    g.production(opt_only, []);
    g.production(opt_only, [konly]);
    g.production(opt_index_name, []);
    g.production(opt_index_name, [id]);
    g.production(opt_using, []);
    g.production(opt_using, [kusing, id]);
    g.production(opt_with_options, []);
    g.production(opt_with_options, [kwith, lp, option_list, rp]);
    g.production(option_list, [option_item]);
    g.production(option_list, [option_list, comma, option_item]);
    g.production(option_item, [id]);
    g.production(option_item, [id, eq, set_value]);
    g.production(option_item, [id, set_value]);
    g.production(
        create_index_stmt,
        [
            kcreate,
            opt_unique,
            kindex,
            opt_concurrently,
            opt_if_not_exists,
            opt_index_name,
            kon,
            opt_only,
            qualified_name,
            opt_using,
            lp,
            index_columns,
            rp,
            opt_with_options,
            opt_where,
        ],
    );
    g.production(opt_column_kw, []);
    g.production(opt_column_kw, [kcolumn]);
    g.production(
        alter_table_stmt,
        [
            kalter,
            ktable,
            opt_if_exists,
            opt_only,
            qualified_name,
            alter_actions,
        ],
    );
    g.production(alter_actions, [alter_action]);
    g.production(alter_actions, [alter_actions, comma, alter_action]);
    g.production(
        alter_action,
        [kadd, opt_column_kw, opt_if_not_exists, col_def],
    );
    g.production(alter_action, [kadd, table_constraint]);
    g.production(alter_action, [krename, kto, qualified_name]);
    g.production(alter_action, [krename, opt_column_kw, id, kto, id]);
    g.production(alter_action, [krename, kconstraint, id, kto, id]);
    g.production(
        alter_action,
        [
            kdrop,
            opt_column_kw,
            opt_if_exists,
            id,
            opt_cascade_restrict,
        ],
    );
    g.production(
        alter_action,
        [kdrop, kconstraint, opt_if_exists, id, opt_cascade_restrict],
    );
    g.production(
        alter_action,
        [kalter, opt_column_kw, id, kset, kdata, ktype, data_type],
    );
    g.production(
        alter_action,
        [
            kalter,
            opt_column_kw,
            id,
            kset,
            kdata,
            ktype,
            data_type,
            kusing,
            expr,
        ],
    );
    g.production(alter_action, [kalter, opt_column_kw, id, ktype, data_type]);
    g.production(
        alter_action,
        [kalter, opt_column_kw, id, ktype, data_type, kusing, expr],
    );
    g.production(alter_action, [kalter, opt_column_kw, id, kset, knot, knull]);
    g.production(
        alter_action,
        [kalter, opt_column_kw, id, kdrop, knot, knull],
    );
    g.production(
        alter_action,
        [kalter, opt_column_kw, id, kset, kdefault, expr],
    );
    g.production(alter_action, [kalter, opt_column_kw, id, kdrop, kdefault]);
    g.production(alter_action, [kenable, krow, klevel, ksecurity]);
    g.production(alter_action, [kdisable, krow, klevel, ksecurity]);
    g.production(alter_action, [kowner, kto, id]);
    g.production(alter_action, [kvalidate_kw, kconstraint, id]);
    g.production(alter_action, [kreplica, kidentity, kdefault]);
    g.production(alter_action, [kreplica, kidentity, kfull]);
    g.production(alter_action, [kreplica, kidentity, knothing]);
    g.production(alter_action, [kreplica, kidentity, kusing, kindex, id]);
    g.production(pragma_stmt, [kpragma, id, eq, expr]);
    g.production(pragma_stmt, [kpragma, id, eq, kon]);
    g.production(pragma_stmt, [kpragma, id, eq, koff]);
    g.production(pragma_stmt, [kpragma, id, lp, expr, rp]);
    g.production(pragma_stmt, [kpragma, id, lp, kon, rp]);
    g.production(pragma_stmt, [kpragma, id, lp, koff, rp]);
    g.production(index_columns, [index_item]);
    g.production(index_columns, [index_columns, comma, index_item]);
    g.production(index_item, [expr, opt_dir, opt_nulls]);
    g.production(index_item, [expr, id, opt_dir, opt_nulls]);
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
    for op in [
        eq,
        neq,
        lt,
        lte,
        gt,
        gte,
        klike,
        kilike,
        qmark,
        qmark_pipe,
        qmark_amp,
        at_gt,
        lt_at,
        tilde,
        tilde_star,
        bang_tilde,
        bang_tilde_star,
        amp_amp,
    ] {
        g.production(comp_op, [op]);
    }
    g.production(predicate, [additive, knot, klike, additive]);
    g.production(predicate, [additive, knot, kilike, additive]);
    g.production(predicate, [additive, kis, knull]);
    g.production(predicate, [additive, kis, knot, knull]);
    g.production(predicate, [additive, kis, ktrue]);
    g.production(predicate, [additive, kis, knot, ktrue]);
    g.production(predicate, [additive, kis, kfalse]);
    g.production(predicate, [additive, kis, knot, kfalse]);
    g.production(predicate, [additive, kis, kunknown]);
    g.production(predicate, [additive, kis, knot, kunknown]);
    g.production(row_exprs, [expr, comma, expr_list]);
    g.production(predicate, [lp, row_exprs, rp, kin, subquery_expr]);
    g.production(predicate, [lp, row_exprs, rp, knot, kin, subquery_expr]);
    g.production(predicate, [lp, row_exprs, rp, kin, lp, expr_list, rp]);
    g.production(predicate, [additive, kin, lp, expr_list, rp]);
    g.production(predicate, [additive, kin, subquery_expr]);
    g.production(predicate, [additive, knot, kin, lp, expr_list, rp]);
    g.production(predicate, [additive, knot, kin, subquery_expr]);
    g.production(predicate, [additive, kbetween, additive, kand, additive]);
    g.production(
        predicate,
        [additive, knot, kbetween, additive, kand, additive],
    );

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
    g.production(unary, [json_expr]);
    g.production(unary, [unary_op, unary]);
    for op in [plus, minus, tilde] {
        g.production(unary_op, [op]);
    }
    g.production(json_expr, [primary]);
    g.production(json_expr, [json_expr, json_arrow_op, primary]);
    for op in [arrow, long_arrow, hash_arrow, hash_long_arrow, hash_minus] {
        g.production(json_arrow_op, [op]);
    }

    g.production(primary, [column_ref]);
    g.production(primary, [primary, coloncolon, data_type]);
    g.production(primary, [primary, kcollate, id]);
    g.production(tz_spec, [string]);
    g.production(tz_spec, [column_ref]);
    g.production(tz_spec, [func_call]);
    g.production(tz_spec, [lp, expr, rp]);
    g.production(primary, [primary, kat, ktime, kzone, tz_spec]);
    g.production(primary, [typed_string]);
    g.production(typed_string, [literal_type_name, string]);
    g.production(primary, [number]);
    g.production(primary, [string]);
    g.production(primary, [ktrue]);
    g.production(primary, [kfalse]);
    g.production(primary, [knull]);
    g.production(primary, [func_call]);
    g.production(primary, [window_function]);
    g.production(primary, [exists_expr]);
    g.production(primary, [case_expr]);
    g.production(primary, [cast_expr]);
    g.production(primary, [array_subquery]);
    g.production(array_subquery, [karray, lp, select_stmt, rp]);
    g.production(primary, [array_ctor]);
    g.production(array_ctor, [array_open, rbracket]);
    g.production(array_ctor, [array_open, expr_list, rbracket]);
    g.production(subscript_expr, [primary, int_subscript]);
    g.production(primary, [subscript_expr]);
    g.production(primary, [subquery_expr]);
    g.production(primary, [lp, expr, rp]);

    g.production(column_ref, [id]);
    g.production(column_ref, [id, dot, id]);

    g.production(table_ref, [id, func_args, opt_ordinality, opt_table_alias]);
    g.production(
        table_ref,
        [id, dot, id, func_args, opt_ordinality, opt_table_alias],
    );
    g.production(func_name, [id]);
    g.production(func_name, [id, dot, id]);
    g.production(func_args, [lp, rp]);
    g.production(func_args, [lp, star, rp]);
    g.production(func_args, [lp, expr_list, rp]);
    g.production(func_args, [lp, kdistinct, expr_list, rp]);
    g.production(func_args, [lp, expr_list, korder, kby, order_items, rp]);
    g.production(
        func_args,
        [lp, kdistinct, expr_list, korder, kby, order_items, rp],
    );
    g.production(func_call, [func_name, func_args]);
    g.production(func_call, [ksubstring, lp, expr, kfrom, expr, rp]);
    g.production(
        func_call,
        [ksubstring, lp, expr, kfrom, expr, kfor, expr, rp],
    );
    g.production(trim_spec, [kleading]);
    g.production(trim_spec, [ktrailing]);
    g.production(trim_spec, [kboth]);
    g.production(func_call, [ktrim, lp, expr, kfrom, expr, rp]);
    g.production(func_call, [ktrim, lp, trim_spec, kfrom, expr, rp]);
    g.production(func_call, [ktrim, lp, trim_spec, expr, kfrom, expr, rp]);
    g.production(func_call, [ktrim, lp, expr_list, rp]);
    g.production(func_call, [ksubstring, lp, expr_list, rp]);
    g.production(window_function, [func_call, kover, lp, window_spec, rp]);
    g.production(
        window_spec,
        [opt_window_partition, opt_window_order, opt_window_frame],
    );
    g.production(opt_window_partition, []);
    g.production(opt_window_partition, [kpartition, kby, expr_list]);
    g.production(opt_window_order, []);
    g.production(opt_window_order, [korder, kby, order_items]);
    g.production(opt_window_frame, []);
    g.production(
        opt_window_frame,
        [frame_mode, kbetween, frame_bound, kand, frame_bound],
    );
    g.production(opt_window_frame, [frame_mode, frame_bound]);
    g.production(frame_mode, [krows]);
    g.production(frame_mode, [krange]);
    g.production(frame_mode, [korder_groups]);
    g.production(frame_bound, [kunbounded, kpreceding]);
    g.production(frame_bound, [kunbounded, kfollowing]);
    g.production(frame_bound, [kcurrent, krow]);
    g.production(frame_bound, [expr, kpreceding]);
    g.production(frame_bound, [expr, kfollowing]);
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

fn array_subscript_pattern() -> Regex {
    let ws = Regex::bytes(b" \t\r\n").zero_or_more();
    let digits = Regex::range(b'0', b'9').one_or_more();
    let signed = Regex::sequence([Regex::byte(b'-').optional(), digits]);
    let slice = Regex::choice([
        Regex::sequence([
            signed.clone(),
            ws.clone(),
            Regex::byte(b':'),
            ws.clone(),
            signed.clone(),
        ]),
        Regex::sequence([signed.clone(), ws.clone(), Regex::byte(b':')]),
        Regex::sequence([Regex::byte(b':'), ws.clone(), signed.clone()]),
        Regex::byte(b':'),
    ]);
    Regex::sequence([
        Regex::byte(b'['),
        ws.clone(),
        Regex::choice([signed, slice]),
        ws,
        Regex::byte(b']'),
    ])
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

fn sql_string_literal() -> Regex {
    let single = single_quoted_string();
    let pg_escape = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::byte(b'\''),
        Regex::choice([
            Regex::literal("''"),
            Regex::sequence([Regex::byte(b'\\'), not_bytes(b"")]),
            not_bytes(b"'\\\r\n"),
        ])
        .zero_or_more(),
        Regex::byte(b'\''),
    ]);
    // PostgreSQL §4.1.2.4 empty-tag dollar-quoted string: $$...$$ (exact).
    let empty_dollar = Regex::sequence([
        Regex::literal("$$"),
        Regex::choice([
            not_bytes(b"$"),
            Regex::sequence([Regex::byte(b'$'), not_bytes(b"$")]),
        ])
        .zero_or_more(),
        Regex::literal("$$"),
    ]);
    // PostgreSQL §4.1.2.4 tagged dollar-quoted string: $tag$...$tag$.
    // Pure DFA cannot enforce tag-name equality (no backreferences), so the
    // body stops at the first $[A-Za-z_][A-Za-z0-9_]*$ delimiter.
    let tag_head = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
    ]);
    let tag_tail = Regex::choice([tag_head.clone(), Regex::range(b'0', b'9')]);
    let tag_ident = Regex::sequence([tag_head, tag_tail.zero_or_more()]);
    let dollar_tag = Regex::sequence([Regex::byte(b'$'), tag_ident.clone(), Regex::byte(b'$')]);
    let non_tag_start = not_bytes(b"$abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_");
    let non_tag_cont =
        not_bytes(b"$abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_");
    let dollar_non_close = Regex::sequence([
        Regex::byte(b'$').one_or_more(),
        Regex::choice([non_tag_start, Regex::sequence([tag_ident, non_tag_cont])]),
    ]);
    let tagged_body = Regex::sequence([
        Regex::choice([not_bytes(b"$"), dollar_non_close]).zero_or_more(),
        Regex::byte(b'$').zero_or_more(),
    ]);
    let tagged_dollar = Regex::sequence([dollar_tag.clone(), tagged_body, dollar_tag]);
    Regex::choice([single, pg_escape, empty_dollar, tagged_dollar])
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

    #[test]
    fn wave2_sql_spec_constructs_positive_and_negative() {
        let language = ironoak::Language::from_grammar(tables()).expect("load SQL grammar");
        let mut parser = ironoak::Parser::new(language);

        let valid = [
            // ANSI / PG / MySQL DDL
            "CREATE DATABASE IF NOT EXISTS app_db;",
            "CREATE DATABASE app_db WITH OWNER = postgres ENCODING = 'UTF8';",
            "CREATE SCHEMA IF NOT EXISTS billing AUTHORIZATION app_role;",
            "DROP SCHEMA IF EXISTS billing CASCADE;",
            "CREATE TEMP TABLE scratch (id INT PRIMARY KEY, note TEXT NULL);",
            "CREATE TEMPORARY TABLE IF NOT EXISTS staging (score DOUBLE PRECISION DEFAULT -1.5, payload JSONB);",
            "CREATE ROLE app_user WITH LOGIN NOSUPERUSER NOCREATEDB PASSWORD 'secret' CONNECTION LIMIT 10;",
            "CREATE ROLE reader IN ROLE app_user;",
            "CREATE TYPE status AS ENUM ('pending', 'active', 'closed');",
            "CREATE TYPE empty_enum AS ENUM ();",
            "CREATE EXTENSION IF NOT EXISTS pgcrypto WITH SCHEMA public VERSION '1.3' CASCADE;",
            "CREATE PUBLICATION all_changes FOR ALL TABLES WITH (publish = 'insert, update');",
            "CREATE PUBLICATION pub_users FOR TABLE public.users, public.orders;",
            "CREATE OR REPLACE FUNCTION add_one(x INT DEFAULT 0) RETURNS INT LANGUAGE sql IMMUTABLE AS $$ SELECT x + 1; $$;",
            "CREATE FUNCTION log_event() RETURNS trigger AS $body$ BEGIN RETURN NEW; END; $body$ LANGUAGE plpgsql SECURITY DEFINER;",
            "CREATE INDEX IF NOT EXISTS idx_events_gin ON events USING gin (payload) WITH (fastupdate = off);",
            "CREATE UNIQUE INDEX CONCURRENTLY idx_users_email ON ONLY users USING btree (email) WITH (fillfactor = 90) WHERE email IS NOT NULL;",
            "CREATE INDEX ON items (name);",
            // PostgreSQL §4.1.2.4 dollar-quoted strings & DO blocks
            "SELECT $$, $1, 'it''s' $$ AS txt;",
            "SELECT $$a$$ || $$b$$ AS joined;",
            "DO $$ BEGIN PERFORM 1; END; $$;",
            "DO LANGUAGE plpgsql $pl$ BEGIN PERFORM $1; END; $pl$;",
            "DO $pl$ BEGIN PERFORM 1; END; $pl$ LANGUAGE plpgsql;",
            // Session / DCL / Utility
            "SET search_path TO public, app;",
            "SET SESSION statement_timeout = '30s';",
            "SET LOCAL client_min_messages = warning;",
            "SET TIME ZONE 'UTC';",
            "USE app_db;",
            "GRANT app_role TO alice, bob WITH ADMIN OPTION;",
            "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO app_user, readonly;",
            "GRANT USAGE ON SCHEMA public TO app_user;",
            "GRANT ALL PRIVILEGES ON DATABASE app_db TO admin WITH GRANT OPTION;",
            "ALTER ROLE app_user SET search_path TO public, billing;",
            "ALTER ROLE app_user SET statement_timeout = '5s';",
            "ALTER ROLE app_user RESET ALL;",
            "EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON) SELECT * FROM users WHERE id = 1;",
            "EXPLAIN (COSTS off) INSERT INTO users (id) VALUES (1);",
            // Types & Expressions
            "CREATE TABLE metrics (id INT, val DOUBLE PRECISION, ts TIMESTAMP(6) WITH TIME ZONE, d DATE, body BYTEA, uid UUID);",
            "SELECT text 'abc', date '2025-01-01', interval '1 day', double precision '3.5', jsonb '{}' FROM metrics;",
            "SELECT id AS 'INFO', count(*) AS 'TOTAL', E'line1\\nline2\\'ok' FROM metrics;",
            // Unreserved keywords remain usable as identifiers
            "SELECT role, schema, type, language, version, password, date, time, jsonb FROM users;",
        ];
        for src in valid {
            let tree = parser.parse(src).expect("parse SQL");
            assert!(
                !tree.root().has_error(),
                "expected clean SQL parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Verify dollar-quoted string and typed string literal are distinct nodes & $1 is not dollar-quoted
        let q = "SELECT text 'abc', $$hello$$ AS 'INFO' FROM t WHERE a = $1;";
        let tree = parser.parse(q).expect("parse SQL");
        assert!(tree.root().has_error()); // $1 is intentionally not a dollar-quoted string

        let invalid = [
            "CREATE DATABASE;",
            "CREATE SCHEMA;",
            "CREATE TEMP TABLE t ();",
            "CREATE ROLE app invalid_garbage;",
            "CREATE TYPE bad AS ENUM ('a',);",
            "CREATE TYPE bad AS ENUM (123);",
            "CREATE EXTENSION;",
            "CREATE PUBLICATION p FOR;",
            "CREATE FUNCTION f() RETURNS INT;",
            "CREATE INDEX idx ON t USING ();",
            "SELECT $$unterminated;",
            "SELECT $tag$unterminated;",
            "SELECT $1;",
            "SET search_path TO;",
            "GRANT SELECT ON ALL TABLES IN SCHEMA TO alice;",
            "EXPLAIN EXPLAIN SELECT 1;",
            "SELECT 1 SELECT 2;",
            "SELECT a AS;",
            "SELECT text;",
        ];
        for src in invalid {
            let tree = parser.parse(src).expect("parse SQL");
            assert!(
                tree.root().has_error(),
                "expected SQL syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn wave3_ansi_and_postgres_constructs_positive_and_negative() {
        let language = ironoak::Language::from_grammar(tables()).expect("load SQL grammar");
        let mut parser = ironoak::Parser::new(language);

        let valid = [
            // DDL: DROP, ALTER TABLE, POLICY, TRIGGER, PROCEDURE, PUBLICATION, COMMENT, VACUUM
            "DROP INDEX CONCURRENTLY IF EXISTS idx_users_email CASCADE;",
            "DROP VIEW IF EXISTS active_users;",
            "DROP SEQUENCE IF EXISTS user_id_seq;",
            "DROP TABLE IF EXISTS a, b, c CASCADE;",
            "DROP TYPE IF EXISTS status;",
            "DROP FUNCTION IF EXISTS public.handle_user(text) CASCADE;",
            "DROP PUBLICATION IF EXISTS pub_all;",
            "DROP POLICY IF EXISTS \"read own\" ON public.profiles;",
            "CREATE POLICY \"allow read\" ON public.profiles AS PERMISSIVE FOR SELECT TO public USING (id = 1) WITH CHECK (true);",
            "CREATE TRIGGER on_change AFTER INSERT OR UPDATE OF name ON public.users FOR EACH ROW WHEN (name IS NOT NULL) EXECUTE FUNCTION public.log_change();",
            "CREATE OR REPLACE PROCEDURE app.refresh(day date) LANGUAGE plpgsql AS $$ BEGIN END; $$;",
            "CALL app.refresh('2025-01-01');",
            "ALTER INDEX IF EXISTS old_idx RENAME TO new_idx;",
            "ALTER SEQUENCE IF EXISTS user_id_seq RESTART WITH 101;",
            "ALTER FUNCTION public.handle_user() OWNER TO postgres;",
            "ALTER PUBLICATION pub_all ADD TABLE public.users, public.orders;",
            "ALTER TABLE IF EXISTS ONLY public.users ADD COLUMN IF NOT EXISTS config jsonb NOT NULL DEFAULT '{}', DROP CONSTRAINT IF EXISTS old_chk;",
            "ALTER TABLE users ADD city varchar(100);",
            "ALTER TABLE users ALTER COLUMN level SET NOT NULL;",
            "ALTER TABLE users ALTER COLUMN level DROP NOT NULL;",
            "ALTER TABLE users ALTER COLUMN value TYPE jsonb USING value::jsonb;",
            "ALTER TABLE users ALTER COLUMN tag SET DEFAULT 'none';",
            "ALTER TABLE users ALTER COLUMN tag DROP DEFAULT;",
            "ALTER TABLE users ENABLE ROW LEVEL SECURITY;",
            "ALTER TABLE users DISABLE ROW LEVEL SECURITY;",
            "ALTER TABLE users OWNER TO app_role;",
            "ALTER TABLE users REPLICA IDENTITY FULL;",
            "ALTER TABLE users VALIDATE CONSTRAINT users_fk;",
            "ALTER TABLE users ADD CONSTRAINT users_pkey PRIMARY KEY USING INDEX users_pkey;",
            "ALTER TABLE users ADD CONSTRAINT users_fk FOREIGN KEY (org_id) REFERENCES orgs(id) ON DELETE CASCADE NOT VALID;",
            "CREATE TABLE events (id int, created_at timestamptz) PARTITION BY RANGE (created_at);",
            "CREATE TABLE events_2025 PARTITION OF events FOR VALUES FROM ('2025-01-01') TO ('2026-01-01');",
            "CREATE TABLE shards_0 PARTITION OF shards FOR VALUES WITH (modulus 2, remainder 0);",
            "CREATE TEMP TABLE tmp_ids ON COMMIT DROP AS SELECT id FROM users;",
            "CREATE INDEX idx_meta_engine ON instance ((metadata->>'engine'));",
            "CREATE INDEX idx_bindings ON saved_query USING gin (bindings jsonb_path_ops);",
            "CREATE INDEX idx_hist ON history (user_id, created_at DESC NULLS LAST);",
            "COMMENT ON TABLE public.users IS 'Application users.';",
            "COMMENT ON COLUMN public.users.email IS NULL;",
            "VACUUM ANALYZE public.users, public.orders;",
            "GRANT ALL ON FUNCTION public.handle_user() TO anon;",
            "REVOKE EXECUTE ON FUNCTION public.handle_user() FROM public;",
            "CREATE TABLE t (id uuid REFERENCES auth.users NOT NULL PRIMARY KEY, tags text[], status text NOT NULL CONSTRAINT t_status_chk CHECK (status IN ('a', 'b')));",
            // DML & Query constructs
            "WITH RECURSIVE src AS MATERIALIZED (SELECT 1 AS n) INSERT INTO nums (n) SELECT n FROM src ON CONFLICT (n) DO NOTHING RETURNING n;",
            "WITH src AS NOT MATERIALIZED (SELECT id FROM old) UPDATE target AS t SET active = true FROM src WHERE t.id = src.id RETURNING t.id;",
            "WITH src AS (SELECT id FROM old) DELETE FROM target AS t USING src WHERE t.id = src.id;",
            "INSERT INTO items (name) OVERRIDING SYSTEM VALUE VALUES ('a') ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name WHERE items.active IS TRUE;",
            "SELECT DISTINCT ON (a->>'id') a, b FROM t1, LATERAL jsonb_array_elements(t1.items) WITH ORDINALITY AS e(val, ord) CROSS JOIN t2 LEFT JOIN t3 USING (id) FULL OUTER JOIN t4 ON t3.id = t4.id;",
            "SELECT * FROM jsonb_to_recordset(p) AS x(kind text, lvl text);",
            "SELECT jsonb_agg(DISTINCT p ORDER BY p), sum(x) OVER (ORDER BY ord ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t;",
            "SELECT ARRAY(SELECT id FROM t WHERE active IS NOT FALSE AND flag IS UNKNOWN);",
            "SELECT SUBSTRING(s FROM '^[0-9]+' FOR 3), TRIM(TRAILING '/' FROM path) FROM t;",
            "SELECT created_at AT TIME ZONE 'UTC', 'OFFLINE'::public.user_status FROM t WHERE (a, b) IN (SELECT x, y FROM u);",
            // JSON / Regex / Predicate operators
            "SELECT (payload->'a'->>'b')::boolean, payload#>'{x,y}', payload#>>'{x,y}', payload#-'{x,y}' FROM t WHERE payload ? 'k' AND payload ?| '{a,b}' AND payload ?& '{a,b}' AND payload @> '{}' AND '{}' <@ payload;",
            "SELECT id FROM t WHERE name ~ '^[a-z]+$' AND name ~* 'foo' AND name !~ 'bar' AND name !~* 'baz' AND name ILIKE '%x%' AND name NOT LIKE 'tmp%' AND score NOT BETWEEN 1 AND 5;",
            "SELECT release, key, database, identity FROM release;",
            // Valid ANSI/PG column-level named constraint without preceding comma.
            "CREATE TABLE t (a int\nCONSTRAINT c CHECK (a > 0));",
        ];
        for src in valid {
            let tree = parser.parse(src).expect("parse SQL");
            assert!(
                !tree.root().has_error(),
                "expected clean SQL parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Verify JSON arrow binds tighter than `-` / `||` and comparison operators.
        let prec_sql = "SELECT payload->'a' - 'b' || 'c' FROM t WHERE payload->>'x' = 'y' AND 1 + ~(~2 * 3) > 0;";
        let tree = parser.parse(prec_sql).expect("parse SQL precedence");
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        let json_spans: Vec<_> = tree
            .query_kind("json_access_expression")
            .map(|n| std::str::from_utf8(n.text()).unwrap())
            .collect();
        assert!(
            json_spans.contains(&"payload->'a'") && json_spans.contains(&"payload->>'x'"),
            "unexpected json_access_expression spans: {json_spans:?}"
        );

        let invalid = [
            "CREATE TABLE t (a int b int);",
            "CREATE TABLE t (a int, CONSTRAINT c);",
            "DROP INDEX;",
            "DROP POLICY ON t;",
            "CREATE POLICY p ON t FOR;",
            "CREATE TRIGGER tr BEFORE ON t EXECUTE FUNCTION f();",
            "ALTER TABLE t ADD CONSTRAINT c PRIMARY KEY USING;",
            "ALTER TABLE t REPLICA IDENTITY;",
            "COMMENT ON TABLE t 'missing is';",
            "SELECT a-> FROM t;",
            "SELECT a ? ? b FROM t;",
            "SELECT a ~ FROM t;",
            "SELECT a FROM t WHERE a IS;",
            "SELECT DISTINCT ON () a FROM t;",
            "SELECT x FROM t OVER (ROWS BETWEEN);",
            "SELECT SUBSTRING(s FROM) FROM t;",
            "SELECT TRIM(LEADING FROM) FROM t;",
            "SELECT (a, b) IN FROM t;",
            "SELECT a AT TIME ZONE FROM t;",
            "ALTER TABLE t DROP CONSTRAINT;",
            "CREATE TABLE p PARTITION OF parent FOR VALUES;",
        ];
        for src in invalid {
            let tree = parser.parse(src).expect("parse SQL");
            assert!(
                tree.root().has_error(),
                "expected SQL syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn smart_postgres_array_subscript_default_privileges_and_engine_options() {
        let language = ironoak::Language::from_grammar(tables()).expect("load SQL grammar");
        let mut parser = ironoak::Parser::new(language);

        let valid = [
            // ALTER DEFAULT PRIVILEGES (PostgreSQL)
            "ALTER DEFAULT PRIVILEGES FOR ROLE \"postgres\" IN SCHEMA \"public\" GRANT ALL ON SEQUENCES TO \"postgres\";",
            "ALTER DEFAULT PRIVILEGES FOR ROLE postgres IN SCHEMA public GRANT ALL ON FUNCTIONS TO anon, authenticated;",
            "ALTER DEFAULT PRIVILEGES FOR USER app IN SCHEMA billing, core GRANT SELECT, INSERT ON TABLES TO reader WITH GRANT OPTION;",
            "ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE ON TYPES TO app_role;",
            "ALTER DEFAULT PRIVILEGES GRANT EXECUTE ON ROUTINES TO app_role;",
            "ALTER DEFAULT PRIVILEGES GRANT USAGE, CREATE ON SCHEMAS TO app_role;",
            "ALTER DEFAULT PRIVILEGES FOR ROLE postgres IN SCHEMA public REVOKE GRANT OPTION FOR ALL ON TABLES FROM anon CASCADE;",
            "ALTER DEFAULT PRIVILEGES REVOKE SELECT ON TABLES FROM public RESTRICT;",
            // ARRAY[...] constructors & && overlap operator
            "SELECT ARRAY['a', 'b', 'c'], array ['x', 'y'], ARRAY[]::text[] FROM t;",
            "SELECT ARRAY[p], ARRAY['bytebase'] || CASE WHEN ok THEN ARRAY['x' || y] ELSE ARRAY[] END FROM t;",
            "SELECT ds - ARRAY['useSsl', 'ca'] FROM t WHERE activity_list && ARRAY['a', 'b'];",
            "SELECT ARRAY[ARRAY['nested'], ARRAY['ok']] FROM t;",
            "SELECT ARRAY(SELECT id FROM t WHERE active IS TRUE);",
            "CREATE POLICY p ON storage.objects FOR SELECT USING (bucket_id = 'avatars' AND allow_any(array['a', 'b']));",
            // Subscripts & slices
            "SELECT (regexp_match(c.payload->>'sheet', '/sheets/(\\d+)$'))[1]::int FROM c;",
            "SELECT (ARRAY_AGG(spec_id ORDER BY spec_index))[1], arr[1][2], arr[-1], arr[1:3], arr[:3], arr[1:], arr[:] FROM t;",
            "SELECT ARRAY['a', 'b'][1] FROM t;",
            // SQL Server bracket identifiers remain completely intact
            "SELECT [odd name] FROM [table name];",
            "SELECT a [odd name] FROM [table name];",
            "CREATE TABLE [PlaylistTrack] ([PlaylistId] INTEGER NOT NULL, CONSTRAINT [PK_PlaylistTrack] PRIMARY KEY ([PlaylistId]));",
            "CREATE INDEX [IFK_AlbumArtistId] ON [Album] ([ArtistId]);",
            // MySQL / ClickHouse ENGINE table option
            "CREATE TABLE test_1 (Date Date) Engine=Memory;",
            "CREATE TABLE test_2 (id INT) ENGINE = InnoDB;",
            // ANALYZE & RESET (PostgreSQL / SQLite)
            "ANALYZE;",
            "ANALYZE public.users, orders;",
            "ANALYZE VERBOSE public.users;",
            "RESET ALL;",
            "RESET search_path;",
            // Unreserved new keywords remain valid as identifiers
            "SELECT routines, types, schemas, engine FROM t;",
        ];
        for src in valid {
            let tree = parser.parse(src).expect("parse SQL");
            assert!(
                !tree.root().has_error(),
                "expected clean SQL parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Verify distinct CST nodes and precedence: subscript binds tighter than `::` and `+`,
        // and `array_constructor` is produced for ARRAY[...] while `array_subquery_expression`
        // is preserved for ARRAY(SELECT ...).
        let prec_sql = "SELECT (regexp_match(x, 'y'))[1]::int, arr[1] + 2, ARRAY['a', 'b'], ARRAY(SELECT 1) FROM t;";
        let tree = parser.parse(prec_sql).expect("parse SQL precedence");
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        let subs: Vec<_> = tree
            .query_kind("subscript_expression")
            .map(|n| std::str::from_utf8(n.text()).unwrap())
            .collect();
        assert!(
            subs.contains(&"(regexp_match(x, 'y'))[1]") && subs.contains(&"arr[1]"),
            "unexpected subscript_expression spans: {subs:?}"
        );
        assert_eq!(tree.query_kind("array_constructor").count(), 1);
        assert_eq!(tree.query_kind("array_subquery_expression").count(), 1);

        let invalid = [
            "ALTER DEFAULT PRIVILEGES;",
            "ALTER DEFAULT PRIVILEGES FOR ROLE r IN SCHEMA s GRANT SELECT ON TABLES;",
            "ALTER DEFAULT PRIVILEGES GRANT SELECT ON INVALID_OBJ TO r;",
            "ALTER DEFAULT PRIVILEGES REVOKE SELECT ON TABLES TO r;",
            "SELECT ARRAY['a',] FROM t;",
            "SELECT ARRAY[1, 2 FROM t;",
            "SELECT ARRAY] FROM t;",
            "SELECT [1] FROM t;",
            "SELECT a && FROM t;",
            "SELECT a && && b FROM t;",
            "CREATE TABLE t (id INT) ENGINE =;",
            "RESET;",
            "ANALYZE public.users,;",
        ];
        for src in invalid {
            let tree = parser.parse(src).expect("parse SQL");
            assert!(
                tree.root().has_error(),
                "expected SQL syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }
}
