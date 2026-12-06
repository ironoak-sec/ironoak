/* AArch64-parity x86_64 parser runtime (macOS, Linux, Windows).
 * No allocator, callbacks, or non-assembly parser fallback.
 * Baseline x86-64 SSE2 only; uses only xmm0..xmm5 (volatile on SysV and Win64). */
.intel_syntax noprefix

#ifdef __APPLE__
#define ENTRY(name) _##name
#else
#define ENTRY(name) name
#endif

/* Fixed frame offsets relative to rbp.
 * Callee-saved rbx, r12..r15 occupy [rbp - 40 .. rbp - 1].
 * Hot slots live in disp8 [-128 .. -44] for compact encoding. */
#define F_NODE_COUNT         -44
#define F_SRC_POS            -48
#define F_TOK_IDX            -52
#define F_SOURCE_LEN         -56
#define F_RUNTIME_FLAGS      -60
#define F_TOK_SYM            -64
#define F_TOK_START          -68
#define F_TOK_END            -72
#define F_CLASSIFIED_SYM     -76
#define F_TERMINAL_COUNT     -80
#define F_NONTERM_COUNT      -84
#define F_PARSE_ACTIONS      -96
#define F_SYMBOL_FLAGS       -104
#define F_NEXT_CAPTURE_TOK   -108
#define F_REDUCE_PROD        -112
#define F_SHIFT_SCOPE        -116
#define F_MODE_COUNT         -120
#define F_MODE_FRAME_IDX     -124
#define F_DYN_LOOKAHEAD_HI   -128

#define F_CLASSIFIER_COUNT   -132
#define F_CLASSIFIER_0       -136
#define F_CP_COUNT           -140
#define F_UNDO_COUNT         -144
#define F_HASH_TABLE_PTR     -152
#define F_CP_BASE_PTR        -160
#define F_UNDO_BASE_PTR      -168
#define F_CACHED_PRODS       -176
#define F_CACHED_GOTOS       -184
#define F_CACHED_REDUCE_ACT  -192
#define F_CACHED_SCOPE_ACT   -200
#define F_CACHED_CONFLICT    -208
#define F_NAMES_PTR          -216
#define F_AMBIG_PTR          -224
#define F_RESUME_PTR         -232
#define F_LEX_START          -236
#define F_LEX_LOOKAHEAD      -240
#define F_LEX_PREV_STATE     -244
#define F_LAYOUT_NL          -248
#define F_LAYOUT_INDENT      -252
#define F_LAYOUT_DEDENT      -256
#define F_LAYOUT_DEPTH       -260
#define F_LAYOUT_BRACKETS    -264
#define F_LAYOUT_LINE_START  -268
#define F_LAYOUT_PENDING     -272
#define F_LAYOUT_AT_LINE     -276
#define F_LAYOUT_TOK_SYM     -280
#define F_LAYOUT_TOK_START   -284
#define F_LAYOUT_TOK_END     -288
#define F_ACTION_IDX         -296
#define F_SCRATCH0           -304
#define F_SCRATCH1           -312
#define F_SCRATCH2           -320
#define F_CP_HEAD            -324
#define F_UNDO_HWM           -328
#define F_FAST_TABLES_PTR    -336
#define F_ACT_META           -344
#define F_ACT_COMB           -352
#define F_GOTO_META          -360
#define F_GOTO_COMB          -368
#define F_FAST_PRODS         -376
#define F_LEX_TRANS16        -384
#define F_LEX_ACCEPT_LOOP    -392
#define F_LEX_MODE_ROW       -400
#define F_LEX_START_STATE    -404
#define F_LEX_DELIM_STATE    -408
#define F_LEX_BYTES_ACC      -412
#define F_LEX_CACHED_MODE    -416

/* Fixed arrays (grow upward from base offset; F_LAYOUT_INDENTS is 16B aligned). */
#define F_LAYOUT_INDENTS     -672   /* 64 * 4 = 256B [-672 .. -417] */
#define F_MODE_BODY_STARTS   -928   /* 64 * 4 = 256B [-928 .. -673] */
#define F_MODE_FRAMES        -2464  /* 64 * 24 = 1536B [-2464 .. -929] */
#define F_FRAME_SUB          2440   /* rbp - 40 - 2440 = rbp - 2480 (16B aligned) */

.text
.p2align 4

/* =========================================================================
 * Public Entry Points (SysV AMD64 direct; Win64 thin argument-mapping thunks)
 * ========================================================================= */

.globl ENTRY(ironoak_parse)
ENTRY(ironoak_parse):
#ifdef _WIN32
    push rdi
    push rsi
    sub rsp, 8
    mov rdi, rcx
    call .Lsysv_parse
    add rsp, 8
    pop rsi
    pop rdi
    ret
.Lsysv_parse:
#endif
    xor esi, esi
    xor r8d, r8d
    xor ecx, ecx
    jmp .Lparse_entry

.p2align 4
.globl ENTRY(ironoak_parse_modes)
ENTRY(ironoak_parse_modes):
#ifdef _WIN32
    push rdi
    push rsi
    sub rsp, 8
    mov rdi, rcx
    call .Lsysv_parse_modes
    add rsp, 8
    pop rsi
    pop rdi
    ret
.Lsysv_parse_modes:
#endif
    xor esi, esi
    xor r8d, r8d
    mov ecx, 1
    jmp .Lparse_entry

.p2align 4
.globl ENTRY(ironoak_parse_context)
ENTRY(ironoak_parse_context):
#ifdef _WIN32
    push rdi
    push rsi
    sub rsp, 8
    mov rdi, rcx
    mov rsi, rdx
    call .Lsysv_parse_context
    add rsp, 8
    pop rsi
    pop rdi
    ret
.Lsysv_parse_context:
#endif
    xor r8d, r8d
    mov ecx, 2
    jmp .Lparse_entry

.p2align 4
.globl ENTRY(ironoak_parse_with_resume)
ENTRY(ironoak_parse_with_resume):
#ifdef _WIN32
    push rdi
    push rsi
    sub rsp, 8
    mov rdi, rcx
    mov rsi, rdx
    mov rdx, r8
    mov ecx, r9d
    mov r8, [rsp + 64]              /* 5th Win64 arg: 40 + 24 saved bytes */
    call .Lsysv_parse_with_resume
    add rsp, 8
    pop rsi
    pop rdi
    ret
.Lsysv_parse_with_resume:
#endif
    cmp ecx, 4
    ja .Linvalid_mode_kind
    cmp ecx, 3
    jae .Lambiguity_entry
    jmp .Lparse_entry
.Linvalid_mode_kind:
    test rdi, rdi
    jz .Lnull_argument
    mov dword ptr [rdi + 80], 2
    mov eax, 2
    ret

.p2align 4
.globl ENTRY(ironoak_parse_ambiguous)
ENTRY(ironoak_parse_ambiguous):
#ifdef _WIN32
    push rdi
    push rsi
    sub rsp, 8
    mov rdi, rcx
    mov rsi, rdx
    mov rdx, r8
    call .Lsysv_parse_ambiguous
    add rsp, 8
    pop rsi
    pop rdi
    ret
.Lsysv_parse_ambiguous:
#endif
    mov ecx, 3
    xor r8d, r8d

/* SysV args: rdi=ctx, rsi=names, rdx=ambig, r8=resume */
.Lambiguity_entry:
    test rdi, rdi
    jz .Lnull_argument
    test rdx, rdx
    jz .Lambiguity_null_ambig
    push rbp
    mov rbp, rsp
    push rbx
    push r12
    sub rsp, 48                     /* 3 pushes (24B) + 48B = 72B -> 16B aligned */
    /* Local slots: [rbp-24]=ctx, [rbp-32]=names, [rbp-40]=ambig, [rbp-48]=resume,
       [rbp-52]=full_restarts (u32), [rbp-56]=max_full_restarts (u32) */
    mov [rbp - 24], rdi
    mov [rbp - 32], rsi
    mov [rbp - 40], rdx
    mov [rbp - 48], r8
    mov dword ptr [rbp - 52], 0
    xor eax, eax
    test r8, r8
    jz .Lambiguity_store_max_restarts
    mov eax, [r8 + 52]              /* resume.reserved0 high 32 bits = max_full_restarts */
.Lambiguity_store_max_restarts:
    mov [rbp - 56], eax

    mov eax, [rdx + 8]              /* decision_capacity */
    test eax, eax
    jz .Lambiguity_state_valid
    cmp qword ptr [rdx], 0          /* decisions ptr */
    jz .Lambiguity_bad_argument
.Lambiguity_state_valid:
    cmp dword ptr [rdx + 20], 0     /* attempt_capacity */
    jz .Lambiguity_outer_capacity
    test r8, r8
    jz .Lambiguity_reset_fresh
    cmp dword ptr [r8 + 32], 0      /* resume.resume_active */
    jz .Lambiguity_reset_fresh
    cmp ecx, 4
    je .Lambiguity_bad_argument
    jmp .Lambiguity_attempt_resumed
.Lambiguity_reset_fresh:
    mov dword ptr [rdx + 12], 0     /* decision_count */
    mov dword ptr [rdx + 16], 0     /* active_depth */
    mov dword ptr [rdx + 24], 0     /* attempts */
    xor eax, eax
    cmp ecx, 4
    sete al
    mov [rdx + 28], eax             /* reserved = (mode_kind == 4) */
.Lambiguity_attempt:
    mov rbx, [rbp - 24]             /* ctx */
    mov r12, [rbp - 40]             /* ambig */
    mov eax, [r12 + 24]             /* attempts */
    cmp eax, [r12 + 20]             /* attempt_capacity */
    jae .Lambiguity_outer_capacity
    inc eax
    mov [r12 + 24], eax
    mov dword ptr [rbx + 68], 0     /* token_count = 0 */
    mov dword ptr [rbx + 88], 0     /* reused_tokens = 0 */
    jmp .Lambiguity_dispatch
.Lambiguity_attempt_resumed:
    mov rbx, [rbp - 24]
    mov r12, [rbp - 40]
    mov eax, [r12 + 16]             /* active_depth */
    mov ecx, [r12 + 12]             /* decision_count */
    cmp eax, ecx
    ja .Lambiguity_bad_argument
    cmp ecx, [r12 + 8]              /* decision_capacity */
    ja .Lambiguity_bad_argument
    mov eax, [r12 + 24]
    cmp eax, [r12 + 20]
    jae .Lambiguity_outer_capacity
    inc eax
    mov [r12 + 24], eax
    mov dword ptr [r12 + 28], 0     /* reserved = 0 for resumed ambiguity search */
.Lambiguity_dispatch:
    mov rdi, [rbp - 24]
    mov rsi, [rbp - 32]
    mov rdx, [rbp - 40]
    mov r8,  [rbp - 48]
    mov ecx, 3
    mov rax, [rdi]                  /* grammar */
    test rax, rax
    jz .Lambiguity_parse_attempt
    cmp dword ptr [rax], 5          /* abi_version == 5 */
    jne .Lambiguity_parse_attempt
    mov ecx, 4
.Lambiguity_parse_attempt:
    call .Lparse_entry
    cmp eax, 11
    jne .Lambiguity_return
    mov eax, [rbp - 56]             /* max_full_restarts */
    test eax, eax
    jz .Lambiguity_do_backtrack
    mov ecx, [rbp - 52]             /* full_restarts */
    inc ecx
    mov [rbp - 52], ecx
    cmp ecx, eax
    ja .Lambiguity_outer_capacity
.Lambiguity_do_backtrack:
    mov r12, [rbp - 40]             /* ambig */
    mov ecx, [r12 + 16]             /* active_depth */
    mov [r12 + 12], ecx             /* decision_count = active_depth */
    test ecx, ecx
    jz .Lambiguity_fallback
    dec ecx
.Lambiguity_backtrack:
    mov rax, [r12]                  /* decisions */
    lea r10, [rax + rcx*8]
    mov r8d, [r10]                  /* conflict_index */
    mov r9d, [r10 + 4]              /* choice_index */
    mov r11, [rbx]                  /* grammar */
    cmp r8d, [r11 + 144]            /* conflict_count */
    jae .Lbad_table_outer
    mov rax, [r11 + 160]            /* conflicts */
    shl r8, 4
    mov edx, [rax + r8 + 12]        /* choice_count */
    lea eax, [r9d + 1]
    cmp eax, edx
    jb .Lambiguity_try_next
    test ecx, ecx
    jz .Lambiguity_fallback
    dec ecx
    jmp .Lambiguity_backtrack
.Lambiguity_try_next:
    mov [r10 + 4], eax
    inc ecx
    mov [r12 + 12], ecx
    mov dword ptr [r12 + 16], 0
    jmp .Lambiguity_attempt
.Lambiguity_fallback:
    mov dword ptr [r12 + 12], 0
    mov dword ptr [r12 + 16], 0
    mov dword ptr [r12 + 28], 1
    jmp .Lambiguity_attempt
.Lambiguity_return:
    lea rsp, [rbp - 16]
    pop r12
    pop rbx
    pop rbp
    ret
.Lambiguity_bad_argument:
    mov eax, 2
    mov rcx, [rbp - 24]
    test rcx, rcx
    jz .Lambiguity_return
    mov [rcx + 80], eax
    jmp .Lambiguity_return
.Lambiguity_outer_capacity:
    mov eax, 10
    mov rcx, [rbp - 24]
    test rcx, rcx
    jz .Lambiguity_return
    mov [rcx + 80], eax
    jmp .Lambiguity_return
.Lbad_table_outer:
    mov eax, 6
    mov rcx, [rbp - 24]
    test rcx, rcx
    jz .Lambiguity_return
    mov [rcx + 80], eax
    jmp .Lambiguity_return
.Lambiguity_null_ambig:
    mov dword ptr [rdi + 80], 2
    mov eax, 2
    ret

/* =========================================================================
 * Core Parser Entry
 * SysV args: rdi=ctx, rsi=names, rdx=ambig, ecx=mode_kind (0..4), r8=resume
 * Permanent regs:
 *   rbp = frame base
 *   rbx = ctx
 *   r12 = grammar
 *   r13 = nodes
 *   r14 = stack
 *   r15d = stack_len
 * ========================================================================= */
.p2align 4
.Lparse_entry:
    test rdi, rdi
    jz .Lnull_argument
    push rbp
    mov rbp, rsp
    push rbx
    push r12
    push r13
    push r14
    push r15
    sub rsp, F_FRAME_SUB
    test [rsp], eax                 /* probe frame stack page */

    mov rbx, rdi                    /* ctx */
    mov [rbp + F_NAMES_PTR], rsi
    mov qword ptr [rbp + F_AMBIG_PTR], 0
    mov [rbp + F_RESUME_PTR], r8
    cmp ecx, 3
    jb .Lnot_ambiguous_entry
    mov [rbp + F_AMBIG_PTR], rdx
.Lnot_ambiguous_entry:
    mov [rbp + F_MODE_COUNT], ecx   /* temporarily holds mode_kind (0..4) */

    mov dword ptr [rbp + F_NODE_COUNT], 0
    xor r15d, r15d                  /* stack_len = 0 */
    mov dword ptr [rbp + F_CLASSIFIER_COUNT], 0
    mov dword ptr [rbp + F_CLASSIFIER_0], 0
    mov dword ptr [rbp + F_RUNTIME_FLAGS], 0
    mov dword ptr [rbp + F_CP_COUNT], 0
    mov dword ptr [rbp + F_UNDO_COUNT], 0
    mov dword ptr [rbp + F_CP_HEAD], 0
    mov dword ptr [rbp + F_UNDO_HWM], 0
    mov qword ptr [rbp + F_FAST_TABLES_PTR], 0
    mov qword ptr [rbp + F_HASH_TABLE_PTR], 0
    mov qword ptr [rbp + F_CP_BASE_PTR], 0
    mov qword ptr [rbp + F_UNDO_BASE_PTR], 0
    mov qword ptr [rbp + F_CACHED_PRODS], 0
    mov qword ptr [rbp + F_CACHED_GOTOS], 0
    mov qword ptr [rbp + F_CACHED_REDUCE_ACT], 0
    mov qword ptr [rbp + F_CACHED_SCOPE_ACT], 0
    mov qword ptr [rbp + F_CACHED_CONFLICT], 0

    mov dword ptr [rbx + 36], 0     /* node_count */
    mov dword ptr [rbx + 52], 0     /* stack_len */
    mov dword ptr [rbx + 76], 0     /* error_count */
    mov dword ptr [rbx + 80], 0     /* status */
    mov dword ptr [rbx + 84], 0     /* lexed_bytes */
    mov dword ptr [rbx + 88], 0     /* reused_tokens */
    mov dword ptr [rbx + 72], -1    /* root = NONE */
    mov dword ptr [rbx + 92], -1    /* last_error_byte = NONE */

    mov r12, [rbx]                  /* grammar */
    test r12, r12
    jz .Lbad_argument
    mov eax, [r12]                  /* abi_version */
    mov edx, [rbp + F_MODE_COUNT]
    inc edx
    cmp eax, edx
    jne .Lbad_abi

    mov eax, [r12 + 4]              /* symbol_count */
    mov ecx, [r12 + 8]              /* terminal_count */
    mov edx, [r12 + 12]             /* nonterminal_count */
    cmp ecx, 2
    jb .Lbad_table
    mov esi, ecx
    add esi, edx
    jc .Lbad_table
    cmp eax, esi
    jne .Lbad_table
    test edx, edx
    jz .Lbad_table
    mov esi, [r12 + 28]             /* start_symbol */
    cmp esi, ecx
    jb .Lbad_table
    cmp esi, eax
    jae .Lbad_table
    cmp dword ptr [r12 + 16], 0     /* state_count */
    jz .Lbad_table
    cmp dword ptr [r12 + 24], 0     /* lexer_state_count */
    jz .Lbad_table
    mov [rbp + F_TERMINAL_COUNT], ecx
    mov [rbp + F_NONTERM_COUNT], edx

    mov eax, 32
.Lcheck_tables:
    cmp qword ptr [r12 + rax], 0
    jz .Lbad_table
    add eax, 8
    cmp eax, 80
    jb .Lcheck_tables

    mov rax, [r12 + 64]             /* productions */
    mov [rbp + F_CACHED_PRODS], rax
    mov rax, [r12 + 56]             /* parse_gotos */
    mov [rbp + F_CACHED_GOTOS], rax

    mov eax, [rbp + F_MODE_COUNT]   /* mode_kind */
    test eax, eax
    jz .Lmodes_initialized
    mov ecx, [r12 + 88]             /* grammar.mode_count */
    test ecx, ecx
    jnz .Lmode_count_present
    sub eax, 2
    cmp eax, 2
    ja .Lbad_table
    cmp dword ptr [r12 + 92], 0     /* reserved */
    jnz .Lbad_table
    mov dword ptr [rbp + F_MODE_COUNT], 0
    jmp .Lmodes_initialized
.Lmode_count_present:
    cmp ecx, 256
    ja .Lbad_table
    mov [rbp + F_MODE_COUNT], ecx
    cmp dword ptr [r12 + 92], 0
    jnz .Lbad_table
    cmp qword ptr [r12 + 96], 0     /* mode_start_states */
    jz .Lbad_table
    cmp qword ptr [r12 + 104], 0    /* mode_actions */
    jz .Lbad_table
    mov dword ptr [rbp + F_MODE_FRAME_IDX], 0
    mov qword ptr [rbp + F_MODE_FRAMES], 0
    mov qword ptr [rbp + F_MODE_FRAMES + 8], 0
    mov qword ptr [rbp + F_MODE_FRAMES + 16], 0
.Lmodes_initialized:
    mov rax, [rbx + 8]              /* source */
    mov rcx, [rbx + 16]             /* source_len */
    mov rdx, rcx
    shr rdx, 32
    test rdx, rdx
    jnz .Lbad_argument
    mov [rbp + F_SOURCE_LEN], ecx
    test rcx, rcx
    jz .Lsource_valid
    test rax, rax
    jz .Lbad_argument
.Lsource_valid:
    mov r13, [rbx + 24]             /* nodes */
    mov r14, [rbx + 40]             /* stack */
    mov rax, [rbx + 56]             /* tokens */
    test r13, r13
    jz .Lbad_argument
    test r14, r14
    jz .Lbad_argument
    test rax, rax
    jz .Lbad_argument
    cmp dword ptr [rbx + 32], 0     /* node_capacity */
    jz .Lnodes_full
    cmp dword ptr [rbx + 48], 0     /* stack_capacity */
    jz .Lstack_full
    mov eax, [rbx + 68]             /* token_count */
    cmp eax, [rbx + 64]             /* token_capacity */
    ja .Lbad_argument

    cmp dword ptr [r12], 3          /* abi_version < 3 */
    jb .Lnames_initialized

.Lcontext_metadata:
    mov rsi, [rbp + F_NAMES_PTR]
    test rsi, rsi
    jz .Lbad_argument
    cmp dword ptr [r12 + 116], 0    /* reserved */
    jnz .Lbad_table
    cmp dword ptr [r12 + 112], 0    /* classifier_count */
    jz .Lname_classifiers_valid
    cmp qword ptr [r12 + 120], 0    /* classifiers */
    jz .Lbad_table
.Lname_classifiers_valid:
    cmp qword ptr [r12 + 128], 0    /* reduction_actions */
    jz .Lbad_table
    cmp qword ptr [r12 + 136], 0    /* scope_actions */
    jz .Lbad_table
    mov eax, [r12]                  /* abi_version */
    cmp eax, 4
    je .Lambiguity_metadata
    cmp eax, 5
    jne .Lcontext_names_supported
    cmp qword ptr [r12 + 176], 0    /* prefix_alternatives */
    jz .Lbad_table
    cmp dword ptr [r12 + 144], 0    /* conflict_count */
    jnz .Lambiguity_metadata
    cmp dword ptr [r12 + 148], 0    /* choice_count */
    jnz .Lbad_table
    cmp qword ptr [r12 + 152], 0    /* conflict_lookup */
    jz .Lbad_table
    jmp .Lcontext_names_supported
.Lambiguity_metadata:
    cmp dword ptr [r12 + 144], 0
    jz .Lbad_table
    cmp dword ptr [r12 + 148], 0
    jz .Lbad_table
    cmp qword ptr [r12 + 152], 0
    jz .Lbad_table
    cmp qword ptr [r12 + 160], 0
    jz .Lbad_table
    cmp qword ptr [r12 + 168], 0
    jz .Lbad_table
.Lcontext_names_supported:
    mov dword ptr [rsi + 12], 0     /* binding_count = 0 */
    mov dword ptr [rsi + 28], 0     /* scope_count = 0 */
    cmp dword ptr [rsi + 8], 0      /* binding_capacity */
    jz .Lname_bindings_valid
    cmp qword ptr [rsi], 0          /* bindings */
    jz .Lbad_argument
.Lname_bindings_valid:
    cmp dword ptr [rsi + 24], 0     /* scope_capacity */
    jnz .Lname_scopes_present
    mov eax, 9
    jmp .Lstore_status
.Lname_scopes_present:
    mov rax, [rsi + 16]             /* scopes */
    test rax, rax
    jz .Lbad_argument
    mov dword ptr [rax], 0          /* scopes[0] = 0 */
    mov dword ptr [rsi + 28], 1     /* scope_count = 1 */

    mov rax, [r12 + 128]
    mov [rbp + F_CACHED_REDUCE_ACT], rax
    mov rax, [r12 + 136]
    mov [rbp + F_CACHED_SCOPE_ACT], rax
    mov edx, 2                      /* runtime_flags bit 1: has_context */
    mov rax, [rbp + F_RESUME_PTR]
    test rax, rax
    jz .Lcheck_classifiers
    test qword ptr [rax + 48], 1    /* resume.reserved0 bit 0: skip_context_actions */
    jz .Lcheck_classifiers
    xor edx, edx
.Lcheck_classifiers:
    mov eax, [r12 + 112]            /* classifier_count */
    mov [rbp + F_CLASSIFIER_COUNT], eax
    test eax, eax
    jz .Lcheck_active_conflicts
    or edx, 4                       /* runtime_flags bit 2: has_classifiers */
    mov rax, [r12 + 120]            /* classifiers */
    mov eax, [rax]
    mov [rbp + F_CLASSIFIER_0], eax
    /* Allocate 1024-byte O(1) name hash table (256 x i32 = -1). */
    sub rsp, 1024
    mov rax, rsp
    mov [rbp + F_HASH_TABLE_PTR], rax
    pcmpeqd xmm0, xmm0
    mov ecx, 16
.Linit_name_hash:
    movdqa [rax], xmm0
    movdqa [rax + 16], xmm0
    movdqa [rax + 32], xmm0
    movdqa [rax + 48], xmm0
    add rax, 64
    dec ecx
    jnz .Linit_name_hash

.Lcheck_active_conflicts:
    mov eax, [r12]                  /* abi_version */
    cmp eax, 5
    jne .Lcheck_abi4_conflicts
    or edx, 8                       /* runtime_flags bit 3: is_abi5 */
.Lcheck_abi4_conflicts:
    cmp eax, 4
    jb .Lstore_runtime_flags
    mov rax, [rbp + F_AMBIG_PTR]
    test rax, rax
    jz .Lstore_runtime_flags
    cmp dword ptr [rax + 28], 0     /* fallback flag */
    jnz .Lstore_runtime_flags
    cmp dword ptr [r12 + 144], 0    /* conflict_count */
    jz .Lstore_runtime_flags
    or edx, 1                       /* runtime_flags bit 0: has_active_conflicts */
    mov rax, [r12 + 152]            /* conflict_lookup */
    mov [rbp + F_CACHED_CONFLICT], rax
    /* Checkpoint + undo buffers (56 KB) are allocated lazily on first conflict. */
.Lstore_runtime_flags:
    mov [rbp + F_RUNTIME_FLAGS], edx

.Lnames_initialized:
    mov rax, [r12 + 48]             /* parse_actions */
    mov [rbp + F_PARSE_ACTIONS], rax
    mov rax, [rbp + F_RESUME_PTR]
    test rax, rax
    jz .Lfast_tables_init_done
    mov rax, [rax + 56]             /* resume.reserved1 = fast_tables_ptr */
    test rax, rax
    jz .Lfast_tables_init_done
    mov [rbp + F_FAST_TABLES_PTR], rax
    mov rcx, [rax + 32]
    mov [rbp + F_LEX_TRANS16], rcx
    mov rcx, [rax + 40]
    mov [rbp + F_LEX_ACCEPT_LOOP], rcx
    mov dword ptr [rbp + F_LEX_CACHED_MODE], -1
    mov rcx, [rax + 64]
    mov [rbp + F_FAST_PRODS], rcx
    or dword ptr [rbp + F_RUNTIME_FLAGS], 256 /* bit 8: has_fast_lexer + fast_prods */
    test qword ptr [rax + 56], 1    /* fast_tables.flags bit 0: use_comb_tables */
    jz .Lfast_tables_init_done
    mov rcx, [rax]
    mov [rbp + F_ACT_META], rcx
    mov rcx, [rax + 8]
    mov [rbp + F_ACT_COMB], rcx
    mov rcx, [rax + 16]
    mov [rbp + F_GOTO_META], rcx
    mov rcx, [rax + 24]
    mov [rbp + F_GOTO_COMB], rcx
    or dword ptr [rbp + F_RUNTIME_FLAGS], 512 /* bit 9: has_fast_comb */
.Lfast_tables_init_done:
    mov rdx, [r12 + 72]             /* symbol_flags */
    mov [rbp + F_SYMBOL_FLAGS], rdx

    mov dword ptr [rbp + F_LAYOUT_NL], 0
    mov dword ptr [rbp + F_LAYOUT_INDENT], 0
    mov dword ptr [rbp + F_LAYOUT_DEDENT], 0
    mov ecx, [rbp + F_TERMINAL_COUNT]
    mov eax, 2
    /* Fast SSE2 scan of symbol_flags[2..terminal_count] for layout bits (2..4). */
    pxor xmm0, xmm0
    xor esi, esi
    lea r8, [rdx + 8]
    lea r9d, [ecx - 2]
.Llayout_simd:
    cmp r9d, 4
    jb .Llayout_simd_tail
    movdqu xmm1, [r8]
    por xmm0, xmm1
    add r8, 16
    sub r9d, 4
    jmp .Llayout_simd
.Llayout_simd_tail:
    test r9d, r9d
    jz .Llayout_simd_reduce
    or esi, [r8]
    add r8, 4
    dec r9d
    jmp .Llayout_simd_tail
.Llayout_simd_reduce:
    pshufd xmm1, xmm0, 0x4e
    por xmm0, xmm1
    pshufd xmm1, xmm0, 0xb1
    por xmm0, xmm1
    movd r8d, xmm0
    or esi, r8d
    test esi, 0x1c
    jz .Llayout_symbols_done
.Llayout_symbols:
    cmp eax, ecx
    jae .Llayout_symbols_done
    mov esi, [rdx + rax*4]
    test esi, 4
    jz .Llayout_check_indent
    mov [rbp + F_LAYOUT_NL], eax
.Llayout_check_indent:
    test esi, 8
    jz .Llayout_check_dedent
    mov [rbp + F_LAYOUT_INDENT], eax
.Llayout_check_dedent:
    test esi, 16
    jz .Llayout_symbol_next
    mov [rbp + F_LAYOUT_DEDENT], eax
.Llayout_symbol_next:
    inc eax
    jmp .Llayout_symbols
.Llayout_symbols_done:
    cmp dword ptr [r12], 5
    jne .Llayout_prefix_checked
    mov eax, [rbp + F_LAYOUT_NL]
    or eax, [rbp + F_LAYOUT_INDENT]
    or eax, [rbp + F_LAYOUT_DEDENT]
    test eax, eax
    jnz .Lbad_table
.Llayout_prefix_checked:
    cmp dword ptr [rbp + F_LAYOUT_NL], 0
    jz .Llayout_initialized
    cmp dword ptr [rbp + F_LAYOUT_INDENT], 0
    jz .Lbad_table
    cmp dword ptr [rbp + F_LAYOUT_DEDENT], 0
    jz .Lbad_table
    mov dword ptr [rbx + 68], 0     /* layout rebuilds token cache */
    mov dword ptr [rbp + F_LAYOUT_DEPTH], 0
    mov dword ptr [rbp + F_LAYOUT_BRACKETS], 0
    mov dword ptr [rbp + F_LAYOUT_LINE_START], 0
    mov dword ptr [rbp + F_LAYOUT_PENDING], 0
    mov dword ptr [rbp + F_LAYOUT_AT_LINE], 1
    mov dword ptr [rbp + F_LAYOUT_INDENTS], 0
    or dword ptr [rbp + F_RUNTIME_FLAGS], 16 /* bit 4: has_layout */

.Llayout_initialized:
    mov dword ptr [r14], 0          /* stack[0].state = 0 */
    mov dword ptr [r14 + 4], -1     /* stack[0].node = NONE */
    mov r15d, 1                     /* stack_len = 1 */
    mov dword ptr [rbp + F_SRC_POS], 0
    mov dword ptr [rbp + F_TOK_IDX], 0

    mov rax, [rbp + F_RESUME_PTR]
    test rax, rax
    jz .Lresume_init_done
    cmp qword ptr [rax], 0          /* snaps ptr */
    jz .Lresume_init_done
    cmp dword ptr [rax + 8], 0      /* snap_cap */
    jz .Lresume_init_done
    mov ecx, [rbp + F_RUNTIME_FLAGS]
    or ecx, 64                      /* bit 6: capture_enabled */
    cmp dword ptr [rax + 32], 0     /* resume_active */
    jnz .Lresume_activate
    /* Fresh parse with snapshot capture enabled. */
    mov dword ptr [rax + 12], 0     /* snap_count = 0 */
    mov edx, [rax + 16]             /* capture_stride */
    mov [rax + 20], edx             /* next_capture_tok */
    mov [rbp + F_NEXT_CAPTURE_TOK], edx
    mov dword ptr [rax + 24], 0
    mov dword ptr [rax + 28], 0
    mov [rbp + F_RUNTIME_FLAGS], ecx
    jmp .Lresume_init_done

.Lresume_activate:
    or ecx, 32                      /* bit 5: resume_active */
    mov [rbp + F_RUNTIME_FLAGS], ecx
    mov edx, [rax + 20]
    mov [rbp + F_NEXT_CAPTURE_TOK], edx
    mov edx, [rax + 36]             /* resume_snap_idx */
    mov esi, [rax + 8]              /* snap_cap */
    cmp edx, esi
    jae .Lbad_argument
    cmp dword ptr [rax + 12], esi   /* snap_count <= snap_cap */
    ja .Lbad_argument
    imul rdx, rdx, 640
    add rdx, [rax]                  /* rdx = snap_ptr */
    mov esi, [rdx]                  /* src_pos */
    cmp esi, [rbp + F_SOURCE_LEN]
    ja .Lbad_argument
    mov edi, [rdx + 4]              /* tok_idx */
    cmp edi, [rbx + 64]             /* token_capacity */
    ja .Lbad_argument
    mov [rbp + F_SRC_POS], esi
    mov [rbp + F_TOK_IDX], edi
    mov esi, [rdx + 8]              /* node_count */
    cmp esi, [rbx + 32]             /* node_capacity */
    ja .Lbad_argument
    mov r15d, [rdx + 12]            /* stack_len */
    test r15d, r15d
    jz .Lbad_argument
    cmp r15d, [rbx + 48]            /* stack_capacity */
    ja .Lbad_argument
    mov [rbp + F_NODE_COUNT], esi
    /* Validate resumed parser stack states against grammar->state_count. */
    mov r8d, [r12 + 16]
    xor r9d, r9d
.Lresume_check_stack:
    cmp dword ptr [r14 + r9*8], r8d
    jae .Lbad_argument
    inc r9d
    cmp r9d, r15d
    jb .Lresume_check_stack
    mov esi, [rax + 40]             /* resume_reused_tokens */
    mov [rbx + 88], esi
    /* Restore mode frame 0 if mode grammar. */
    mov r8d, [rbp + F_MODE_COUNT]
    test r8d, r8d
    jz .Lresume_check_layout
    cmp dword ptr [rdx + 72], r8d   /* mode_frame0.mode_id < mode_count */
    jae .Lbad_argument
    cmp dword ptr [rdx + 92], 0     /* mode_frame0.delim_state must be 0 */
    jnz .Lbad_argument
    mov dword ptr [rbp + F_MODE_FRAME_IDX], 0
    mov rsi, [rdx + 72]
    mov [rbp + F_MODE_FRAMES], rsi
    mov rsi, [rdx + 80]
    mov [rbp + F_MODE_FRAMES + 8], rsi
    mov rsi, [rdx + 88]
    mov [rbp + F_MODE_FRAMES + 16], rsi
    mov esi, [rdx + 96]
    mov [rbp + F_MODE_BODY_STARTS], esi
.Lresume_check_layout:
    test ecx, 16
    jz .Lresume_check_names
    mov esi, [rdx + 24]             /* depth */
    cmp esi, 7
    ja .Lbad_argument
    mov [rbx + 68], edi             /* layout fresh-lex appends at tok_idx */
    mov [rbp + F_LAYOUT_DEPTH], esi
    mov esi, [rdx + 28]             /* brackets */
    mov [rbp + F_LAYOUT_BRACKETS], esi
    mov esi, [rdx + 32]             /* line_start_offset */
    mov [rbp + F_LAYOUT_LINE_START], esi
    mov dword ptr [rbp + F_LAYOUT_PENDING], 0
    mov esi, [rdx + 36]             /* at_line_start */
    mov [rbp + F_LAYOUT_AT_LINE], esi
    movdqu xmm0, [rdx + 40]         /* indent_stack[0..4] */
    movdqa [rbp + F_LAYOUT_INDENTS], xmm0
    movdqu xmm0, [rdx + 56]         /* indent_stack[4..8] */
    movdqa [rbp + F_LAYOUT_INDENTS + 16], xmm0
.Lresume_check_names:
    test ecx, 2
    jz .Lresume_init_done
    mov r8d, [rdx + 16]             /* snap.binding_count */
    test r8d, r8d
    jz .Lresume_init_done
    mov rsi, [rbp + F_NAMES_PTR]
    cmp r8d, [rsi + 8]              /* binding_capacity */
    ja .Lbad_argument
    mov [rsi + 12], r8d
    mov r9, [rbp + F_HASH_TABLE_PTR]
    test r9, r9
    jz .Lresume_init_done
    mov r10, [rsi]                  /* bindings base */
    mov r11, [rbx + 8]              /* source base */
    xor ecx, ecx
.Lresume_rebuild_hash:
    mov rax, rcx
    shl rax, 4
    add rax, r10
    mov edx, [rax]                  /* start */
    mov edi, [rax + 4]              /* end */
    cmp edx, edi
    jae .Lbad_argument
    cmp edi, [rbp + F_SOURCE_LEN]
    ja .Lbad_argument
    mov esi, edi
    sub esi, edx                    /* len */
    movzx edx, byte ptr [r11 + rdx] /* src[start] */
    dec edi
    movzx edi, byte ptr [r11 + rdi] /* src[end - 1] */
    xor edx, esi
    shl edi, 3
    xor edx, edi
    and edx, 255
    mov esi, [r9 + rdx*4]
    mov [rax + 12], esi
    mov [r9 + rdx*4], ecx
    inc ecx
    cmp ecx, r8d
    jb .Lresume_rebuild_hash

.Lresume_init_done:

/* =========================================================================
 * Main LR Parse Loop
 * ========================================================================= */
.Lconsume:
    mov eax, [rbp + F_RUNTIME_FLAGS]
    test eax, 64
    jz .Lconsume_fetch
    mov ecx, [rbp + F_TOK_IDX]
    cmp ecx, [rbp + F_NEXT_CAPTURE_TOK]
    jae .Ltry_capture
.Lconsume_fetch:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jnz .Lconsume_layout
    jmp .Lnext_token                /* zero-call tail branch for all 15 non-layout languages! */
.Lconsume_layout:
    call .Llayout_next
    cmp eax, -1
    je .Lreturn_status
.Lconsumed_token_fast:
    mov [rbp + F_TOK_SYM], eax
    mov [rbp + F_TOK_START], edx
    mov [rbp + F_TOK_END], ecx
    mov edi, eax
    jmp .Laction_have_sym

.Laction:
    mov edi, [rbp + F_TOK_SYM]
.Laction_have_sym:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 4
    jz .Lname_classified
    cmp dword ptr [rbp + F_CLASSIFIER_COUNT], 1
    jne .Lcall_classify_name
    cmp edi, [rbp + F_CLASSIFIER_0]
    jne .Lname_classified
.Lcall_classify_name:
    call .Lclassify_name
    cmp eax, -1
    je .Lreturn_status
    mov edi, eax
.Lname_classified:
    mov [rbp + F_CLASSIFIED_SYM], edi
    cmp edi, [rbp + F_TERMINAL_COUNT]
    jae .Lbad_table

.Laction_classified_fast:
    /* edi = classified_sym; load top-of-stack state */
    mov r9d, [r14 + r15*8 - 8]      /* state */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 512
    jz .Laction_slow
    /* FastTables comb action lookup: cached act_meta/act_comb, ZERO multiply! */
    mov rax, [rbp + F_ACT_META]
    mov rcx, [rax + r9*8]           /* lo32 = base, hi32 = check_id */
    mov eax, ecx
    add eax, edi                    /* comb_idx = base + sym (ZERO multiply!) */
    mov rdx, [rbp + F_ACT_COMB]
    mov r10d, [rdx + rax*4]         /* hi16 = check, lo16 = enc */
    shr rcx, 32
    mov eax, r10d
    shr eax, 16
    cmp eax, ecx
    jne .Lft_action_zero
    test r10d, 0x8000
    jnz .Lft_reduce                 /* ~70%: REDUCE(enc & 0x7FFF) */
    and r10d, 0xffff
    cmp r10d, 0x4000
    jae .Lft_action_high
    /* ~29%: SHIFT_NO_SCOPE(target = r10d). Zero scope_actions or conflict_lookup fetch! */
    mov dword ptr [rbp + F_SHIFT_SCOPE], 0
    jmp .Lshift_no_scope
.Lft_action_high:
    cmp r10d, 0x7000
    jae .Lft_conflict_or_accept
    /* SHIFT_WITH_SCOPE: target = r10d - 0x4000 */
    sub r10d, 0x4000
    mov dword ptr [rbp + F_SHIFT_SCOPE], 0
    test dword ptr [rbp + F_RUNTIME_FLAGS], 2
    jz .Lshift_no_scope
    mov eax, [rbp + F_TERMINAL_COUNT]
    imul r9, rax
    add r9, rdi
    mov rax, [rbp + F_CACHED_SCOPE_ACT]
    mov eax, [rax + r9*4]
    mov [rbp + F_SHIFT_SCOPE], eax
    jmp .Lshift_no_scope
.Lft_conflict_or_accept:
    lea r8d, [r10d - 0x7000]
    cmp r8d, 0xfff
    je .Laccept
    /* CONFLICT: r8d = conflict_idx (skips 5.7 MB conflict_lookup table!) */
    mov eax, [rbp + F_TERMINAL_COUNT]
    imul r9, rax
    add r9, rdi
    test dword ptr [rbp + F_RUNTIME_FLAGS], 1
    jnz .Lambiguity_conflict_decoded
    /* Fallback mode: execute primary choice[0] directly. */
    cmp r8d, [r12 + 144]
    jae .Lbad_table
    mov rax, [r12 + 160]
    mov rcx, r8
    shl rcx, 4
    cmp dword ptr [rax + rcx + 12], 0
    jz .Lbad_table
    mov eax, [rax + rcx + 8]
    cmp eax, [r12 + 148]
    jae .Lbad_table
    mov rdx, [r12 + 168]
    mov r10d, [rdx + rax*4]
    jmp .Laction_ready
.Lft_action_zero:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 8
    jz .Lsyntax_error
    mov eax, [rbp + F_TERMINAL_COUNT]
    imul r9, rax
    add r9, rdi
    mov rsi, [rbp + F_PARSE_ACTIONS]
    xor r10d, r10d
    jmp .Lprefix_check_abi5
.Laction_slow:
    mov eax, [rbp + F_TERMINAL_COUNT]
    imul r9, rax
    add r9, rdi                     /* r9 = action cell index */
    mov rsi, [rbp + F_PARSE_ACTIONS]
    mov r10d, [rsi + r9*4]          /* r10d = action */

    /* ABI5 prefix selection: only when raw action == 0 and classified == raw. */
    test r10d, r10d
    jnz .Lprefix_checked
    test dword ptr [rbp + F_RUNTIME_FLAGS], 8
    jz .Lprefix_checked
.Lprefix_check_abi5:
    cmp edi, [rbp + F_TOK_SYM]
    jne .Lprefix_checked
    mov rax, [r12 + 176]            /* prefix_alternatives */
    mov ecx, [rax + rdi*8]          /* alt.symbol */
    mov edx, [rax + rdi*8 + 4]      /* alt.prefix_bytes */
    cmp ecx, -1
    jne .Lprefix_enabled
    test edx, edx
    jnz .Lbad_table
    jmp .Lprefix_checked
.Lprefix_enabled:
    cmp edi, 2
    jb .Lbad_table
    cmp ecx, 2
    jb .Lbad_table
    cmp ecx, [rbp + F_TERMINAL_COUNT]
    jae .Lbad_table
    cmp ecx, edi
    je .Lbad_table
    test edx, edx
    jz .Lbad_table
    mov r8, [rbp + F_SYMBOL_FLAGS]
    mov r11d, [r8 + rdi*4]
    and r11d, -2
    jnz .Lbad_table
    mov r11d, [r8 + rcx*4]
    and r11d, -2
    jnz .Lbad_table
    cmp dword ptr [rax + rcx*8], -1
    jne .Lbad_table
    cmp dword ptr [rax + rcx*8 + 4], 0
    jnz .Lbad_table
    /* Check replacement action */
    mov r8, r9
    sub r8, rdi
    add r8, rcx                     /* r8 = alt action cell index */
    mov r11d, [rsi + r8*4]          /* r11d = alt action */
    test r11d, r11d
    jz .Lprefix_checked
    mov eax, [rbp + F_TOK_START]
    mov esi, [rbp + F_TOK_END]
    mov [rbp + F_SCRATCH0], r8      /* save alt cell idx */
    mov [rbp + F_SCRATCH1], r11     /* save alt action */
    mov r8d, esi
    sub r8d, eax                    /* tok_len */
    cmp edx, r8d
    jae .Lbad_table
    add eax, edx                    /* new_end = start + prefix_bytes */
    mov r8, [rbx + 8]               /* source */
    movzx r11d, byte ptr [r8 + rax]
    and r11d, 0xc0
    cmp r11d, 0x80                  /* UTF-8 continuation byte? */
    je .Lbad_table
    /* Verify cache tail consistency (fresh non-layout attempt). */
    mov r8d, [rbp + F_TOK_IDX]
    test r8d, r8d
    jz .Lbad_table
    cmp r8d, [rbx + 68]             /* token_count */
    jne .Lbad_table
    cmp esi, [rbp + F_SRC_POS]
    jne .Lbad_table
    dec r8d
    shl r8, 4
    add r8, [rbx + 56]              /* &tokens[tok_idx - 1] */
    cmp [r8], edi
    jne .Lbad_table
    mov r11d, [rbp + F_TOK_START]
    cmp [r8 + 4], r11d
    jne .Lbad_table
    cmp [r8 + 8], esi
    jne .Lbad_table
    /* Check mode_actions are stay(0,0) for raw and alt in every mode. */
    mov esi, [r12 + 88]             /* grammar.mode_count */
    test esi, esi
    jz .Lprefix_commit
    mov [rbp + F_SCRATCH2], r8      /* save token ptr */
    xor r8d, r8d
    mov r11, [r12 + 104]            /* mode_actions */
.Lprefix_modes:
    cmp r8d, esi
    jae .Lprefix_modes_done
    mov r10d, [rbp + F_TERMINAL_COUNT]
    imul r10, r8
    add r10, rdi
    cmp qword ptr [r11 + r10*8], 0
    jnz .Lbad_table
    sub r10, rdi
    add r10, rcx
    cmp qword ptr [r11 + r10*8], 0
    jnz .Lbad_table
    inc r8d
    jmp .Lprefix_modes
.Lprefix_modes_done:
    mov r8, [rbp + F_SCRATCH2]
.Lprefix_commit:
    mov [rbp + F_TOK_SYM], ecx
    mov [rbp + F_CLASSIFIED_SYM], ecx
    mov [rbp + F_TOK_END], eax
    mov [r8], ecx
    mov [r8 + 8], eax
    mov [rbp + F_SRC_POS], eax
    mov r9, [rbp + F_SCRATCH0]
    mov r10d, [rbp + F_SCRATCH1]

.Lprefix_checked:
    /* r9 = action cell idx, r10d = action */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 1
    jz .Laction_ready
    mov rax, [rbp + F_CACHED_CONFLICT]
    mov r8d, [rax + r9*4]
    test r8d, r8d
    jz .Laction_ready

    /* Active ambiguity conflict cell. */
    dec r8d                         /* r8d = conflict_idx */
.Lambiguity_conflict_decoded:
    cmp r8d, [r12 + 144]            /* conflict_idx < conflict_count */
    jae .Lbad_table
    mov [rbp + F_ACTION_IDX], r9
    mov r11, [r12 + 160]            /* conflicts */
    mov rax, r8
    shl rax, 4
    mov r9d, [r11 + rax + 8]        /* r9d = first_choice */
    mov edi, [r11 + rax + 12]       /* edi = choice_count */
    test edi, edi
    jz .Lbad_table
    lea rcx, [r9 + rdi]             /* 64-bit first_choice + choice_count */
    mov eax, [r12 + 148]            /* total choice_count */
    cmp rcx, rax
    ja .Lbad_table
    mov rsi, [rbp + F_AMBIG_PTR]
    mov eax, [rsi + 16]             /* eax = active_depth */
    mov ecx, [rsi + 12]             /* ecx = decision_count */
    mov rdx, [rsi]                  /* rdx = decisions */
    cmp eax, ecx
    jb .Lambiguity_decision_exists
    cmp eax, [rsi + 8]              /* decision_capacity */
    jae .Lambiguity_capacity
    mov [rdx + rax*8], r8d
    mov dword ptr [rdx + rax*8 + 4], 0
    lea ecx, [eax + 1]
    mov [rsi + 12], ecx
    xor r11d, r11d                  /* r11d = choice_idx = 0 */
    jmp .Lambiguity_decision_ready
.Lambiguity_decision_exists:
    mov ecx, [rdx + rax*8]          /* recorded conflict_idx */
    mov r11d, [rdx + rax*8 + 4]     /* recorded choice_idx */
    cmp ecx, r8d
    jne .Lambiguity_decision_reset
    cmp r11d, edi
    jae .Lbad_table
    jmp .Lambiguity_decision_ready
.Lambiguity_decision_reset:
    mov [rdx + rax*8], r8d
    mov dword ptr [rdx + rax*8 + 4], 0
    lea ecx, [eax + 1]
    mov [rsi + 12], ecx
    xor r11d, r11d
.Lambiguity_decision_ready:
    lea ecx, [eax + 1]
    mov [rsi + 16], ecx             /* active_depth = eax + 1 */
    /* Push an in-place rollback checkpoint whenever untried choices remain. */
    lea ecx, [r11d + 1]
    cmp ecx, edi
    jae .Lambiguity_select_action
    mov rdx, [rbp + F_CP_BASE_PTR]
    test rdx, rdx
    jnz .Lambiguity_cp_have_buf
    /* Lazily allocate 73,728B (8192B 64-entry cp ring + 65536B 4096x16B undo ring) with 4KB probing. */
    mov ecx, 18
.Lprobe_cp_stack:
    sub rsp, 4096
    test [rsp], eax
    dec ecx
    jnz .Lprobe_cp_stack
    mov rdx, rsp
    mov [rbp + F_CP_BASE_PTR], rdx
    lea rsi, [rdx + 8192]
    mov [rbp + F_UNDO_BASE_PTR], rsi
.Lambiguity_cp_have_buf:
    mov ecx, [rbp + F_CP_COUNT]     /* cp_tail */
    mov esi, [rbp + F_CP_HEAD]      /* cp_head */
    mov r10d, ecx
    sub r10d, esi
    cmp r10d, 64
    jb .Lambiguity_cp_slot
    inc esi                         /* ring evict oldest checkpoint only */
    mov [rbp + F_CP_HEAD], esi
.Lambiguity_cp_slot:
    mov esi, ecx
    and esi, 63
    shl rsi, 7
    add rsi, rdx                    /* rsi = cp slot (128B) */
    mov [rsi], eax                  /* decision_idx */
    mov [rsi + 4], r8d              /* conflict_idx */
    mov [rsi + 8], r11d             /* choice_idx */
    mov [rsi + 12], edi             /* choice_count */
    mov [rsi + 16], r9d             /* first_choice */
    mov [rsi + 20], r15d            /* stack_len */
    mov eax, [rbp + F_NODE_COUNT]
    mov [rsi + 24], eax
    mov eax, [rbp + F_SRC_POS]
    mov [rsi + 28], eax
    mov edx, [rbp + F_TOK_IDX]
    mov [rsi + 32], edx
    mov eax, [rbx + 68]             /* token_count */
    mov [rsi + 36], eax
    mov eax, [rbp + F_TOK_SYM]
    mov [rsi + 40], eax
    mov eax, [rbp + F_TOK_START]
    mov [rsi + 44], eax
    mov eax, [rbp + F_TOK_END]
    mov [rsi + 48], eax
    mov eax, [rbp + F_CLASSIFIED_SYM]
    mov [rsi + 52], eax
    mov rax, [rbp + F_ACTION_IDX]
    mov [rsi + 56], rax
    mov rax, [rbp + F_NAMES_PTR]
    mov r8d, [rax + 12]             /* binding_count */
    mov [rsi + 64], r8d
    mov r8d, [rax + 28]             /* scope_count */
    mov [rsi + 68], r8d
    mov eax, [rbp + F_UNDO_COUNT]
    mov [rsi + 72], eax
    mov eax, [rbx + 76]             /* error_count */
    mov [rsi + 76], eax
    mov eax, [rbx + 92]             /* last_error_byte */
    mov [rsi + 80], eax
    mov r8d, [rbp + F_MODE_FRAME_IDX]
    mov [rsi + 84], r8d
    test edx, edx
    jz .Lambiguity_cp_no_prev_tok
    dec edx
    shl rdx, 4
    add rdx, [rbx + 56]
    mov eax, [rdx]
    mov [rsi + 88], eax
    mov eax, [rdx + 8]
    mov [rsi + 92], eax
    jmp .Lambiguity_cp_mode
.Lambiguity_cp_no_prev_tok:
    mov qword ptr [rsi + 88], 0
.Lambiguity_cp_mode:
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Lambiguity_cp_done
    lea rax, [r8 + r8*2]
    shl rax, 3
    lea rdx, [rbp + F_MODE_FRAMES]
    add rdx, rax
    mov rax, [rdx]
    mov [rsi + 96], rax
    mov rax, [rdx + 8]
    mov [rsi + 104], rax
    mov rax, [rdx + 16]
    mov [rsi + 112], rax
    mov eax, [rbp + F_MODE_BODY_STARTS + r8*4]
    mov [rsi + 120], eax
.Lambiguity_cp_done:
    inc ecx
    mov [rbp + F_CP_COUNT], ecx
    or dword ptr [rbp + F_RUNTIME_FLAGS], 128 /* bit 7: cp_active */

.Lambiguity_select_action:
    add r9d, r11d
    mov rax, [r12 + 168]            /* choices */
    mov r10d, [rax + r9*4]
    mov r9, [rbp + F_ACTION_IDX]

.Laction_ready:
    /* Hot dispatch order: ~70% reduces (<0), ~30% shifts; errors/accept cold. */
    /* r9 = action cell idx, r10d = action */
    test r10d, r10d
    js .Lreduce
    dec r10d                        /* target state (0 -> 0xffffffff, ACCEPT -> 0x7ffffffe) */
    cmp r10d, [r12 + 16]            /* state_count */
    jae .Laction_special

    /* Shift path: load scope_actions only on shifts. */
    mov dword ptr [rbp + F_SHIFT_SCOPE], 0
    test dword ptr [rbp + F_RUNTIME_FLAGS], 2
    jz .Lshift_no_scope
    mov rax, [rbp + F_CACHED_SCOPE_ACT]
    mov eax, [rax + r9*4]
    mov [rbp + F_SHIFT_SCOPE], eax
.Lshift_no_scope:
    cmp r15d, [rbx + 48]            /* stack_capacity */
    jae .Lstack_full
    mov edi, [rbp + F_CLASSIFIED_SYM]
    mov rax, [rbp + F_SYMBOL_FLAGS]
    mov esi, [rax + rdi*4]
    and esi, 1
    mov edx, [rbp + F_TOK_START]
    mov ecx, [rbp + F_TOK_END]
    cmp edi, 1
    jne .Lshift_allocate
    test dword ptr [rbp + F_RUNTIME_FLAGS], 32
    jnz .Lresume_fallback
    or esi, 6
    call .Lrecord_error
.Lshift_allocate:
    mov eax, [rbp + F_NODE_COUNT]
    cmp eax, [rbx + 32]             /* node_capacity */
    jae .Lnodes_full
    mov r8, rax
    shl r8, 5
    add r8, r13
    mov [r8], edi                   /* symbol */
    mov [r8 + 4], esi               /* flags */
    mov [r8 + 8], edx               /* start_byte */
    mov [r8 + 12], ecx              /* end_byte */
    mov qword ptr [r8 + 16], -1     /* first_child, last_child */
    mov qword ptr [r8 + 24], -1     /* next_sibling, parent */
    mov [r14 + r15*8], r10d         /* stack[stack_len].state */
    mov [r14 + r15*8 + 4], eax      /* stack[stack_len].node */
    inc eax
    mov [rbp + F_NODE_COUNT], eax
    inc r15d
    test dword ptr [rbp + F_RUNTIME_FLAGS], 2
    jz .Lconsume
    mov edi, [rbp + F_SHIFT_SCOPE]
    test edi, edi
    jz .Lconsume
    call .Lname_scope_action
    cmp eax, -1
    je .Lreturn_status
    jmp .Lconsume
.Laction_special:
    cmp r10d, -1
    je .Lsyntax_error
    cmp r10d, 0x7ffffffe
    je .Laccept
    jmp .Lbad_table

/* =========================================================================
 * Reduce Path
 * ========================================================================= */
.Lft_reduce:
    and r10d, 0x7fff                /* validated production index */
    mov rax, [rbp + F_FAST_PRODS]
    mov ecx, [rax + r10*4]          /* nt_idx(0..13) | named(14) | has_act(15) | rhs_len(16..31) */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 2
    jz .Lft_reduce_no_prod_store
    mov eax, -1
    test ecx, 0x8000                /* has_reduce_action? */
    cmovnz eax, r10d                /* prod if has_reduce_action else -1 (branchless!) */
    mov [rbp + F_REDUCE_PROD], eax
.Lft_reduce_no_prod_store:
    mov edi, ecx
    and edi, 0x3fff
    add edi, [rbp + F_TERMINAL_COUNT] /* edi = lhs */
    mov esi, ecx
    shr esi, 16                     /* esi = rhs_len */
    cmp esi, r15d
    jae .Lbad_table
    mov r9d, r15d
    sub r9d, esi                    /* r9d = new base index on stack */
    lea r11, [r14 + r9*8]           /* r11 = &stack[stack_len - rhs_len] */
    jmp .Lreduce_undo_check

.Lreduce:
    not r10d                        /* r10d = -(action + 1) = production index */
    cmp r10d, [r12 + 20]            /* production_count */
    jae .Lbad_table
    test dword ptr [rbp + F_RUNTIME_FLAGS], 2
    jz .Lreduce_no_prod_store
    mov [rbp + F_REDUCE_PROD], r10d
.Lreduce_no_prod_store:
    mov rax, [rbp + F_CACHED_PRODS]
    mov edi, [rax + r10*8]          /* edi = lhs */
    mov esi, [rax + r10*8 + 4]      /* esi = rhs_len */
    mov eax, edi
    sub eax, [rbp + F_TERMINAL_COUNT]
    cmp eax, [rbp + F_NONTERM_COUNT] /* unsigned check: term_count <= lhs < symbol_count */
    jae .Lbad_table
    cmp esi, r15d
    jae .Lbad_table
    mov r9d, r15d
    sub r9d, esi                    /* r9d = new base index on stack */
    lea r11, [r14 + r9*8]           /* r11 = &stack[stack_len - rhs_len] */
.Lreduce_undo_check:

    /* Log popped stack entries into the 4096x16B circular undo ring when cp_active (bit 7). */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 128
    jz .Lreduce_undo_done
    test esi, esi
    jz .Lreduce_undo_done
    mov ecx, [rbp + F_UNDO_COUNT]
    lea edx, [ecx + esi]
    mov r8, [rbp + F_UNDO_BASE_PTR]
    cmp esi, 1
    jne .Lreduce_undo_multi
    mov eax, ecx
    and eax, 4095
    shl rax, 4
    add rax, r8
    mov r10d, [r11]
    mov [rax], r9d
    mov [rax + 4], r10d
    mov r10d, [r11 + 4]
    mov [rax + 8], r10d
    mov [rbp + F_UNDO_COUNT], edx
    jmp .Lreduce_single
.Lreduce_undo_multi:
    mov [rbp + F_SCRATCH0], rdx     /* save new undo_seq */
    xor edx, edx
.Lreduce_undo_loop:
    lea eax, [ecx + edx]
    and eax, 4095
    shl rax, 4
    add rax, r8
    lea r10d, [r9d + edx]
    mov [rax], r10d
    mov r10d, [r11 + rdx*8]
    mov [rax + 4], r10d
    mov r10d, [r11 + rdx*8 + 4]
    mov [rax + 8], r10d
    inc edx
    cmp edx, esi
    jb .Lreduce_undo_loop
    mov edx, [rbp + F_SCRATCH0]
    mov [rbp + F_UNDO_COUNT], edx
.Lreduce_undo_done:
    cmp esi, 1
    je .Lreduce_single
    cmp esi, 2
    je .Lreduce_pair
    mov rax, [rbp + F_SYMBOL_FLAGS]
    mov r8d, [rax + rdi*4]
    and r8d, 1                      /* r8d = node flags */
    test esi, esi
    jz .Lreduce_empty
    /* rhs_len >= 3: single pass over children (no duplicate first/last loads). */
    mov r10d, [rbp + F_NODE_COUNT]  /* r10d = new parent node id */
    cmp r10d, [rbx + 32]            /* node_capacity */
    jae .Lnodes_full
    mov edx, [r11 + 4]              /* first child id */
    cmp edx, r10d
    jae .Lbad_table
    mov rax, r10
    shl rax, 5
    add rax, r13                    /* rax = parent node ptr */
    mov [rax + 16], edx             /* parent.first_child = first */
    mov r9, rdx
    shl r9, 5
    add r9, r13                     /* r9 = prev child ptr */
    mov ecx, [r9 + 8]
    mov [rax + 8], ecx              /* parent.start_byte = first.start_byte */
    mov ecx, [r9 + 4]               /* ecx = accumulated error flags */
    mov [r9 + 28], r10d             /* first.parent = parent */
    mov [rbp + F_SCRATCH0], r8      /* save base node flags */
    mov r8d, 1
.Lreduce_children:
    mov edx, [r11 + r8*8 + 4]
    cmp edx, r10d
    jae .Lbad_table
    mov [r9 + 24], edx              /* prev.next_sibling = cur */
    mov r9, rdx
    shl r9, 5
    add r9, r13                     /* r9 = cur child ptr */
    or ecx, [r9 + 4]
    mov [r9 + 28], r10d             /* cur.parent = parent */
    inc r8d
    cmp r8d, esi
    jb .Lreduce_children
    mov r8d, [r9 + 12]
    mov [rax + 12], r8d             /* parent.end_byte = last.end_byte */
    mov [rax + 20], edx             /* parent.last_child = last */
    mov r8d, [rbp + F_SCRATCH0]
    test ecx, 6
    jz .Lreduce_multi_flags_done
    or r8d, 4
.Lreduce_multi_flags_done:
    mov [rax], edi                  /* lhs */
    mov [rax + 4], r8d              /* flags */
    mov qword ptr [rax + 24], -1    /* next_sibling, parent */
    lea ecx, [r10d + 1]
    mov [rbp + F_NODE_COUNT], ecx
    jmp .Lreduce_goto_nonempty

.Lreduce_empty:
    cmp r15d, [rbx + 48]            /* empty reduction grows stack by 1 */
    jae .Lstack_full
    mov r10d, [rbp + F_NODE_COUNT]
    cmp r10d, [rbx + 32]
    jae .Lnodes_full
    mov edx, [rbp + F_TOK_START]
    mov rax, r10
    shl rax, 5
    add rax, r13
    mov [rax], edi
    mov [rax + 4], r8d
    mov [rax + 8], edx
    mov [rax + 12], edx
    mov qword ptr [rax + 16], -1
    mov qword ptr [rax + 24], -1
    lea ecx, [r10d + 1]
    mov [rbp + F_NODE_COUNT], ecx

.Lreduce_goto_nonempty:
    /* edi = lhs, esi = rhs_len, r10d = parent node id, r11 = &stack[stack_len - rhs_len] */
    mov eax, [r11 - 8]              /* uncovered state */
    sub edi, [rbp + F_TERMINAL_COUNT]
    test dword ptr [rbp + F_RUNTIME_FLAGS], 512
    jz .Lreduce_goto_slow
    mov rcx, [rbp + F_GOTO_META]
    mov rcx, [rcx + rax*8]          /* lo32 = base, hi32 = check_id */
    mov eax, ecx
    add eax, edi                    /* comb_idx = base + nonterm_idx */
    mov rdx, [rbp + F_GOTO_COMB]
    mov eax, [rdx + rax*4]          /* hi16 = check, lo16 = goto_state */
    shr rcx, 32
    mov edx, eax
    shr edx, 16
    cmp edx, ecx
    jne .Lbad_table
    and eax, 0xffff
    jmp .Lreduce_goto_ready
.Lreduce_goto_slow:
    mov ecx, [rbp + F_NONTERM_COUNT]
    imul rax, rcx
    add rax, rdi
    mov rdx, [rbp + F_CACHED_GOTOS]
    mov eax, [rdx + rax*4]          /* goto state */
    cmp eax, [r12 + 16]             /* state_count */
    jae .Lbad_table
.Lreduce_goto_ready:
    sub r15d, esi
    mov [r11], eax
    mov [r11 + 4], r10d
    inc r15d

    test dword ptr [rbp + F_RUNTIME_FLAGS], 2
    jz .Lreduce_fast_next
    mov eax, [rbp + F_REDUCE_PROD]
    test eax, eax
    js .Lreduce_fast_next           /* -1 from fast_prods: 99.5% skip 16B reduction_actions! */
    mov rdx, [rbp + F_CACHED_REDUCE_ACT]
    shl rax, 4
    mov rcx, [rdx + rax]
    or rcx, [rdx + rax + 8]
    jz .Lreduce_fast_next
    mov edi, [rbp + F_REDUCE_PROD]
    mov esi, r10d
    call .Lname_reduce_action
    cmp eax, -1
    je .Lreturn_status
    jmp .Laction

.Lreduce_fast_next:
    mov edi, [rbp + F_CLASSIFIED_SYM]
    jmp .Laction_classified_fast

/* Binary productions (rhs_len == 2): straight-line linking without loop. */
.Lreduce_pair:
    mov edx, [r11 + 4]              /* child0 id */
    mov ecx, [r11 + 12]             /* child1 id */
    mov r10d, [rbp + F_NODE_COUNT]
    cmp edx, r10d
    jae .Lbad_table
    cmp ecx, r10d
    jae .Lbad_table
    cmp r10d, [rbx + 32]
    jae .Lnodes_full
    mov r8, rdx
    shl r8, 5
    add r8, r13                     /* child0 ptr */
    mov r9, rcx
    shl r9, 5
    add r9, r13                     /* child1 ptr */
    mov rax, [rbp + F_SYMBOL_FLAGS]
    mov eax, [rax + rdi*4]
    and eax, 1
    mov [rbp + F_SCRATCH0], rax
    mov eax, [r8 + 4]
    or eax, [r9 + 4]
    test eax, 6
    mov eax, [rbp + F_SCRATCH0]
    jz .Lreduce_pair_no_err
    or eax, 4
.Lreduce_pair_no_err:
    mov [rbp + F_SCRATCH0], rax
    mov rax, r10
    shl rax, 5
    add rax, r13                    /* parent ptr */
    mov [rax], edi                  /* lhs */
    mov edi, [rbp + F_SCRATCH0]
    mov [rax + 4], edi              /* flags */
    mov edi, [r8 + 8]
    mov [rax + 8], edi              /* start_byte */
    mov edi, [r9 + 12]
    mov [rax + 12], edi             /* end_byte */
    mov [rax + 16], edx             /* first_child */
    mov [rax + 20], ecx             /* last_child */
    mov qword ptr [rax + 24], -1    /* next_sibling, parent */
    mov [r8 + 24], ecx              /* child0.next_sibling = child1 */
    mov [r8 + 28], r10d             /* child0.parent = parent */
    mov [r9 + 28], r10d             /* child1.parent = parent */
    mov edi, [rax]                  /* restore lhs into edi */
    lea ecx, [r10d + 1]
    mov [rbp + F_NODE_COUNT], ecx
    jmp .Lreduce_goto_nonempty

/* Unit productions (rhs_len == 1): link first child, then enter fused unit-reduction chain
 * keeping (start|end, node_count, state, node, goto_row/meta) in registers with ZERO
 * intermediate stack writes and ZERO redundant undo-log entries across back-to-back units! */
.Lreduce_single:
    /* Hoist goto load into esi before node allocation to hide L2 latency. */
    mov eax, [r11 - 8]              /* uncovered state */
    mov ecx, edi
    sub ecx, [rbp + F_TERMINAL_COUNT]
    test dword ptr [rbp + F_RUNTIME_FLAGS], 512
    jz .Lreduce_single_goto_slow
    mov r8, [rbp + F_GOTO_META]
    mov r8, [r8 + rax*8]            /* lo32 = base, hi32 = check_id (also invariant for chain!) */
    mov eax, r8d
    add eax, ecx
    mov rdx, [rbp + F_GOTO_COMB]
    mov esi, [rdx + rax*4]
    mov rax, r8
    shr rax, 32
    mov edx, esi
    shr edx, 16
    cmp edx, eax
    jne .Lbad_table
    and esi, 0xffff
    jmp .Lreduce_single_goto_ready
.Lreduce_single_goto_slow:
    mov edx, [rbp + F_NONTERM_COUNT]
    imul rax, rdx
    add rax, rcx
    mov rdx, [rbp + F_CACHED_GOTOS]
    mov esi, [rdx + rax*4]          /* esi = preloaded goto_state */
.Lreduce_single_goto_ready:
    mov edx, [r11 + 4]              /* child id */
    mov r10d, [rbp + F_NODE_COUNT]
    cmp edx, r10d
    jae .Lbad_table
    cmp r10d, [rbx + 32]
    jae .Lnodes_full
    mov rax, rdx
    shl rax, 5
    add rax, r13                    /* child ptr */
    mov rcx, [rbp + F_SYMBOL_FLAGS]
    mov ecx, [rcx + rdi*4]
    and ecx, 1
    mov dword ptr [rbp + F_SCRATCH0], 0 /* invariant err_bit = 0 */
    test dword ptr [rax + 4], 6
    jz .Lreduce_single_no_err
    mov dword ptr [rbp + F_SCRATCH0], 4 /* invariant err_bit = 4 */
    or ecx, 4
.Lreduce_single_no_err:
    mov r9, [rax + 8]               /* start_byte | (end_byte << 32) (invariant!) */
    mov [rax + 28], r10d            /* child.parent = parent */
    mov rax, r10
    shl rax, 5
    add rax, r13                    /* parent ptr */
    mov [rax], edi
    mov [rax + 4], ecx
    mov [rax + 8], r9
    mov [rax + 16], edx             /* first_child */
    mov [rax + 20], edx             /* last_child */
    mov qword ptr [rax + 24], -1    /* next_sibling, parent */
    lea ecx, [r10d + 1]             /* new node_count */
    mov eax, [rbp + F_RUNTIME_FLAGS]
    test eax, 512
    jnz .Lreduce_single_comb_check
    cmp esi, [r12 + 16]             /* state_count */
    jae .Lreduce_single_bad_table
    test eax, 2
    jnz .Lreduce_single_ctx_flush
    test eax, 15                    /* conflicts, context, classifiers, or ABI5? */
    jnz .Lreduce_single_slow_flush
    test eax, 256                   /* fast_prods available? */
    jz .Lreduce_single_slow_flush
    /* Enter fused dense unit-reduction chain (Go, Python, Bash, JSON, TOML, HTML, SQL).
     * Registers: esi=state, edi=classified_sym, r8=&parse_gotos[uncovered*nt],
     * r9=start|end<<32, r10d=cur_node, r11d=node_count. */
    mov eax, [r11 - 8]              /* uncovered_state (INVARIANT!) */
    mov edx, [rbp + F_NONTERM_COUNT]
    imul rax, rdx
    shl rax, 2
    add rax, [rbp + F_CACHED_GOTOS]
    mov r8, rax                     /* r8 = &parse_gotos[uncovered_state * nonterm_count] */
    mov r11d, ecx                   /* r11d = node_count */
    mov eax, [rbx + 32]
    mov [rbp + F_SCRATCH1], eax     /* node_capacity */
    mov eax, [r12 + 16]
    mov [rbp + F_SCRATCH2], eax     /* state_count */
    mov edi, [rbp + F_CLASSIFIED_SYM]
.Ldense_unit_chain:
    mov eax, [rbp + F_TERMINAL_COUNT]
    imul rax, rsi
    add rax, rdi
    mov rdx, [rbp + F_PARSE_ACTIONS]
    mov eax, [rdx + rax*4]
    test eax, eax
    jns .Ldense_chain_exit_nonreduce
    not eax                         /* prod */
    mov rdx, [rbp + F_FAST_PRODS]
    mov ecx, [rdx + rax*4]          /* fast_prods[prod] */
    mov edx, ecx
    shr edx, 15
    cmp edx, 2                      /* rhs_len == 1 && !has_reduce_action? */
    jne .Ldense_chain_exit_multi
    cmp r11d, [rbp + F_SCRATCH1]
    jae .Lchain_nodes_full
    mov eax, ecx
    and eax, 0x3fff                 /* nonterm_idx */
    mov esi, [r8 + rax*4]           /* 1-load goto_state (overlaps node writes!) */
    add eax, [rbp + F_TERMINAL_COUNT] /* lhs */
    shr ecx, 14
    and ecx, 1                      /* is_named (ZERO symbol_flags load!) */
    or ecx, [rbp + F_SCRATCH0]
    mov rdx, r11
    shl rdx, 5
    add rdx, r13
    mov [rdx], eax
    mov [rdx + 4], ecx
    mov [rdx + 8], r9
    mov [rdx + 16], r10d
    mov [rdx + 20], r10d
    mov qword ptr [rdx + 24], -1
    mov rdx, r10
    shl rdx, 5
    mov [r13 + rdx + 28], r11d
    cmp esi, [rbp + F_SCRATCH2]
    jae .Lchain_bad_table
    mov r10d, r11d
    inc r11d
    jmp .Ldense_unit_chain
.Ldense_chain_exit_nonreduce:
    mov [rbp + F_NODE_COUNT], r11d
    mov [r14 + r15*8 - 8], esi
    mov [r14 + r15*8 - 4], r10d
    mov r10d, eax
    jmp .Laction_ready
.Ldense_chain_exit_multi:
    mov [rbp + F_NODE_COUNT], r11d
    mov [r14 + r15*8 - 8], esi
    mov [r14 + r15*8 - 4], r10d
    mov r10d, eax
    not r10d
    jmp .Lreduce

.Lreduce_single_bad_table:
    mov [rbp + F_NODE_COUNT], ecx
    jmp .Lbad_table
.Lreduce_single_slow_flush:
    mov [rbp + F_NODE_COUNT], ecx
    mov [r11], esi
    mov [r11 + 4], r10d
    mov edi, [rbp + F_CLASSIFIED_SYM]
    jmp .Laction_classified_fast
.Lreduce_single_ctx_flush:
    mov [rbp + F_NODE_COUNT], ecx
    mov [r11], esi
    mov [r11 + 4], r10d
    jmp .Lreduce_single_ctx

.Lreduce_single_comb_check:
    /* Comb grammar (C, C++, TS, Rust, PHP, Java, C#): check context on first unit reduce. */
    test eax, 2
    jz .Lft_unit_chain_enter
    mov eax, [rbp + F_REDUCE_PROD]
    test eax, eax
    jns .Lreduce_single_comb_ctx_flush
.Lft_unit_chain_enter:
    /* Software-pipelined comb unit-reduction chain:
     * r8 = goto_meta[uncovered_state] (already loaded!), r9 = start|end<<32,
     * r10d = cur_node, r11d = node_count, esi = state, edi = classified_sym. */
    mov r11d, ecx                   /* r11d = node_count */
    mov eax, [rbx + 32]
    mov [rbp + F_SCRATCH1], eax     /* node_capacity */
    mov edi, [rbp + F_CLASSIFIED_SYM]
.Lft_unit_chain:
    mov rax, [rbp + F_ACT_META]
    mov rcx, [rax + rsi*8]          /* lo32 = base, hi32 = check */
    mov eax, ecx
    add eax, edi                    /* comb_idx = base + sym */
    mov rdx, [rbp + F_ACT_COMB]
    mov eax, [rdx + rax*4]          /* hi16 = check, lo16 = enc */
    shr rcx, 32
    mov edx, eax
    shr edx, 16
    cmp edx, ecx
    jne .Lft_chain_exit_zero
    test eax, 0x8000
    jz .Lft_chain_exit_nonreduce
    and eax, 0x7fff                 /* prod */
    mov rdx, [rbp + F_FAST_PRODS]
    mov ecx, [rdx + rax*4]          /* fast_prods[prod] */
    mov edx, ecx
    shr edx, 15
    cmp edx, 2                      /* rhs_len == 1 && !has_reduce_action? */
    jne .Lft_chain_exit_multi
    cmp r11d, [rbp + F_SCRATCH1]
    jae .Lchain_nodes_full
    mov eax, ecx
    and eax, 0x3fff                 /* nonterm_idx */
    mov edx, r8d                    /* goto_base */
    add edx, eax                    /* goto_comb_idx */
    mov rsi, [rbp + F_GOTO_COMB]
    mov esi, [rsi + rdx*4]          /* goto_comb[idx] (overlaps node writes!) */
    add eax, [rbp + F_TERMINAL_COUNT] /* lhs */
    shr ecx, 14
    and ecx, 1                      /* is_named (ZERO symbol_flags load!) */
    or ecx, [rbp + F_SCRATCH0]
    mov rdx, r11
    shl rdx, 5
    add rdx, r13
    mov [rdx], eax
    mov [rdx + 4], ecx
    mov [rdx + 8], r9
    mov [rdx + 16], r10d
    mov [rdx + 20], r10d
    mov qword ptr [rdx + 24], -1
    mov rdx, r10
    shl rdx, 5
    mov [r13 + rdx + 28], r11d
    mov rax, r8
    shr rax, 32
    mov edx, esi
    shr edx, 16
    cmp edx, eax
    jne .Lchain_bad_table
    and esi, 0xffff
    mov r10d, r11d
    inc r11d
    jmp .Lft_unit_chain
.Lft_chain_exit_nonreduce:
    mov [rbp + F_NODE_COUNT], r11d
    mov [r14 + r15*8 - 8], esi
    mov [r14 + r15*8 - 4], r10d
    mov r9d, esi                    /* state for .Lft_action_high */
    mov r10d, eax
    and r10d, 0xffff
    cmp r10d, 0x4000
    jae .Lft_action_high
    mov dword ptr [rbp + F_SHIFT_SCOPE], 0
    jmp .Lshift_no_scope
.Lft_chain_exit_zero:
    mov [rbp + F_NODE_COUNT], r11d
    mov [r14 + r15*8 - 8], esi
    mov [r14 + r15*8 - 4], r10d
    mov r9d, esi                    /* state for .Lft_action_zero -> ABI5 */
    jmp .Lft_action_zero
.Lft_chain_exit_multi:
    mov [rbp + F_NODE_COUNT], r11d
    mov [r14 + r15*8 - 8], esi
    mov [r14 + r15*8 - 4], r10d
    mov r10d, eax
    jmp .Lft_reduce
.Lchain_nodes_full:
    mov [rbp + F_NODE_COUNT], r11d
    jmp .Lnodes_full
.Lchain_bad_table:
    mov [rbp + F_NODE_COUNT], r11d
    jmp .Lbad_table
.Lreduce_single_comb_ctx_flush:
    mov [rbp + F_NODE_COUNT], ecx
    mov [r14 + r15*8 - 8], esi
    mov [r14 + r15*8 - 4], r10d
.Lreduce_single_ctx:
    mov eax, [rbp + F_REDUCE_PROD]
    mov rdx, [rbp + F_CACHED_REDUCE_ACT]
    shl rax, 4
    mov rcx, [rdx + rax]
    or rcx, [rdx + rax + 8]
    jz .Lreduce_fast_next
    mov edi, [rbp + F_REDUCE_PROD]
    mov esi, r10d
    call .Lname_reduce_action
    cmp eax, -1
    je .Lreturn_status
    jmp .Laction

/* =========================================================================
 * Syntax Error, In-Place Ambiguity Checkpoint Rollback, and Recovery
 * ========================================================================= */
.Lsyntax_error:
    mov r9, [rbp + F_AMBIG_PTR]
    test r9, r9
    jz .Lsyntax_recover
    cmp dword ptr [r12], 4
    jb .Lsyntax_recover
    cmp dword ptr [r9 + 28], 0      /* fallback mode? */
    jnz .Lsyntax_recover
    cmp dword ptr [r9 + 16], 0      /* active_depth == 0? */
    jz .Lsyntax_recover

    /* Try O(rollback_distance) in-place checkpoint rollback before full restart. */
    mov ecx, [rbp + F_CP_COUNT]     /* cp_tail */
    cmp ecx, [rbp + F_CP_HEAD]
    je .Lsyntax_full_restart
    dec ecx
    mov esi, ecx
    and esi, 63
    shl rsi, 7
    add rsi, [rbp + F_CP_BASE_PTR]  /* rsi = top checkpoint */
    mov edx, [rbp + F_UNDO_COUNT]   /* current undo_seq */
    mov eax, [rbp + F_UNDO_HWM]
    cmp edx, eax
    cmova eax, edx
    mov [rbp + F_UNDO_HWM], eax
    xor r8d, r8d
    sub eax, 4096
    cmovbe eax, r8d                 /* valid_from = hwm.saturating_sub(4096) */
    mov edi, [rsi + 72]             /* saved undo_seq */
    cmp edi, eax
    jb .Lsyntax_full_restart
    mov eax, [r9 + 24]              /* attempts */
    cmp eax, [r9 + 20]              /* attempt_capacity */
    jae .Lambiguity_capacity
    inc eax
    mov [r9 + 24], eax

    mov r8d, [rsi + 8]              /* choice_idx */
    mov edx, [rsi + 12]             /* choice_count */
    inc r8d
    mov [rsi + 8], r8d
    lea eax, [r8d + 1]
    cmp eax, edx
    jae .Lrollback_cp_popped
    inc ecx                         /* keep checkpoint if more choices remain */
.Lrollback_cp_popped:
    mov [rbp + F_CP_COUNT], ecx
    mov eax, [rsi]                  /* decision_idx */
    mov rdx, [r9]                   /* decisions */
    mov [rdx + rax*8 + 4], r8d
    inc eax
    mov [r9 + 12], eax              /* decision_count */
    mov [r9 + 16], eax              /* active_depth */

    /* Unified LIFO undo loop: restores stack, node links, scopes, bindings, and mode frames. */
    mov edx, [rbp + F_UNDO_COUNT]   /* current undo_seq */
    mov r10d, [rsi + 24]            /* saved node_count */
    mov [rbp + F_NODE_COUNT], r10d
    mov r11, [rbp + F_UNDO_BASE_PTR]
.Lrollback_undo_loop:
    cmp edx, edi
    jbe .Lrollback_undo_done
    dec edx
    mov eax, edx
    and eax, 4095
    shl rax, 4
    add rax, r11
    mov r9d, [rax]                  /* tagged idx */
    test r9d, 0xe0000000
    jnz .Lrollback_undo_special
    mov r8d, [rax + 4]              /* state */
    mov [r14 + r9*8], r8d
    mov eax, [rax + 8]              /* node */
    mov [r14 + r9*8 + 4], eax
    cmp eax, r10d
    jae .Lrollback_undo_loop
    shl rax, 5
    mov qword ptr [r13 + rax + 24], -1
    jmp .Lrollback_undo_loop
.Lrollback_undo_special:
    mov ecx, r9d
    shr ecx, 29                     /* tag 1..6 */
    and r9d, 0x1fffffff             /* idx */
    cmp ecx, 1
    je .Lrollback_undo_scope
    cmp ecx, 2
    je .Lrollback_undo_bind_push
    cmp ecx, 3
    je .Lrollback_undo_bind_pop
    cmp ecx, 4
    je .Lrollback_undo_mode_lo
    cmp ecx, 5
    je .Lrollback_undo_mode_hi
    /* tag 6: UNDO_MODE_BODY */
    mov r8d, [rax + 4]
    mov [rbp + F_MODE_BODY_STARTS + r9*4], r8d
    jmp .Lrollback_undo_loop
.Lrollback_undo_scope:
    mov r8d, [rax + 4]
    mov rax, [rbp + F_NAMES_PTR]
    mov rax, [rax + 16]
    mov [rax + r9*4], r8d
    jmp .Lrollback_undo_loop
.Lrollback_undo_bind_push:
    mov rcx, [rbp + F_HASH_TABLE_PTR]
    test rcx, rcx
    jz .Lrollback_undo_loop
    mov rax, [rbp + F_NAMES_PTR]
    mov rax, [rax]                  /* bindings base */
    shl r9, 4
    add rax, r9
    mov r8d, [rax]                  /* start */
    mov r9d, [rax + 4]              /* end */
    mov eax, [rax + 12]             /* prev_idx */
    mov [rbp + F_SCRATCH0], rax
    mov rax, [rbx + 8]              /* source base */
    mov [rbp + F_SCRATCH1], rdx     /* preserve undo_seq */
    mov edx, r9d
    sub edx, r8d                    /* len */
    movzx r8d, byte ptr [rax + r8]
    dec r9d
    movzx r9d, byte ptr [rax + r9]
    xor r8d, edx
    shl r9d, 3
    xor r8d, r9d
    and r8d, 255
    mov eax, [rbp + F_SCRATCH0]
    mov [rcx + r8*4], eax
    mov rdx, [rbp + F_SCRATCH1]
    jmp .Lrollback_undo_loop
.Lrollback_undo_bind_pop:
    mov r8d, [rax + 4]              /* start */
    mov [rbp + F_SCRATCH0], r8
    mov r8d, [rax + 8]              /* end */
    mov [rbp + F_SCRATCH1], r8
    mov r8d, [rax + 12]             /* symbol */
    mov [rbp + F_SCRATCH2], r8
    mov rax, [rbp + F_NAMES_PTR]
    mov rax, [rax]                  /* bindings base */
    mov rcx, r9
    shl rcx, 4
    add rax, rcx                    /* &bindings[bind_idx] */
    mov r8d, [rbp + F_SCRATCH0]     /* start */
    mov [rax], r8d
    mov ecx, [rbp + F_SCRATCH1]     /* end */
    mov [rax + 4], ecx
    mov ecx, [rbp + F_SCRATCH2]     /* symbol */
    mov [rax + 8], ecx
    mov rcx, [rbp + F_HASH_TABLE_PTR]
    test rcx, rcx
    jz .Lrollback_undo_bind_pop_nohash
    push rdx                        /* preserve undo_seq */
    push r10                        /* preserve node_count */
    mov r10d, [rbp + F_SCRATCH1]    /* end */
    mov edx, r10d
    sub edx, r8d                    /* len */
    mov rcx, [rbx + 8]              /* source base */
    movzx r8d, byte ptr [rcx + r8]
    dec r10d
    movzx r10d, byte ptr [rcx + r10]
    xor r8d, edx
    shl r10d, 3
    xor r8d, r10d
    and r8d, 255
    mov rcx, [rbp + F_HASH_TABLE_PTR]
    mov edx, [rcx + r8*4]           /* old head */
    mov [rax + 12], edx
    mov [rcx + r8*4], r9d           /* hash_table[bucket] = bind_idx */
    pop r10
    pop rdx
    jmp .Lrollback_undo_loop
.Lrollback_undo_bind_pop_nohash:
    mov dword ptr [rax + 12], 0
    jmp .Lrollback_undo_loop
.Lrollback_undo_mode_lo:
    lea rcx, [r9 + r9*2]
    shl rcx, 3
    lea rcx, [rbp + F_MODE_FRAMES + rcx]
    mov r8d, [rax + 4]
    mov [rcx], r8d
    mov r8d, [rax + 8]
    mov [rcx + 4], r8d
    mov r8d, [rax + 12]
    mov [rcx + 8], r8d
    jmp .Lrollback_undo_loop
.Lrollback_undo_mode_hi:
    lea rcx, [r9 + r9*2]
    shl rcx, 3
    lea rcx, [rbp + F_MODE_FRAMES + rcx]
    mov r8d, [rax + 4]
    mov [rcx + 12], r8d
    mov r8d, [rax + 8]
    mov [rcx + 16], r8d
    mov r8d, [rax + 12]
    mov [rcx + 20], r8d
    jmp .Lrollback_undo_loop
.Lrollback_undo_done:
    mov ecx, [rbp + F_CP_COUNT]
    cmp ecx, [rbp + F_CP_HEAD]
    je .Lrollback_zero_undo
    mov [rbp + F_UNDO_COUNT], edi
    jmp .Lrollback_names
.Lrollback_zero_undo:
    mov dword ptr [rbp + F_CP_COUNT], 0
    mov dword ptr [rbp + F_CP_HEAD], 0
    mov dword ptr [rbp + F_UNDO_COUNT], 0
    mov dword ptr [rbp + F_UNDO_HWM], 0
    and dword ptr [rbp + F_RUNTIME_FLAGS], -129

.Lrollback_names:
    mov rdi, [rbp + F_NAMES_PTR]
    test rdi, rdi
    jz .Lrollback_modes
    mov ecx, [rsi + 64]             /* saved binding_count */
    mov r9d, [rsi + 68]             /* saved scope_count */
    mov [rdi + 12], ecx
    mov [rdi + 28], r9d

.Lrollback_modes:
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Lrollback_core
    mov edx, [rsi + 84]             /* saved mode_frame_idx */
    mov [rbp + F_MODE_FRAME_IDX], edx
    lea rax, [rdx + rdx*2]
    shl rax, 3
    lea rdi, [rbp + F_MODE_FRAMES]
    add rdi, rax
    mov rax, [rsi + 96]
    mov [rdi], rax
    mov rax, [rsi + 104]
    mov [rdi + 8], rax
    mov rax, [rsi + 112]
    mov [rdi + 16], rax
    mov eax, [rsi + 120]
    mov [rbp + F_MODE_BODY_STARTS + rdx*4], eax

.Lrollback_core:
    mov r15d, [rsi + 20]            /* stack_len */
    mov eax, [rsi + 28]
    mov [rbp + F_SRC_POS], eax
    mov ecx, [rsi + 32]             /* tok_idx */
    mov [rbp + F_TOK_IDX], ecx
    mov eax, [rsi + 36]             /* token_count */
    mov [rbx + 68], eax
    test ecx, ecx
    jz .Lrollback_snaps
    lea eax, [ecx - 1]
    shl rax, 4
    add rax, [rbx + 56]
    mov edx, [rsi + 88]
    mov [rax], edx
    mov edx, [rsi + 92]
    mov [rax + 8], edx

.Lrollback_snaps:
    /* Discard any prefix snapshots captured past rollback tok_idx (ecx). */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 64
    jz .Lrollback_snaps_done
    mov rdi, [rbp + F_RESUME_PTR]
    test rdi, rdi
    jz .Lrollback_snaps_done
    mov edx, [rdi + 12]             /* snap_count */
    test edx, edx
    jz .Lrollback_snaps_done
    mov r10, [rdi]                  /* snaps base */
.Lrollback_snaps_loop:
    lea eax, [edx - 1]
    imul r11, rax, 640
    mov r9d, [r10 + r11 + 4]        /* snap.tok_idx */
    cmp r9d, ecx
    jbe .Lrollback_snaps_store
    mov edx, eax
    test edx, edx
    jnz .Lrollback_snaps_loop
    mov dword ptr [rdi + 12], 0
    mov eax, [rdi + 16]             /* capture_stride */
    mov [rdi + 20], eax
    mov [rbp + F_NEXT_CAPTURE_TOK], eax
    jmp .Lrollback_snaps_done
.Lrollback_snaps_store:
    mov [rdi + 12], edx
    add r9d, [rdi + 16]
    mov [rdi + 20], r9d
    mov [rbp + F_NEXT_CAPTURE_TOK], r9d

.Lrollback_snaps_done:
    mov eax, [rsi + 40]
    mov [rbp + F_TOK_SYM], eax
    mov eax, [rsi + 44]
    mov [rbp + F_TOK_START], eax
    mov eax, [rsi + 48]
    mov [rbp + F_TOK_END], eax
    mov eax, [rsi + 52]
    mov [rbp + F_CLASSIFIED_SYM], eax
    mov eax, [rsi + 76]
    mov [rbx + 76], eax
    mov eax, [rsi + 80]
    mov [rbx + 92], eax
    mov r9, [rsi + 56]              /* action_idx */
    mov eax, [rsi + 16]             /* first_choice */
    add eax, [rsi + 8]              /* + new choice_idx */
    mov rdx, [r12 + 168]            /* choices */
    mov r10d, [rdx + rax*4]
    jmp .Laction_ready

.Lsyntax_full_restart:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 32
    jnz .Lresume_fallback
    mov eax, 11
    jmp .Lstore_status

.Lsyntax_recover:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 32
    jnz .Lresume_fallback
    mov edi, 1
    mov esi, 7
    mov edx, [rbp + F_TOK_START]
    mov ecx, [rbp + F_TOK_END]
    call .Lnew_node
    cmp eax, -1
    je .Lreturn_status
    call .Lrecord_error
    cmp dword ptr [rbp + F_TOK_SYM], 0
    jnz .Lconsume
    mov edi, [r12 + 28]             /* start_symbol */
    mov esi, 7
    xor edx, edx
    mov ecx, [rbp + F_SOURCE_LEN]
    call .Lnew_node
    cmp eax, -1
    je .Lreturn_status
    jmp .Lfinish

/* =========================================================================
 * Accept & Orphan Attachment
 * ========================================================================= */
.Laccept:
    mov rax, [rbp + F_NAMES_PTR]
    test rax, rax
    jz .Laccept_names_valid
    cmp dword ptr [rbx + 76], 0     /* error_count */
    jnz .Laccept_names_valid
    cmp dword ptr [rax + 28], 1     /* scope_count */
    jne .Lbad_table
.Laccept_names_valid:
    cmp dword ptr [rbp + F_TOK_SYM], 0
    jnz .Lbad_table
    cmp r15d, 2
    jne .Lbad_table
    mov eax, [r14 + 12]             /* stack[1].node */
    cmp eax, [rbp + F_NODE_COUNT]
    jae .Lbad_table
    mov rcx, rax
    shl rcx, 5
    mov edx, [r13 + rcx]
    cmp edx, [r12 + 28]             /* start_symbol */
    jne .Lbad_table

.Lfinish:
    /* eax = root node id */
    mov [rbx + 72], eax
    mov r8d, eax                    /* r8d = root */
    mov rcx, rax
    shl rcx, 5
    add rcx, r13
    mov dword ptr [rcx + 8], 0
    mov edx, [rbp + F_SOURCE_LEN]
    mov [rcx + 12], edx
    cmp dword ptr [rbx + 76], 0
    jz .Lsuccess
    or dword ptr [rcx + 4], 4

    /* Attach incomplete roots first (pass 0), then diagnostics (pass 1).
     * Registers:
     *   r8d  = root
     *   r9d  = orphan cursor (0..node_count)
     *   r10d = pass (0 or 1)
     *   r11d = cached container node id
     *   [rbp + F_SCRATCH0] = node_count limit */
    mov eax, [rbp + F_NODE_COUNT]
    mov [rbp + F_SCRATCH0], eax
    mov [rbp + F_LEX_START], r15d   /* preserve stack_len (r15 is scratch in .Lorphans) */
    mov dword ptr [rbp + F_CP_COUNT], -1    /* cached_parent */
    mov dword ptr [rbp + F_UNDO_COUNT], -1  /* cached_child */
    xor r9d, r9d
    xor r10d, r10d
    mov r11d, r8d
.Lorphans:
    cmp r9d, [rbp + F_SCRATCH0]
    jae .Lorphan_pass
    cmp r9d, r8d
    je .Lnext_orphan
    mov rsi, r9
    shl rsi, 5
    add rsi, r13                    /* rsi = orphan node ptr */
    cmp dword ptr [rsi + 28], -1
    jne .Lnext_orphan
    xor eax, eax
    cmp dword ptr [rsi], 1
    sete al
    cmp eax, r10d
    jne .Lnext_orphan
    mov edx, [rsi + 8]              /* edx = orphan start */
    mov ecx, [rsi + 12]             /* ecx = orphan end */
    mov edi, r8d                    /* edi = container id */
    mov rax, rdi
    shl rax, 5
    add rax, r13                    /* rax = container ptr */
    test r10d, r10d
    jz .Lorphan_container
    mov edi, r11d
.Lorphan_cached_container:
    mov rax, rdi
    shl rax, 5
    add rax, r13
    cmp [rax + 8], edx
    ja .Lorphan_cached_parent
    cmp [rax + 12], ecx
    jae .Lorphan_container
.Lorphan_cached_parent:
    mov edi, [rax + 28]
    cmp edi, -1
    jne .Lorphan_cached_container
    mov edi, r8d
    mov rax, rdi
    shl rax, 5
    add rax, r13
.Lorphan_container:
    mov eax, [rax + 20]             /* last_child */
    cmp eax, -1
    je .Lorphan_attach_reload
    mov [rbp + F_SCRATCH1], rax
    shl rax, 5
    mov eax, [r13 + rax + 12]       /* last_child.end */
    cmp eax, edx
    jb .Lorphan_attach_reload
    ja .Lorphan_search
    cmp edx, ecx
    jb .Lorphan_attach_reload
.Lorphan_search:
    mov rax, rdi
    shl rax, 5
    mov eax, [r13 + rax + 16]       /* first_child */
    test r10d, r10d
    jz .Lorphan_descend
    cmp [rbp + F_CP_COUNT], edi
    jne .Lorphan_descend
    mov r15d, [rbp + F_UNDO_COUNT]
    cmp r15d, -1
    je .Lorphan_descend
    mov [rbp + F_ACTION_IDX], r15
    shl r15, 5
    cmp [r13 + r15 + 8], edx
    jae .Lorphan_descend
    mov eax, [rbp + F_ACTION_IDX]
.Lorphan_descend:
    cmp eax, -1
    je .Lorphan_attach_reload
    mov [rbp + F_SCRATCH1], rax     /* child id */
    shl rax, 5
    add rax, r13                    /* child ptr */
    cmp [rax + 8], edx
    ja .Lorphan_attach_reload
    mov [rbp + F_SCRATCH2], rax     /* child ptr */
    mov eax, [rax]                  /* child.symbol */
    cmp eax, [rbp + F_TERMINAL_COUNT]
    jb .Lorphan_descend_next
    mov rax, [rbp + F_SCRATCH2]
    cmp [rax + 12], ecx
    jb .Lorphan_descend_next
    mov edi, [rbp + F_SCRATCH1]
    jmp .Lorphan_container
.Lorphan_descend_next:
    mov rax, [rbp + F_SCRATCH2]
    mov eax, [rax + 24]
    jmp .Lorphan_descend

.Lorphan_attach_reload:
    mov rax, rdi
    shl rax, 5
    add rax, r13                    /* rax = container ptr */
    mov r11d, edi                   /* update cached container */
    mov [rsi + 28], edi             /* orphan.parent = container */
    mov [rbp + F_SCRATCH1], rax     /* save container ptr */
    /* Propagate NODE_HAS_ERROR up ancestors. */
    mov eax, edi
.Lorphan_error_flags:
    shl rax, 5
    test dword ptr [r13 + rax + 4], 4
    jnz .Lorphan_insert
    or dword ptr [r13 + rax + 4], 4
    mov eax, [r13 + rax + 28]
    cmp eax, -1
    jne .Lorphan_error_flags
.Lorphan_insert:
    mov rax, [rbp + F_SCRATCH1]     /* container ptr */
    mov edi, [rax + 20]             /* prev = last_child */
    cmp edi, -1
    je .Lorphan_insert_head
    mov [rbp + F_SCRATCH2], rdi
    shl rdi, 5
    cmp [r13 + rdi + 8], edx
    jb .Lorphan_append
    ja .Lorphan_insert_head
    cmp [r13 + rdi + 12], ecx
    jbe .Lorphan_append
.Lorphan_insert_head:
    mov [rbp + F_SCRATCH2], r11     /* save cached container temporarily */
    mov r11d, [rax + 16]            /* cur = first_child */
    mov edi, -1                     /* prev = NONE */
    test r10d, r10d
    jz .Linsert_orphan
    mov r15d, [rbp + F_SCRATCH2]
    cmp [rbp + F_CP_COUNT], r15d
    jne .Linsert_orphan
    mov r15d, [rbp + F_UNDO_COUNT]
    cmp r15d, -1
    je .Linsert_orphan
    mov [rbp + F_ACTION_IDX], r15
    shl r15, 5
    cmp [r13 + r15 + 8], edx
    jae .Linsert_orphan
    mov edi, [rbp + F_ACTION_IDX]
    mov r11d, [r13 + r15 + 24]
.Linsert_orphan:
    cmp r11d, -1
    je .Lorphan_position
    mov [rbp + F_ACTION_IDX], r11   /* cur id */
    shl r11, 5
    cmp [r13 + r11 + 8], edx
    ja .Lorphan_position_reload
    jb .Lorphan_insert_next
    cmp [r13 + r11 + 12], ecx
    ja .Lorphan_position_reload
.Lorphan_insert_next:
    mov edi, [rbp + F_ACTION_IDX]
    mov r11d, [r13 + r11 + 24]
    jmp .Linsert_orphan
.Lorphan_position_reload:
    mov r11d, [rbp + F_ACTION_IDX]
    jmp .Lorphan_position
.Lorphan_append:
    mov edi, [rbp + F_SCRATCH2]     /* prev = last_child */
    mov [rbp + F_SCRATCH2], r11     /* save cached container */
    mov r11d, -1                    /* cur = NONE */
.Lorphan_position:
    /* r11d = next sibling, edi = prev sibling, rax = container ptr, rsi = orphan ptr */
    mov [rsi + 24], r11d
    cmp edi, -1
    jne .Lorphan_after
    mov [rax + 16], r9d
    jmp .Lorphan_tail
.Lorphan_after:
    shl rdi, 5
    mov [r13 + rdi + 24], r9d
.Lorphan_tail:
    cmp r11d, -1
    jne .Lorphan_restore_cache
    mov [rax + 20], r9d
.Lorphan_restore_cache:
    mov r11d, [rbp + F_SCRATCH2]
    test r10d, r10d
    jz .Lnext_orphan
    mov [rbp + F_CP_COUNT], r11d
    mov [rbp + F_UNDO_COUNT], r9d
.Lnext_orphan:
    inc r9d
    jmp .Lorphans
.Lorphan_pass:
    test r10d, r10d
    jnz .Lorphan_done
    mov r10d, 1
    xor r9d, r9d
    mov r11d, r8d
    jmp .Lorphans
.Lorphan_done:
    mov r15d, [rbp + F_LEX_START]
    jmp .Lsuccess

/* =========================================================================
 * Status Returns & Epilogue
 * ========================================================================= */
.Lsuccess:
    xor eax, eax
    jmp .Lstore_status
.Lbad_abi:
    mov eax, 1
    jmp .Lstore_status
.Lbad_argument:
    mov eax, 2
    jmp .Lstore_status
.Lnodes_full:
    mov eax, 3
    jmp .Lstore_status
.Lstack_full:
    mov eax, 4
    jmp .Lstore_status
.Lbad_table:
    mov eax, 6
    jmp .Lstore_status
.Lambiguity_capacity:
    mov eax, 10
    jmp .Lstore_status
.Lresume_fallback:
    mov eax, 12
.Lstore_status:
    mov [rbx + 80], eax
.Lreturn_status:
    mov eax, [rbp + F_NODE_COUNT]
    mov [rbx + 36], eax
    mov [rbx + 52], r15d
    mov eax, [rbx + 80]
    lea rsp, [rbp - 40]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
.Lnull_argument:
    mov eax, 2
    ret

/* =========================================================================
 * Cold Out-of-Line Prefix Snapshot Capture (640B stride, zero token scans)
 * ========================================================================= */
.Ltry_capture:
    mov eax, [rbp + F_SRC_POS]
    cmp eax, [rbp + F_SOURCE_LEN]
    jae .Lconsume_fetch
    cmp dword ptr [rbx + 76], 0     /* error_count */
    jnz .Lcap_disable
    cmp r15d, 64
    ja .Lconsume_fetch
    mov r9, [rbp + F_RESUME_PTR]
    mov eax, [r9 + 8]               /* snap_cap */
    mov ecx, [r9 + 12]              /* snap_count */
    cmp ecx, eax
    jae .Lcap_disable
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Lcap_check_layout
    cmp dword ptr [rbp + F_MODE_FRAME_IDX], 0
    jnz .Lconsume_fetch
    cmp dword ptr [rbp + F_MODE_FRAMES + 20], 0 /* frame[0].delimiter_state */
    jnz .Lconsume_fetch
.Lcap_check_layout:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jz .Lcap_check_context
    cmp dword ptr [rbp + F_LAYOUT_PENDING], 0
    jnz .Lconsume_fetch
    cmp dword ptr [rbp + F_LAYOUT_DEPTH], 7
    ja .Lconsume_fetch
.Lcap_check_context:
    xor edx, edx                    /* binding_count */
    xor r8d, r8d                    /* decision_count */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 2
    jz .Lcap_check_ambiguity
    mov rax, [rbp + F_NAMES_PTR]
    cmp dword ptr [rax + 28], 1     /* scope_count */
    jne .Lconsume_fetch
    mov edx, [rax + 12]             /* binding_count */
.Lcap_check_ambiguity:
    mov rax, [rbp + F_AMBIG_PTR]
    test rax, rax
    jz .Lcap_write
    mov r8d, [rax + 16]             /* active_depth */
.Lcap_write:
    imul rsi, rcx, 640
    add rsi, [r9]                   /* rsi = snap_ptr */
    mov eax, [rbp + F_SRC_POS]
    mov [rsi], eax
    mov edi, [rbp + F_TOK_IDX]
    mov [rsi + 4], edi
    mov eax, [rbp + F_NODE_COUNT]
    mov [rsi + 8], eax
    mov [rsi + 12], r15d
    mov [rsi + 16], edx
    mov [rsi + 20], r8d
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jz .Lcap_write_mode
    mov eax, [rbp + F_LAYOUT_DEPTH]
    mov [rsi + 24], eax
    mov eax, [rbp + F_LAYOUT_BRACKETS]
    mov [rsi + 28], eax
    mov eax, [rbp + F_LAYOUT_LINE_START]
    mov [rsi + 32], eax
    mov eax, [rbp + F_LAYOUT_AT_LINE]
    mov [rsi + 36], eax
    movdqa xmm0, [rbp + F_LAYOUT_INDENTS]
    movdqu [rsi + 40], xmm0
    movdqa xmm0, [rbp + F_LAYOUT_INDENTS + 16]
    movdqu [rsi + 56], xmm0
.Lcap_write_mode:
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Lcap_copy_stack
    mov rax, [rbp + F_MODE_FRAMES]
    mov [rsi + 72], rax
    mov rax, [rbp + F_MODE_FRAMES + 8]
    mov [rsi + 80], rax
    mov rax, [rbp + F_MODE_FRAMES + 16]
    mov [rsi + 88], rax
    mov eax, [rbp + F_MODE_BODY_STARTS]
    mov [rsi + 96], eax
.Lcap_copy_stack:
    lea rdx, [rsi + 128]
    xor eax, eax
.Lcap_stack_loop:
    mov r8, [r14 + rax*8]
    mov [rdx + rax*8], r8
    inc eax
    cmp eax, r15d
    jb .Lcap_stack_loop
    inc ecx
    mov [r9 + 12], ecx              /* snap_count += 1 */
    add edi, [r9 + 16]              /* next_capture_tok = tok_idx + stride */
    mov [r9 + 20], edi
    mov [rbp + F_NEXT_CAPTURE_TOK], edi
    jmp .Lconsume_fetch
.Lcap_disable:
    mov dword ptr [rbp + F_NEXT_CAPTURE_TOK], -1
    jmp .Lconsume_fetch

/* =========================================================================
 * O(1) Hash-Indexed Name Classification
 * Input: edi = raw symbol. Output: eax = classified symbol (-1 on error).
 * ========================================================================= */
.Lclassify_name:
    mov eax, edi
    mov ecx, [rbp + F_CLASSIFIER_COUNT]
    test ecx, ecx
    jz .Lname_unchanged
    mov rdx, [r12 + 120]            /* classifiers */
.Lname_candidate:
    cmp [rdx], eax
    je .Lname_candidate_found
    add rdx, 4
    dec ecx
    jnz .Lname_candidate
.Lname_unchanged:
    ret
.Lname_candidate_found:
    mov r8d, [rbp + F_TOK_START]
    mov r9d, [rbp + F_TOK_END]
    cmp r8d, r9d
    jae .Lname_invalid
    cmp r9d, [rbp + F_SOURCE_LEN]
    ja .Lname_invalid
    mov rcx, [rbp + F_NAMES_PTR]
    cmp dword ptr [rcx + 12], 0     /* binding_count */
    jz .Lname_unchanged
    mov r10, [rcx]                  /* bindings base */
    mov r11, [rbx + 8]              /* source base */
    sub r9d, r8d                    /* r9d = tok_len */
    movzx edx, byte ptr [r11 + r8]  /* src[start] */
    lea ecx, [r8d + r9d - 1]
    movzx ecx, byte ptr [r11 + rcx] /* src[end - 1] */
    xor edx, r9d
    shl ecx, 3
    xor edx, ecx
    and edx, 255
    mov rcx, [rbp + F_HASH_TABLE_PTR]
    mov ecx, [rcx + rdx*4]          /* head binding idx */
.Lname_binding_next:
    cmp ecx, -1
    je .Lname_unchanged
    mov rsi, rcx
    shl rsi, 4
    add rsi, r10                    /* rsi = &bindings[idx] */
    mov edx, [rsi]                  /* b.start */
    mov edi, [rsi + 4]              /* b.end */
    sub edi, edx                    /* b.len */
    cmp edi, r9d
    jne .Lname_binding_step
    lea rdx, [r11 + rdx]            /* b ptr */
    lea rcx, [r11 + r8]             /* tok ptr */
    cmp edi, 8
    jb .Lname_compare_byte
.Lname_compare_8:
    mov rax, [rdx]
    cmp rax, [rcx]
    jne .Lname_binding_step_restore
    add rdx, 8
    add rcx, 8
    sub edi, 8
    jz .Lname_binding_hit
    cmp edi, 8
    jae .Lname_compare_8
.Lname_compare_byte:
    movzx eax, byte ptr [rdx]
    cmp al, byte ptr [rcx]
    jne .Lname_binding_step_restore
    inc rdx
    inc rcx
    dec edi
    jnz .Lname_compare_byte
.Lname_binding_hit:
    mov eax, [rsi + 8]
    ret
.Lname_binding_step_restore:
    mov eax, [rbp + F_TOK_SYM]
.Lname_binding_step:
    mov ecx, [rsi + 12]
    jmp .Lname_binding_next

/* =========================================================================
 * Reduction Name Actions & Scope Actions
 * ========================================================================= */
/* Input: edi = production index, esi = reduced node id. Output: eax = 0 or -1. */
.Lname_reduce_action:
    mov rax, [rbp + F_CACHED_REDUCE_ACT]
    mov rcx, rdi
    shl rcx, 4
    add rcx, rax
    mov edx, [rcx]                  /* operation */
    mov r8d, [rcx + 4]              /* child_index */
    mov r9d, [rcx + 8]              /* symbol */
    mov r10d, [rcx + 12]            /* count */
    test edx, edx
    jnz .Lname_reduce_present
    or r8d, r9d
    or r8d, r10d
    jnz .Lname_invalid
    xor eax, eax
    ret
.Lname_reduce_present:
    cmp edx, 2
    je .Lname_reduce_pop
    cmp edx, 1
    jne .Lname_invalid
    test r10d, r10d
    jnz .Lname_invalid
    cmp r9d, 2
    jb .Lname_invalid
    cmp r9d, [rbp + F_TERMINAL_COUNT]
    jae .Lname_invalid
    mov rax, [rbp + F_SYMBOL_FLAGS]
    test dword ptr [rax + r9*4], 2  /* SYMBOL_SKIP */
    jnz .Lname_invalid
    mov rax, [rbp + F_CACHED_PRODS]
    cmp r8d, [rax + rdi*8 + 4]      /* child_index >= rhs_len */
    jae .Lname_invalid
    cmp esi, [rbp + F_NODE_COUNT]
    jae .Lname_invalid
    mov rax, rsi
    shl rax, 5
    mov eax, [r13 + rax + 16]       /* first_child */
.Lname_child:
    cmp eax, esi
    jae .Lname_invalid
    shl rax, 5
    add rax, r13
    test r8d, r8d
    jz .Lname_child_found
    mov eax, [rax + 24]             /* next_sibling */
    dec r8d
    jmp .Lname_child
.Lname_child_found:
    mov r8d, [rax + 8]              /* start_byte */
    mov r10d, [rax + 12]            /* end_byte */
    cmp r8d, r10d
    jae .Lname_invalid
    cmp r10d, [rbp + F_SOURCE_LEN]
    ja .Lname_invalid
    mov rsi, [rbp + F_NAMES_PTR]
    mov ecx, [rsi + 12]             /* binding_count */
    cmp ecx, [rsi + 8]              /* binding_capacity */
    jae .Lname_bindings_full
    mov rdx, rcx
    shl rdx, 4
    add rdx, [rsi]                  /* &bindings[binding_count] */
    mov rdi, [rbp + F_HASH_TABLE_PTR]
    test rdi, rdi
    jz .Lname_bind_no_hash
    mov r11, [rbx + 8]              /* source */
    mov eax, r10d
    sub eax, r8d                    /* len */
    movzx r11d, byte ptr [r11 + r8] /* src[start] */
    xor eax, r11d
    mov r11, [rbx + 8]
    lea edi, [r10d - 1]
    movzx edi, byte ptr [r11 + rdi] /* src[end - 1] */
    shl edi, 3
    xor eax, edi
    and eax, 255
    mov rdi, [rbp + F_HASH_TABLE_PTR]
    mov r11d, [rdi + rax*4]
    mov [rdx], r8d
    mov [rdx + 4], r10d
    mov [rdx + 8], r9d
    mov [rdx + 12], r11d
    mov [rdi + rax*4], ecx
    jmp .Lname_bind_done
.Lname_bind_no_hash:
    mov [rdx], r8d
    mov [rdx + 4], r10d
    mov [rdx + 8], r9d
    mov dword ptr [rdx + 12], 0
.Lname_bind_done:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 128
    jz .Lname_bind_finish
    mov eax, [rbp + F_UNDO_COUNT]
    mov r8d, eax
    and r8d, 4095
    shl r8, 4
    add r8, [rbp + F_UNDO_BASE_PTR]
    mov edx, ecx
    or edx, 0x40000000              /* tag 2: UNDO_BIND_PUSH */
    mov [r8], edx
    inc eax
    mov [rbp + F_UNDO_COUNT], eax
.Lname_bind_finish:
    inc ecx
    mov [rsi + 12], ecx
    xor eax, eax
    ret
.Lname_reduce_pop:
    or r8d, r9d
    jnz .Lname_invalid
    test r10d, r10d
    jz .Lname_invalid
    mov eax, r10d
    shr eax, 16
    jnz .Lname_invalid
    mov edi, r10d
    /* fall through to .Lname_scope_action */

/* Input: edi = packed scope action (low 16 pop, high 16 push). Output: eax = 0 or -1. */
.Lname_scope_action:
    mov ecx, edi
    and ecx, 0xffff                 /* ecx = pop_count */
    mov edx, edi
    shr edx, 16                     /* edx = push_count */
    mov rsi, [rbp + F_NAMES_PTR]
    mov eax, [rsi + 28]             /* scope_count */
    cmp ecx, eax
    jae .Lname_invalid
    sub eax, ecx                    /* eax = after_pop */
    mov r8d, eax
    add r8d, edx                    /* r8d = new_scope_count */
    jc .Lname_scopes_full
    cmp r8d, [rsi + 24]             /* scope_capacity */
    ja .Lname_scopes_full
    mov r9, [rsi + 16]              /* scopes */
    mov r10d, [rsi + 12]            /* binding_count */
    test ecx, ecx
    jz .Lname_scope_push
    mov r11d, [r9 + rax*4]          /* target binding_count */
    cmp r11d, r10d
    ja .Lname_invalid
    /* Unlink popped bindings in LIFO order and log UNDO_BIND_POP when cp_active. */
    mov [rbp + F_SCRATCH0], rax     /* save after_pop */
    mov [rbp + F_SCRATCH1], r8      /* save new_scope_count */
    mov [rbp + F_SCRATCH2], r9      /* save scopes ptr */
    lea edx, [eax + ecx]            /* old scope_count */
    mov [rbp + F_ACTION_IDX], rdx   /* temp save old scope_count */
    cmp r10d, r11d
    jbe .Lname_scope_undo_scopes
    mov rdi, [rbp + F_HASH_TABLE_PTR]
    mov r8, [rsi]                   /* bindings base */
    mov r9, [rbx + 8]               /* source base */
.Lname_scope_unlink:
    dec r10d
    mov rax, r10
    shl rax, 4
    add rax, r8
    test dword ptr [rbp + F_RUNTIME_FLAGS], 128
    jz .Lname_scope_unlink_hash
    push rax
    mov ecx, [rbp + F_UNDO_COUNT]
    mov edx, ecx
    and edx, 4095
    shl rdx, 4
    add rdx, [rbp + F_UNDO_BASE_PTR]
    mov eax, r10d
    or eax, 0x60000000              /* tag 3: UNDO_BIND_POP */
    mov [rdx], eax
    pop rax
    push rcx
    mov ecx, [rax]                  /* start */
    mov [rdx + 4], ecx
    mov ecx, [rax + 4]              /* end */
    mov [rdx + 8], ecx
    mov ecx, [rax + 8]              /* symbol */
    mov [rdx + 12], ecx
    pop rcx
    inc ecx
    mov [rbp + F_UNDO_COUNT], ecx
.Lname_scope_unlink_hash:
    test rdi, rdi
    jz .Lname_scope_unlink_next
    mov ecx, [rax]                  /* start */
    mov edx, [rax + 4]              /* end */
    mov eax, [rax + 12]             /* save prev_idx (32-bit, avoids 4B OOB read) */
    push rax
    mov eax, edx
    sub eax, ecx                    /* len */
    movzx ecx, byte ptr [r9 + rcx]
    dec edx
    movzx edx, byte ptr [r9 + rdx]
    xor ecx, eax
    shl edx, 3
    xor ecx, edx
    and ecx, 255
    pop rax
    mov [rdi + rcx*4], eax
.Lname_scope_unlink_next:
    cmp r10d, r11d
    ja .Lname_scope_unlink
.Lname_scope_undo_scopes:
    mov rax, [rbp + F_SCRATCH0]     /* after_pop */
    mov r8,  [rbp + F_SCRATCH1]     /* new_scope_count */
    mov r9,  [rbp + F_SCRATCH2]     /* scopes ptr */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 128
    jz .Lname_scope_apply_pop
    mov ecx, [rbp + F_ACTION_IDX]   /* old scope_count */
    mov edx, [rbp + F_UNDO_COUNT]
    mov rdi, [rbp + F_UNDO_BASE_PTR]
.Lname_scope_undo_loop:
    dec ecx
    mov r10d, edx
    and r10d, 4095
    shl r10, 4
    add r10, rdi
    mov [r10], ecx
    or dword ptr [r10], 0x20000000  /* tag 1: UNDO_SCOPE_POP */
    mov [rbp + F_SCRATCH0], rax
    mov eax, [r9 + rcx*4]
    mov [r10 + 4], eax
    mov rax, [rbp + F_SCRATCH0]
    inc edx
    cmp ecx, eax
    ja .Lname_scope_undo_loop
    mov [rbp + F_UNDO_COUNT], edx
.Lname_scope_apply_pop:
    mov r10d, r11d
    mov [rsi + 12], r10d
.Lname_scope_push:
    cmp eax, r8d
    jae .Lname_scope_done
    mov [r9 + rax*4], r10d
    inc eax
    jmp .Lname_scope_push
.Lname_scope_done:
    mov [rsi + 28], r8d
    xor eax, eax
    ret
.Lname_invalid:
    mov eax, 6
    jmp .Lname_error
.Lname_bindings_full:
    mov eax, 8
    jmp .Lname_error
.Lname_scopes_full:
    mov eax, 9
.Lname_error:
    mov [rbx + 80], eax
    mov eax, -1
    ret

/* =========================================================================
 * Record Error & Allocate Node Helpers
 * ========================================================================= */
/* Preserves all registers except r11d. */
.Lrecord_error:
    inc dword ptr [rbx + 76]
    mov r11d, [rbp + F_TOK_START]
    mov [rbx + 92], r11d
    ret

/* Input: edi=sym, esi=flags, edx=start, ecx=end. Output: eax=node_id or -1. */
.Lnew_node:
    mov eax, [rbp + F_NODE_COUNT]
    cmp eax, [rbx + 32]
    jae .Lnew_node_full
    mov r8, rax
    shl r8, 5
    add r8, r13
    mov [r8], edi
    mov [r8 + 4], esi
    mov [r8 + 8], edx
    mov [r8 + 12], ecx
    mov qword ptr [r8 + 16], -1
    mov qword ptr [r8 + 24], -1
    lea r9d, [eax + 1]
    mov [rbp + F_NODE_COUNT], r9d
    ret
.Lnew_node_full:
    mov dword ptr [rbx + 80], 3
    mov eax, -1
    ret

/* =========================================================================
 * Lexer & Mode Engine
 * Output: eax = symbol (-1 on error), edx = start_byte, ecx = end_byte.
 * ========================================================================= */
.p2align 4
.Lnext_token:
    mov esi, [rbp + F_SRC_POS]
    cmp esi, [rbp + F_SOURCE_LEN]
    jae .Llex_eof
    mov edi, [rbp + F_TOK_IDX]
    cmp edi, [rbx + 68]             /* token_count */
    jae .Llex_scan
    /* Cache hit */
    mov rax, rdi
    shl rax, 4
    add rax, [rbx + 56]
    mov edx, [rax + 4]              /* start */
    mov ecx, [rax + 8]              /* end */
    cmp edx, esi
    jne .Llex_bad_table
    cmp ecx, edx
    jbe .Llex_bad_table
    cmp ecx, [rbp + F_SOURCE_LEN]
    ja .Llex_bad_table
    mov eax, [rax]                  /* symbol */
    inc dword ptr [rbx + 88]        /* reused_tokens */
    jmp .Llex_deliver

.Llex_scan:
    mov [rbp + F_DYN_LOOKAHEAD_HI], esi
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Llex_dfa
    mov eax, [rbp + F_MODE_FRAME_IDX]
    lea rcx, [rax + rax*2]
    shl rcx, 3
    lea rcx, [rbp + F_MODE_FRAMES + rcx]
    cmp dword ptr [rcx + 20], 2     /* delimiter_state == 2 (body active) */
    jne .Llex_dfa
    mov r8, [rbx + 8]               /* source */
    test esi, esi
    jz .Llex_delimiter_line
    cmp byte ptr [r8 + rsi - 1], 10
    je .Llex_delimiter_line
    cmp esi, [rbp + F_MODE_BODY_STARTS + rax*4]
    jne .Llex_dfa
.Llex_delimiter_line:
    mov edx, [rcx + 8]              /* delim start */
    mov edi, [rcx + 12]             /* delim end */
    mov r9d, [rcx + 16]             /* packed target/flags */
    mov r10d, esi                   /* r10 = scan pos */
    mov r11d, [rbp + F_SOURCE_LEN]
    test r9d, 0x08000000            /* CAPTURE_VALIDATE_INDENT (bit 27) */
    jnz .Llex_delimiter_indent_start
    test r9d, 0x10000000            /* CAPTURE_STRIP_WHITESPACE (bit 28) */
    jnz .Llex_delimiter_ws
    test r9d, 0x02000000            /* CAPTURE_STRIP_TABS (bit 25) */
    jz .Llex_delimiter_compare
.Llex_delimiter_tabs:
    cmp r10d, r11d
    jae .Llex_delimiter_miss
    movzx eax, byte ptr [r8 + r10]
    lea ecx, [r10d + 1]
    mov [rbp + F_DYN_LOOKAHEAD_HI], ecx
    cmp eax, 9
    jne .Llex_delimiter_compare
    mov r10d, ecx
    jmp .Llex_delimiter_tabs
.Llex_delimiter_ws:
    cmp r10d, r11d
    jae .Llex_delimiter_miss
    movzx eax, byte ptr [r8 + r10]
    lea ecx, [r10d + 1]
    mov [rbp + F_DYN_LOOKAHEAD_HI], ecx
    cmp eax, 32
    je .Llex_delimiter_ws_next
    cmp eax, 9
    jne .Llex_delimiter_compare
.Llex_delimiter_ws_next:
    mov r10d, ecx
    jmp .Llex_delimiter_ws
.Llex_delimiter_indent_start:
    xor ecx, ecx                    /* indent byte kind (0, 32, or 9) */
    mov dword ptr [rbp + F_SCRATCH0], 0 /* mixed flag */
.Llex_delimiter_indent:
    cmp r10d, r11d
    jae .Llex_delimiter_miss
    movzx eax, byte ptr [r8 + r10]
    lea esi, [r10d + 1]
    mov [rbp + F_DYN_LOOKAHEAD_HI], esi
    cmp eax, 32
    je .Llex_delimiter_indent_byte
    cmp eax, 9
    jne .Llex_delimiter_indent_end
.Llex_delimiter_indent_byte:
    test ecx, ecx
    jz .Llex_delimiter_indent_kind
    cmp ecx, eax
    je .Llex_delimiter_indent_kind
    mov dword ptr [rbp + F_SCRATCH0], 1
.Llex_delimiter_indent_kind:
    mov ecx, eax
    mov r10d, esi
    jmp .Llex_delimiter_indent
.Llex_delimiter_indent_end:
    mov esi, r10d
    sub esi, [rbp + F_SRC_POS]      /* esi = indent width */
    mov [rbp + F_SCRATCH1], rcx     /* save indent byte kind */
    mov [rbp + F_SCRATCH2], rsi     /* save indent width */
.Llex_delimiter_compare:
    cmp edx, edi
    jae .Llex_delimiter_tail
    cmp r10d, r11d
    jae .Llex_delimiter_miss
    movzx eax, byte ptr [r8 + rdx]
    movzx ecx, byte ptr [r8 + r10]
    inc r10d
    mov [rbp + F_DYN_LOOKAHEAD_HI], r10d
    inc edx
    cmp eax, ecx
    jne .Llex_delimiter_miss
    jmp .Llex_delimiter_compare
.Llex_delimiter_tail:
    mov edx, r10d                   /* edx = match end */
    cmp r10d, r11d
    jae .Llex_delimiter_match
    movzx eax, byte ptr [r8 + r10]
    inc r10d
    mov [rbp + F_DYN_LOOKAHEAD_HI], r10d
    test r9d, 0x04000000            /* CAPTURE_IDENTIFIER_BOUNDARY (bit 26) */
    jnz .Llex_delimiter_boundary
    cmp eax, 10
    jne .Llex_delimiter_miss
    jmp .Llex_delimiter_match
.Llex_delimiter_boundary:
    cmp eax, 128
    jae .Llex_delimiter_miss
    lea ecx, [eax - 48]
    cmp ecx, 9
    jbe .Llex_delimiter_miss
    mov ecx, eax
    or ecx, 32
    sub ecx, 97
    cmp ecx, 25
    jbe .Llex_delimiter_miss
    cmp eax, 95
    je .Llex_delimiter_miss
.Llex_delimiter_match:
    test r9d, 0x08000000
    jz .Llex_delimiter_ready
    cmp dword ptr [rbp + F_SCRATCH0], 0
    jnz .Llex_delimiter_invalid_indent
    mov edi, [rbp + F_SCRATCH2]     /* indent width */
    test edi, edi
    jz .Llex_delimiter_ready
    mov eax, [rbp + F_MODE_FRAME_IDX]
    mov ecx, [rbp + F_MODE_BODY_STARTS + rax*4]
    mov esi, [rbp + F_SRC_POS]
    mov r11d, [rbp + F_SCRATCH1]    /* indent byte kind */
.Llex_delimiter_body_line:
    cmp ecx, esi
    jae .Llex_delimiter_ready
    xor eax, eax
.Llex_delimiter_body_prefix:
    cmp eax, edi
    jae .Llex_delimiter_body_tail
    cmp ecx, esi
    jae .Llex_delimiter_ready
    movzx r11d, byte ptr [r8 + rcx]
    cmp r11d, [rbp + F_SCRATCH1]
    je .Llex_delimiter_body_space
    cmp r11d, 10
    je .Llex_delimiter_body_blank
    cmp r11d, 13
    jne .Llex_delimiter_invalid_indent
    lea r11d, [ecx + 1]
    cmp r11d, esi
    jae .Llex_delimiter_invalid_indent
    cmp byte ptr [r8 + r11], 10
    jne .Llex_delimiter_invalid_indent
    mov ecx, r11d
.Llex_delimiter_body_blank:
    inc ecx
    jmp .Llex_delimiter_body_line
.Llex_delimiter_body_space:
    inc ecx
    inc eax
    jmp .Llex_delimiter_body_prefix
.Llex_delimiter_body_tail:
    cmp ecx, esi
    jae .Llex_delimiter_ready
    movzx eax, byte ptr [r8 + rcx]
    inc ecx
    cmp eax, 10
    jne .Llex_delimiter_body_tail
    jmp .Llex_delimiter_body_line
.Llex_delimiter_invalid_indent:
    mov ecx, 1                      /* ERROR symbol */
    jmp .Llex_delimiter_emit
.Llex_delimiter_ready:
    mov ecx, r9d
    shr ecx, 8
    and ecx, 0xffff                 /* symbol */
.Llex_delimiter_emit:
    /* ecx=best_sym, edx=best_end, r10d=cur_pos, [rbp+F_SRC_POS]=start */
    mov eax, [rbp + F_SRC_POS]
    mov [rbp + F_LEX_START], eax
    mov [rbp + F_LEX_LOOKAHEAD], r10d
    jmp .Llex_matched

.Llex_delimiter_miss:
    /* Fall through to DFA while preserving F_DYN_LOOKAHEAD_HI. */
.Llex_dfa:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 256
    jnz .Llex_dfa16
    mov rsi, [rbx + 8]              /* rsi = source */
    mov rdi, [r12 + 32]             /* rdi = lex_transitions */
    mov r8,  [r12 + 40]             /* r8  = lex_accepts */
    mov r9d, [r12 + 24]             /* r9d = lexer_state_count */
.Llex_dfa_fast:
    /* Register allocation in DFA loop:
     *   rsi  = source base
     *   rdi  = lex_transitions
     *   r8   = lex_accepts
     *   r9d  = lexer_state_count
     *   r10  = cur_pos (64-bit)
     *   r11d = dfa_state
     *   ecx  = best_sym (-1 initially)
     *   edx  = best_end
     *   eax  = scratch */
    mov r10d, [rbp + F_SRC_POS]
    mov [rbp + F_LEX_START], r10d
    mov [rbp + F_LEX_LOOKAHEAD], r10d
    xor r11d, r11d                  /* dfa_state = 0 */
    mov ecx, -1                     /* best_sym = -1 */
    mov edx, r10d                   /* best_end = start */
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Llex_start_ready
    mov eax, [rbp + F_MODE_FRAME_IDX]
    lea rax, [rax + rax*2]
    shl rax, 3
    mov eax, [rbp + F_MODE_FRAMES + rax] /* mode_id */
    mov r11, [r12 + 96]             /* mode_start_states */
    mov r11d, [r11 + rax*4]
    cmp r11d, r9d
    jae .Llex_bad_scanned_table
.Llex_start_ready:
    mov dword ptr [rbp + F_LEX_PREV_STATE], -1
.Llex_byte:
    cmp r10d, [rbp + F_SOURCE_LEN]
    jae .Llex_matched
    movzx eax, byte ptr [rsi + r10]
    inc r10d
    shl r11, 10
    add r11, rdi
    mov r11d, [r11 + rax*4]
    cmp r11d, -1
    je .Llex_matched
.Llex_after_trans:
    cmp r11d, r9d
    jae .Llex_bad_scanned_table
    mov eax, [r8 + r11*4]           /* lex_accepts[state] */
    cmp eax, -1
    je .Llex_byte
    cmp eax, 2
    jb .Llex_bad_scanned_table
    mov ecx, eax                    /* best_sym */
    mov edx, r10d                   /* best_end */
    cmp r11d, [rbp + F_LEX_PREV_STATE]
    je .Llex_same_state
    mov [rbp + F_LEX_PREV_STATE], r11d
    jmp .Llex_byte

/* Fast 4-byte probe with partial-advance + direct -1 exit on self-looping DFA states,
 * 16-byte SSE2 repeated-byte run skipper, and 8-byte branchless parallel loop on long runs. */
.Llex_same_state:
    mov [rbp + F_SCRATCH0], r8      /* free r8 for row ptr */
    mov [rbp + F_SCRATCH1], rcx     /* free rcx for byte extract */
    mov r8, r11
    shl r8, 10
    add r8, rdi                     /* r8 = &lex_transitions[state * 256] */
    mov eax, [rbp + F_SOURCE_LEN]
    sub eax, r10d
    cmp eax, 4
    jb .Llex_same_to_byte
    mov eax, [rsi + r10]            /* initial 4-byte probe */
    movzx ecx, al
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss0
    movzx ecx, ah
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss1
    shr eax, 16
    movzx ecx, al
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss2
    movzx ecx, ah
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss3
    add r10d, 4
.Llex_same_loop8:
    mov eax, [rbp + F_SOURCE_LEN]
    sub eax, r10d
    cmp eax, 8
    jb .Llex_same_tail4
    mov rax, [rsi + r10]            /* 8 source bytes in one load */
    movzx ecx, al
    mov ecx, [r8 + rcx*4]
    xor ecx, r11d
    movzx edx, ah
    mov edx, [r8 + rdx*4]
    xor edx, r11d
    or ecx, edx
    shr rax, 16
    movzx edx, al
    mov edx, [r8 + rdx*4]
    xor edx, r11d
    or ecx, edx
    movzx edx, ah
    mov edx, [r8 + rdx*4]
    xor edx, r11d
    or ecx, edx
    test ecx, ecx
    jnz .Llex_same_break4_sync
    shr rax, 16
    movzx ecx, al
    mov ecx, [r8 + rcx*4]
    xor ecx, r11d
    movzx edx, ah
    mov edx, [r8 + rdx*4]
    xor edx, r11d
    or ecx, edx
    shr rax, 16
    movzx edx, al
    mov edx, [r8 + rdx*4]
    xor edx, r11d
    or ecx, edx
    movzx edx, ah
    mov edx, [r8 + rdx*4]
    xor edx, r11d
    or ecx, edx
    test ecx, ecx
    jnz .Llex_same_adv4_break
    add r10d, 8
    jmp .Llex_same_loop8
.Llex_same_adv4_break:
    add r10d, 4
.Llex_same_break4_sync:
    mov edx, r10d
    jmp .Llex_same_break4
.Llex_same_tail4:
    mov edx, r10d
    cmp eax, 4
    jb .Llex_same_to_byte
.Llex_same_break4:
    mov eax, [rsi + r10]
    movzx ecx, al
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss0
    movzx ecx, ah
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss1
    shr eax, 16
    movzx ecx, al
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss2
    movzx ecx, ah
    mov ecx, [r8 + rcx*4]
    cmp ecx, r11d
    jne .Llex_same_miss3
    add r10d, 4
    mov edx, r10d
.Llex_same_to_byte:
    mov r8, [rbp + F_SCRATCH0]
    mov rcx, [rbp + F_SCRATCH1]
    jmp .Llex_byte
.Llex_same_miss3:
    add r10d, 3
    jmp .Llex_same_finish_miss
.Llex_same_miss2:
    add r10d, 2
    jmp .Llex_same_finish_miss
.Llex_same_miss1:
    inc r10d
.Llex_same_finish_miss:
    mov edx, r10d
.Llex_same_miss0:
    inc r10d
    mov r11d, ecx                   /* next DFA state */
    mov r8, [rbp + F_SCRATCH0]
    mov rcx, [rbp + F_SCRATCH1]
    cmp r11d, -1
    je .Llex_matched
    jmp .Llex_after_trans

.Llex_matched:
    /* ecx=best_sym, edx=best_end, r10d=cur_pos (== lookahead_end), F_LEX_START=start */
    mov eax, r10d
    sub eax, [rbp + F_LEX_START]
    add eax, [rbx + 84]
    sbb r11d, r11d
    or eax, r11d                    /* saturating u32 add */
    mov [rbx + 84], eax
    cmp ecx, -1
    jne .Llex_save
    mov ecx, 1                      /* ERROR token */
    mov edx, [rbp + F_LEX_START]
    inc edx
.Llex_save:
    mov eax, r10d
    cmp eax, [rbp + F_DYN_LOOKAHEAD_HI]
    cmovb eax, [rbp + F_DYN_LOOKAHEAD_HI]
    mov r11d, [rbp + F_TOK_IDX]
    cmp r11d, [rbx + 64]            /* token_capacity */
    jae .Llex_full
    mov r10, r11
    shl r10, 4
    add r10, [rbx + 56]
    mov [r10], ecx                  /* symbol */
    mov r11d, [rbp + F_LEX_START]
    mov [r10 + 4], r11d             /* start_byte */
    mov [r10 + 8], edx              /* end_byte */
    mov [r10 + 12], eax             /* lookahead_end */
    mov eax, [rbp + F_TOK_IDX]
    inc eax
    mov [rbx + 68], eax             /* token_count = tok_idx + 1 */
    /* Prepare output registers: eax=sym, edx=start, ecx=end */
    mov eax, ecx                    /* sym */
    mov ecx, edx                    /* end */
    mov edx, r11d                   /* start */
    cmp eax, [rbp + F_TERMINAL_COUNT]
    jae .Llex_bad_table
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Llex_fresh_skip_check
    /* Mode grammar fast path: keep rsi/rdi/r8/r9d live for MODE_STAY (0,0) tokens! */
    mov r11d, [rbp + F_MODE_FRAME_IDX]
    lea r10, [r11 + r11*2]
    shl r10, 3
    lea r10, [rbp + F_MODE_FRAMES + r10]
    mov r11d, [r10]                 /* current mode */
    cmp r11d, [rbp + F_MODE_COUNT]
    jae .Llex_bad_table
    mov [rbp + F_SCRATCH0], r10     /* save frame ptr for delimiter check */
    mov r10d, [rbp + F_TERMINAL_COUNT]
    imul r11, r10
    add r11, rax
    mov r10, [r12 + 104]            /* mode_actions */
    cmp qword ptr [r10 + r11*8], 0
    jne .Llex_deliver
    mov [rbp + F_SRC_POS], ecx
    inc dword ptr [rbp + F_TOK_IDX]
    mov r10, [rbp + F_SYMBOL_FLAGS]
    test dword ptr [r10 + rax*4], 2 /* SYMBOL_SKIP */
    jz .Llex_ret_fast
    cmp ecx, [rbp + F_SOURCE_LEN]
    jae .Llex_eof
    mov r10, [rbp + F_SCRATCH0]
    cmp dword ptr [r10 + 20], 2     /* active heredoc body delimiter? */
    je .Llex_scan_from_fast
    mov [rbp + F_DYN_LOOKAHEAD_HI], ecx
    test dword ptr [rbp + F_RUNTIME_FLAGS], 256
    jnz .Llex_dfa16
    jmp .Llex_dfa_fast
.Llex_scan_from_fast:
    mov esi, ecx
    jmp .Llex_scan
.Llex_fresh_skip_check:
    mov [rbp + F_SRC_POS], ecx
    inc dword ptr [rbp + F_TOK_IDX]
    mov r10, [rbp + F_SYMBOL_FLAGS]
    test dword ptr [r10 + rax*4], 2 /* SYMBOL_SKIP */
    jz .Llex_ret_fast
    cmp ecx, [rbp + F_SOURCE_LEN]
    jae .Llex_eof
    mov [rbp + F_DYN_LOOKAHEAD_HI], ecx
    test dword ptr [rbp + F_RUNTIME_FLAGS], 256
    jnz .Llex_dfa16
    jmp .Llex_dfa_fast
.Llex_ret_fast:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jz .Lconsumed_token_fast
    ret

/* FastTables 16-bit DFA lexer: 2x smaller lex_trans16 (512B/state) & fused lex_accept_loop,
 * hoisted mode state, deferred ctx.token_count/lexed_bytes flush, zero bounds checks! */
.Llex_dfa16:
    mov rsi, [rbx + 8]              /* rsi = source */
    mov rdi, [rbp + F_LEX_TRANS16]
    mov r8,  [rbp + F_LEX_ACCEPT_LOOP]
    mov dword ptr [rbp + F_LEX_BYTES_ACC], 0
    cmp dword ptr [rbp + F_MODE_COUNT], 0
    jz .Llex16_nomode_setup
    mov eax, [rbp + F_MODE_FRAME_IDX]
    lea rcx, [rax + rax*2]
    shl rcx, 3
    lea rcx, [rbp + F_MODE_FRAMES + rcx]
    mov eax, [rcx]                  /* current mode_id */
    mov edx, [rcx + 20]             /* delim_state */
    mov [rbp + F_LEX_DELIM_STATE], edx
    cmp eax, [rbp + F_LEX_CACHED_MODE]
    je .Llex_dfa16_fast             /* 95%+ HIT: cached start_state & mode_row, ZERO imul! */
    mov [rbp + F_LEX_CACHED_MODE], eax
    mov r10, [r12 + 96]             /* mode_start_states */
    mov r10d, [r10 + rax*4]
    mov [rbp + F_LEX_START_STATE], r10d
    mov edx, [rbp + F_TERMINAL_COUNT]
    imul rax, rdx
    shl rax, 3
    add rax, [r12 + 104]            /* hoisted &mode_actions[mode_id * term_count] */
    mov [rbp + F_LEX_MODE_ROW], rax
    jmp .Llex_dfa16_fast
.Llex16_nomode_setup:
    mov qword ptr [rbp + F_LEX_MODE_ROW], 0
    mov dword ptr [rbp + F_LEX_START_STATE], 0
.Llex_dfa16_fast:
    mov r10d, [rbp + F_SRC_POS]
    mov [rbp + F_LEX_START], r10d
    mov r11d, [rbp + F_LEX_START_STATE]
    mov ecx, -1                     /* best_sym = -1 */
    mov edx, r10d                   /* best_end = start */
    mov dword ptr [rbp + F_LEX_PREV_STATE], -1
.Llex16_byte:
    cmp r10d, [rbp + F_SOURCE_LEN]
    jae .Llex16_matched
    movzx eax, byte ptr [rsi + r10]
    inc r10d
    shl r11, 9                      /* state * 512 bytes (u16[256]) */
    add r11, rdi
    movsx r11d, word ptr [r11 + rax*2]
    test r11d, r11d
    js .Llex16_matched              /* 0xFFFF -> -1 */
.Llex16_after_trans:
    mov eax, [r8 + r11*4]           /* lo14 = accept, bit14 = is_skip, bit15 = non-acc, hi16 = loop_id */
    test eax, 0x8000
    jnz .Llex16_byte
    mov ecx, eax
    and ecx, 0x7fff                 /* best_sym | (is_skip << 14) */
    mov edx, r10d
    cmp r11d, [rbp + F_LEX_PREV_STATE]
    je .Llex16_same_state
    mov [rbp + F_LEX_PREV_STATE], r11d
    jmp .Llex16_byte
.Llex16_same_state:
    mov [rbp + F_SCRATCH0], r8
    mov [rbp + F_SCRATCH1], rcx
    mov r8, r11
    shl r8, 9
    add r8, rdi                     /* &lex_trans16[state * 256] */
    mov eax, [rbp + F_SOURCE_LEN]
    sub eax, r10d
    cmp eax, 4
    jb .Llex16_same_to_byte
    mov eax, [rsi + r10]
    movzx ecx, al
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss0
    movzx ecx, ah
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss1
    shr eax, 16
    movzx ecx, al
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss2
    movzx ecx, ah
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss3
    add r10d, 4
.Llex16_same_loop8:
    mov eax, [rbp + F_SOURCE_LEN]
    sub eax, r10d
    cmp eax, 8
    jb .Llex16_same_tail4
    mov rax, [rsi + r10]
    movzx ecx, al
    movzx ecx, word ptr [r8 + rcx*2]
    xor ecx, r11d
    movzx edx, ah
    movzx edx, word ptr [r8 + rdx*2]
    xor edx, r11d
    or ecx, edx
    shr rax, 16
    movzx edx, al
    movzx edx, word ptr [r8 + rdx*2]
    xor edx, r11d
    or ecx, edx
    movzx edx, ah
    movzx edx, word ptr [r8 + rdx*2]
    xor edx, r11d
    or ecx, edx
    test ecx, ecx
    jnz .Llex16_same_break4_sync
    shr rax, 16
    movzx ecx, al
    movzx ecx, word ptr [r8 + rcx*2]
    xor ecx, r11d
    movzx edx, ah
    movzx edx, word ptr [r8 + rdx*2]
    xor edx, r11d
    or ecx, edx
    shr rax, 16
    movzx edx, al
    movzx edx, word ptr [r8 + rdx*2]
    xor edx, r11d
    or ecx, edx
    movzx edx, ah
    movzx edx, word ptr [r8 + rdx*2]
    xor edx, r11d
    or ecx, edx
    test ecx, ecx
    jnz .Llex16_same_adv4_break
    add r10d, 8
    jmp .Llex16_same_loop8
.Llex16_same_adv4_break:
    add r10d, 4
.Llex16_same_break4_sync:
    mov edx, r10d
    jmp .Llex16_same_break4
.Llex16_same_tail4:
    mov edx, r10d
    cmp eax, 4
    jb .Llex16_same_to_byte
.Llex16_same_break4:
    mov eax, [rsi + r10]
    movzx ecx, al
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss0
    movzx ecx, ah
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss1
    shr eax, 16
    movzx ecx, al
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss2
    movzx ecx, ah
    movsx ecx, word ptr [r8 + rcx*2]
    cmp ecx, r11d
    jne .Llex16_same_miss3
    add r10d, 4
    mov edx, r10d
.Llex16_same_to_byte:
    mov r8, [rbp + F_SCRATCH0]
    mov rcx, [rbp + F_SCRATCH1]
    jmp .Llex16_byte
.Llex16_same_miss3:
    add r10d, 3
    jmp .Llex16_same_finish_miss
.Llex16_same_miss2:
    add r10d, 2
    jmp .Llex16_same_finish_miss
.Llex16_same_miss1:
    inc r10d
.Llex16_same_finish_miss:
    mov edx, r10d
.Llex16_same_miss0:
    inc r10d
    mov r11d, ecx
    mov r8, [rbp + F_SCRATCH0]
    mov rcx, [rbp + F_SCRATCH1]
    test r11d, r11d
    js .Llex16_matched
    jmp .Llex16_after_trans

.Llex16_matched:
    mov eax, r10d
    sub eax, [rbp + F_LEX_START]
    add eax, [rbp + F_LEX_BYTES_ACC]
    sbb r11d, r11d
    or eax, r11d
    mov [rbp + F_LEX_BYTES_ACC], eax
    cmp ecx, -1
    jne .Llex16_save
    mov ecx, 1
    mov edx, [rbp + F_LEX_START]
    inc edx
.Llex16_save:
    mov r9, [rbp + F_LEX_MODE_ROW]
    mov eax, r10d
    test r9, r9
    jz .Llex16_store_tok
    cmp eax, [rbp + F_DYN_LOOKAHEAD_HI]
    cmovb eax, [rbp + F_DYN_LOOKAHEAD_HI]
.Llex16_store_tok:
    mov r11d, [rbp + F_TOK_IDX]
    cmp r11d, [rbx + 64]
    jae .Llex16_full
    mov r10, r11
    shl r10, 4
    add r10, [rbx + 56]
    mov r11d, ecx                   /* r11d = sym | (is_skip << 14) */
    and ecx, 0x3fff                 /* clean terminal symbol */
    mov [r10], ecx                  /* symbol */
    mov [r10 + 12], eax             /* lookahead_end */
    mov eax, [rbp + F_LEX_START]
    mov [r10 + 4], eax              /* start_byte */
    mov [r10 + 8], edx              /* end_byte */
    mov eax, ecx                    /* eax = sym */
    mov ecx, edx                    /* ecx = end */
    mov edx, [rbp + F_LEX_START]    /* edx = start */
    test r9, r9
    jz .Llex16_skip_nomode
    /* Hoisted mode_action_row: ONE load, ZERO imul, ZERO frame_idx*24! */
    cmp qword ptr [r9 + rax*8], 0
    jne .Llex16_mode_nonzero
    mov [rbp + F_SRC_POS], ecx
    inc dword ptr [rbp + F_TOK_IDX]
    test r11d, 0x4000               /* packed bit-14 is_skip: ZERO symbol_flags load! */
    jz .Llex16_ret_flush
    cmp ecx, [rbp + F_SOURCE_LEN]
    jae .Llex16_eof_flush
    cmp dword ptr [rbp + F_LEX_DELIM_STATE], 2
    je .Llex16_delim_flush
    mov [rbp + F_DYN_LOOKAHEAD_HI], ecx
    jmp .Llex_dfa16_fast
.Llex16_skip_nomode:
    mov [rbp + F_SRC_POS], ecx
    inc dword ptr [rbp + F_TOK_IDX]
    test r11d, 0x4000               /* packed bit-14 is_skip: ZERO symbol_flags load! */
    jz .Llex16_ret_flush
    cmp ecx, [rbp + F_SOURCE_LEN]
    jae .Llex16_eof_flush
    jmp .Llex_dfa16_fast
.Llex16_ret_flush:
    mov r10d, [rbp + F_TOK_IDX]
    mov [rbx + 68], r10d
    mov r10d, [rbp + F_LEX_BYTES_ACC]
    add r10d, [rbx + 84]
    sbb r11d, r11d
    or r10d, r11d
    mov [rbx + 84], r10d
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jz .Lconsumed_token_fast
    ret
.Llex16_eof_flush:
    mov r10d, [rbp + F_TOK_IDX]
    mov [rbx + 68], r10d
    mov r10d, [rbp + F_LEX_BYTES_ACC]
    add r10d, [rbx + 84]
    sbb r11d, r11d
    or r10d, r11d
    mov [rbx + 84], r10d
    jmp .Llex_eof
.Llex16_delim_flush:
    mov r10d, [rbp + F_TOK_IDX]
    mov [rbx + 68], r10d
    mov r10d, [rbp + F_LEX_BYTES_ACC]
    add r10d, [rbx + 84]
    sbb r11d, r11d
    or r10d, r11d
    mov [rbx + 84], r10d
    mov esi, ecx
    jmp .Llex_scan
.Llex16_full:
    mov r10d, [rbp + F_TOK_IDX]
    mov [rbx + 68], r10d
    mov r10d, [rbp + F_LEX_BYTES_ACC]
    add r10d, [rbx + 84]
    sbb r11d, r11d
    or r10d, r11d
    mov [rbx + 84], r10d
    jmp .Llex_full
.Llex16_mode_nonzero:
    mov r10d, [rbp + F_TOK_IDX]
    inc r10d
    mov [rbx + 68], r10d
    mov r10d, [rbp + F_LEX_BYTES_ACC]
    add r10d, [rbx + 84]
    sbb r11d, r11d
    or r10d, r11d
    mov [rbx + 84], r10d
    jmp .Llex_deliver

.Llex_deliver:
    /* eax = sym, edx = start, ecx = end */
    cmp eax, [rbp + F_TERMINAL_COUNT]
    jae .Llex_bad_table
    mov r10d, [rbp + F_MODE_COUNT]
    test r10d, r10d
    jz .Llex_mode_applied
    mov r11d, [rbp + F_MODE_FRAME_IDX]
    lea rsi, [r11 + r11*2]
    shl rsi, 3
    lea rsi, [rbp + F_MODE_FRAMES + rsi] /* rsi = current mode frame */
    mov r8d, [rsi]                  /* current mode */
    cmp r8d, r10d
    jae .Llex_bad_table
    mov r9d, [rbp + F_TERMINAL_COUNT]
    imul r8, r9
    add r8, rax
    mov rdi, [r12 + 104]            /* mode_actions */
    mov r9, [rdi + r8*8]            /* full 64-bit ModeAction */
    test r9, r9
    jz .Llex_mode_applied
    mov r8, r9
    shr r8, 32                      /* target */
    mov edi, r9d
    shr edi, 16                     /* prefix len */
    and r9d, 0xffff                 /* op */
    test edi, edi
    jz .Llex_mode_dispatch
    mov [rbp + F_SCRATCH0], rax
    mov eax, ecx
    sub eax, edx                    /* len */
    cmp edi, eax
    ja .Llex_bad_table
    lea ecx, [edx + edi]            /* end = start + prefix */
    mov eax, [rbp + F_TOK_IDX]
    shl rax, 4
    add rax, [rbx + 56]
    mov [rax + 8], ecx              /* update cached token end_byte */
    mov rax, [rbp + F_SCRATCH0]
.Llex_mode_dispatch:
    /* eax=sym, edx=start, ecx=end, r9d=op, r8d=target, r10d=mode_count, r11d=frame_idx, rsi=frame */
    test dword ptr [rbp + F_RUNTIME_FLAGS], 128
    jz .Llex_mode_dispatch_go
    mov edi, r11d
    call .Lundo_save_mode_frame
.Llex_mode_dispatch_go:
    cmp r9d, 1
    je .Llex_mode_push
    cmp r9d, 5
    je .Llex_mode_switch
    cmp r9d, 6
    je .Llex_mode_enter
    cmp r9d, 7
    je .Llex_mode_capture
    cmp r9d, 8
    je .Llex_mode_begin
    test r8d, r8d
    jnz .Llex_bad_table
    test r9d, r9d
    jz .Llex_mode_applied
    cmp r9d, 2
    je .Llex_mode_pop
    cmp r9d, 3
    je .Llex_mode_open
    cmp r9d, 4
    jne .Llex_bad_table
    /* MODE_CLOSE */
    mov edi, [rsi + 4]
    test edi, edi
    jz .Llex_mode_close_zero
    dec edi
    mov [rsi + 4], edi
    jmp .Llex_mode_applied
.Llex_mode_close_zero:
    test r11d, r11d
    jz .Llex_mode_applied
.Llex_mode_pop:
    test r11d, r11d
    jz .Llex_bad_table
    dec r11d
    mov [rbp + F_MODE_FRAME_IDX], r11d
    jmp .Llex_mode_applied
.Llex_mode_open:
    mov edi, [rsi + 4]
    add edi, 1
    jc .Llex_mode_full
    mov [rsi + 4], edi
    jmp .Llex_mode_applied
.Llex_mode_push:
    cmp r8d, r10d
    jae .Llex_bad_table
    inc r11d
    cmp r11d, 64
    jae .Llex_mode_full
    mov [rbp + F_MODE_FRAME_IDX], r11d
    mov [rsi + 24], r8d
    mov dword ptr [rsi + 28], 0
    mov qword ptr [rsi + 32], 0
    mov qword ptr [rsi + 40], 0
    jmp .Llex_mode_applied
.Llex_mode_switch:
    cmp r8d, r10d
    jae .Llex_bad_table
    mov [rsi], r8d
    jmp .Llex_mode_applied
.Llex_mode_enter:
    mov edi, r8d
    shr edi, 16
    cmp edi, r10d
    jae .Llex_bad_table
    and r8d, 0xffff
    cmp r8d, r10d
    jae .Llex_bad_table
    lea r9d, [r11d + 1]
    cmp r9d, 64
    jae .Llex_mode_full
    mov [rsi], edi
    jmp .Llex_mode_push
.Llex_mode_capture:
    test r11d, r11d
    jz .Llex_bad_table
    mov edi, r8d
    shr edi, 29
    jnz .Llex_bad_table
    mov edi, r8d
    and edi, 255
    cmp edi, r10d
    jae .Llex_bad_table
    mov edi, r8d
    shr edi, 8
    and edi, 0xffff
    cmp edi, 2
    jb .Llex_bad_table
    cmp edi, [rbp + F_TERMINAL_COUNT]
    jae .Llex_bad_table
    mov r9, [rbp + F_SYMBOL_FLAGS]
    test dword ptr [r9 + rdi*4], 2
    jnz .Llex_bad_table
    mov edi, edx                    /* span start */
    mov r9d, ecx                    /* span end */
    test r8d, 0x01000000            /* CAPTURE_TRIM_PAIR (bit 24) */
    jz .Llex_mode_capture_span
    inc edi
    dec r9d
.Llex_mode_capture_span:
    cmp edi, r9d
    jae .Llex_bad_table
    sub rsi, 24                     /* parent frame */
    cmp dword ptr [rsi + 20], 0
    jnz .Llex_mode_full
    test dword ptr [rbp + F_RUNTIME_FLAGS], 128
    jz .Llex_mode_capture_write
    push rdi
    lea edi, [r11d - 1]
    call .Lundo_save_mode_frame
    pop rdi
.Llex_mode_capture_write:
    mov [rsi + 8], edi
    mov [rsi + 12], r9d
    mov [rsi + 16], r8d
    mov dword ptr [rsi + 20], 1
    dec r11d
    mov [rbp + F_MODE_FRAME_IDX], r11d
    jmp .Llex_mode_applied
.Llex_mode_begin:
    cmp r8d, r10d
    ja .Llex_bad_table
    test r8d, r8d
    jz .Llex_mode_begin_pending
    lea edi, [r8d - 1]
    mov [rsi], edi
.Llex_mode_begin_pending:
    cmp dword ptr [rsi + 20], 1
    jne .Llex_mode_applied
    inc r11d
    cmp r11d, 64
    jae .Llex_mode_full
    mov r8d, [rsi + 16]
    mov edi, r8d
    and edi, 255
    cmp edi, r10d
    jae .Llex_bad_table
    mov r9, [rsi + 8]
    mov [rsi + 24], edi
    mov dword ptr [rsi + 28], 0
    mov [rsi + 32], r9
    mov [rsi + 40], r8d
    mov dword ptr [rsi + 44], 2
    mov dword ptr [rsi + 20], 0
    mov [rbp + F_MODE_FRAME_IDX], r11d
    mov [rbp + F_MODE_BODY_STARTS + r11*4], ecx
    jmp .Llex_mode_applied

/* Save mode frame edi (24B + 4B body_start) into 3 undo ring entries (tags 4, 5, 6).
 * Preserves all registers except edi. */
.Lundo_save_mode_frame:
    push rax
    push rcx
    push rdx
    push r8
    push r9
    push r10
    lea r8, [rdi + rdi*2]
    shl r8, 3
    lea r8, [rbp + F_MODE_FRAMES + r8]  /* &frames[edi] */
    mov ecx, [rbp + F_UNDO_COUNT]
    mov r9, [rbp + F_UNDO_BASE_PTR]
    /* Entry 0: tag 4 = UNDO_MODE_LO */
    mov eax, ecx
    and eax, 4095
    shl rax, 4
    add rax, r9
    mov edx, edi
    or edx, 0x80000000
    mov [rax], edx
    mov r10d, [r8]
    mov [rax + 4], r10d
    mov r10d, [r8 + 4]
    mov [rax + 8], r10d
    mov r10d, [r8 + 8]
    mov [rax + 12], r10d
    /* Entry 1: tag 5 = UNDO_MODE_HI */
    inc ecx
    mov eax, ecx
    and eax, 4095
    shl rax, 4
    add rax, r9
    mov edx, edi
    or edx, 0xa0000000
    mov [rax], edx
    mov r10d, [r8 + 12]
    mov [rax + 4], r10d
    mov r10d, [r8 + 16]
    mov [rax + 8], r10d
    mov r10d, [r8 + 20]
    mov [rax + 12], r10d
    /* Entry 2: tag 6 = UNDO_MODE_BODY */
    inc ecx
    mov eax, ecx
    and eax, 4095
    shl rax, 4
    add rax, r9
    mov edx, edi
    or edx, 0xc0000000
    mov [rax], edx
    mov r10d, [rbp + F_MODE_BODY_STARTS + rdi*4]
    mov [rax + 4], r10d
    inc ecx
    mov [rbp + F_UNDO_COUNT], ecx
.Lundo_save_mode_ret:
    pop r10
    pop r9
    pop r8
    pop rdx
    pop rcx
    pop rax
    ret
.Llex_mode_applied:
    mov [rbp + F_SRC_POS], ecx
    inc dword ptr [rbp + F_TOK_IDX]
    mov r10, [rbp + F_SYMBOL_FLAGS]
    test dword ptr [r10 + rax*4], 2 /* SYMBOL_SKIP */
    jnz .Lnext_token
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jz .Lconsumed_token_fast
    ret

.Llex_mode_full:
    mov eax, 7
    jmp .Llex_failure
.Llex_eof:
    xor eax, eax
    mov edx, [rbp + F_SOURCE_LEN]
    mov ecx, edx
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jz .Lconsumed_token_fast
    ret
.Llex_full:
    mov eax, 5
    jmp .Llex_failure
.Llex_bad_table:
    mov eax, 6
    jmp .Llex_failure
.Llex_bad_scanned_table:
    mov eax, r10d
    sub eax, [rbp + F_LEX_START]
    add eax, [rbx + 84]
    sbb r11d, r11d
    or eax, r11d
    mov [rbx + 84], eax
    mov eax, 6
.Llex_failure:
    mov [rbx + 80], eax
    mov eax, -1
    test dword ptr [rbp + F_RUNTIME_FLAGS], 16
    jz .Lreturn_status
    ret

/* =========================================================================
 * Layout (Indentation) Token Stream Filter
 * Output: eax = symbol (-1 on error), edx = start, ecx = end.
 * ========================================================================= */
.Llayout_next:
    cmp dword ptr [rbp + F_LAYOUT_PENDING], 0
    jnz .Llayout_pending
.Llayout_read:
    call .Lnext_token
    cmp eax, -1
    je .Llayout_return
    test eax, eax
    jz .Llayout_eof
    mov r8, [rbp + F_SYMBOL_FLAGS]
    test dword ptr [r8 + rax*4], 4  /* SYMBOL_NEWLINE */
    jnz .Llayout_newline
    mov [rbp + F_LAYOUT_TOK_SYM], eax
    mov [rbp + F_LAYOUT_TOK_START], edx
    mov [rbp + F_LAYOUT_TOK_END], ecx
    cmp dword ptr [rbp + F_LAYOUT_BRACKETS], 0
    jnz .Llayout_deliver
    cmp dword ptr [rbp + F_LAYOUT_AT_LINE], 0
    jz .Llayout_deliver
    mov r9d, [rbp + F_LAYOUT_LINE_START]
    xor r10d, r10d                  /* indent spaces */
    mov rsi, [rbx + 8]
.Llayout_spaces:
    cmp r9d, edx
    jae .Llayout_compare
    movzx r11d, byte ptr [rsi + r9]
    cmp r11d, 32
    je .Llayout_space_inc
    cmp r11d, 9
    jne .Llayout_bad_indent
    or r10d, 7
.Llayout_space_inc:
    inc r9d
    inc r10d
    jmp .Llayout_spaces
.Llayout_compare:
    mov dword ptr [rbp + F_LAYOUT_AT_LINE], 0
    mov [rbp + F_LAYOUT_LINE_START], r10d
    mov r9d, [rbp + F_LAYOUT_DEPTH]
    cmp r10d, [rbp + F_LAYOUT_INDENTS + r9*4]
    je .Llayout_deliver
    jb .Llayout_queue_dedent
    cmp r9d, 63
    jae .Llayout_limit
    inc r9d
    mov [rbp + F_LAYOUT_DEPTH], r9d
    mov [rbp + F_LAYOUT_INDENTS + r9*4], r10d
    mov dword ptr [rbp + F_LAYOUT_PENDING], 1
    mov eax, [rbp + F_LAYOUT_INDENT]
    mov ecx, edx
    ret
.Llayout_queue_dedent:
    mov dword ptr [rbp + F_LAYOUT_PENDING], 1
.Llayout_pending:
    mov r9d, [rbp + F_LAYOUT_DEPTH]
    mov r10d, [rbp + F_LAYOUT_LINE_START]
    cmp r10d, [rbp + F_LAYOUT_INDENTS + r9*4]
    je .Llayout_pending_done
    ja .Llayout_mismatched_indent
    test r9d, r9d
    jz .Llayout_mismatched_indent
    dec r9d
    mov [rbp + F_LAYOUT_DEPTH], r9d
    mov eax, [rbp + F_LAYOUT_DEDENT]
    mov edx, [rbp + F_LAYOUT_TOK_START]
    mov ecx, edx
    ret
.Llayout_pending_done:
    mov dword ptr [rbp + F_LAYOUT_PENDING], 0
    mov eax, [rbp + F_LAYOUT_TOK_SYM]
    mov edx, [rbp + F_LAYOUT_TOK_START]
    mov ecx, [rbp + F_LAYOUT_TOK_END]
    test eax, eax
    jz .Llayout_return
    jmp .Llayout_deliver
.Llayout_bad_indent:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 32
    jnz .Llayout_resume_fallback
    mov dword ptr [rbp + F_LAYOUT_AT_LINE], 0
    mov eax, 1
    mov edx, [rbp + F_LAYOUT_LINE_START]
    mov ecx, [rbp + F_LAYOUT_TOK_START]
    mov dword ptr [rbp + F_LAYOUT_PENDING], 1
    mov r9d, [rbp + F_LAYOUT_DEPTH]
    mov r10d, [rbp + F_LAYOUT_INDENTS + r9*4]
    mov [rbp + F_LAYOUT_LINE_START], r10d
    ret
.Llayout_mismatched_indent:
    test dword ptr [rbp + F_RUNTIME_FLAGS], 32
    jnz .Llayout_resume_fallback
    mov eax, 1
    mov edx, [rbp + F_LAYOUT_TOK_START]
    mov ecx, edx
    mov dword ptr [rbp + F_LAYOUT_PENDING], 1
    mov r9d, [rbp + F_LAYOUT_DEPTH]
    mov r10d, [rbp + F_LAYOUT_INDENTS + r9*4]
    mov [rbp + F_LAYOUT_LINE_START], r10d
    ret
.Llayout_resume_fallback:
    mov dword ptr [rbx + 80], 12
    mov eax, -1
    ret
.Llayout_newline:
    cmp dword ptr [rbp + F_LAYOUT_BRACKETS], 0
    jnz .Llayout_read
    mov r9d, [rbp + F_LAYOUT_AT_LINE]
    mov [rbp + F_LAYOUT_LINE_START], ecx
    test r9d, r9d
    jnz .Llayout_read
    mov dword ptr [rbp + F_LAYOUT_AT_LINE], 1
    ret
.Llayout_deliver:
    mov r8, [rbp + F_SYMBOL_FLAGS]
    mov r9d, [r8 + rax*4]
    test r9d, 32                    /* SYMBOL_OPEN */
    jz .Llayout_close
    inc dword ptr [rbp + F_LAYOUT_BRACKETS]
.Llayout_close:
    test r9d, 64                    /* SYMBOL_CLOSE */
    jz .Llayout_mark_line
    mov r10d, [rbp + F_LAYOUT_BRACKETS]
    test r10d, r10d
    jz .Llayout_mark_line
    dec r10d
    mov [rbp + F_LAYOUT_BRACKETS], r10d
.Llayout_mark_line:
    mov dword ptr [rbp + F_LAYOUT_AT_LINE], 0
    ret
.Llayout_eof:
    mov [rbp + F_LAYOUT_TOK_SYM], eax
    mov [rbp + F_LAYOUT_TOK_START], edx
    mov [rbp + F_LAYOUT_TOK_END], ecx
    mov dword ptr [rbp + F_LAYOUT_LINE_START], 0
    mov dword ptr [rbp + F_LAYOUT_PENDING], 1
    cmp dword ptr [rbp + F_LAYOUT_AT_LINE], 0
    jnz .Llayout_pending
    mov dword ptr [rbp + F_LAYOUT_AT_LINE], 1
    mov eax, [rbp + F_LAYOUT_NL]
    ret
.Llayout_limit:
    mov dword ptr [rbx + 80], 4
    mov eax, -1
.Llayout_return:
    ret

/* =========================================================================
 * SSE2-Vectorized Token Cache Invalidation
 * ironoak_invalidate(ctx, edit) -> status
 * Uses only xmm0..xmm5 (volatile on SysV and Win64).
 * ========================================================================= */
.p2align 4
.globl ENTRY(ironoak_invalidate)
ENTRY(ironoak_invalidate):
#ifdef _WIN32
    /* Leaf function: map Win64 rcx, rdx -> rdi, rsi? Even simpler: save rdi/rsi only if used!
     * Here we just use rcx/rdx directly on Win64 via a tiny swap, zero stack needed! */
    mov rax, rcx
    mov r10, rdx
#else
    mov rax, rdi
    mov r10, rsi
#endif
    /* rax = ctx, r10 = edit */
    test rax, rax
    jz .Linvalidate_argument
    test r10, r10
    jz .Linvalidate_argument
    mov ecx, [r10]                  /* start_byte */
    mov edx, [r10 + 4]              /* old_end_byte */
    mov r8d, [r10 + 8]              /* new_end_byte */
    cmp ecx, edx
    ja .Linvalidate_argument
    cmp r8d, ecx
    jb .Linvalidate_argument
    mov r9, [rax + 16]              /* source_len */
    mov r11, r9
    shr r11, 32
    test r11, r11
    jnz .Linvalidate_argument
    cmp rdx, r9
    ja .Linvalidate_argument
    sub r9, rdx
    add r9, r8
    shr r9, 32
    test r9, r9
    jnz .Linvalidate_argument
    mov edx, [rax + 68]             /* token_count */
    cmp edx, [rax + 64]             /* token_capacity */
    ja .Linvalidate_argument
    mov r8, [rax + 56]              /* tokens */
    test r8, r8
    jz .Linvalidate_argument
    xor r9d, r9d                    /* valid count = 0 */

    /* SSE2 4-token vector scan: unsigned la >= start_byte via sign-bit flip. */
    mov r10d, 0x80000000
    movd xmm5, r10d
    pshufd xmm5, xmm5, 0            /* xmm5 = [0x80000000 x 4] */
    mov r11d, ecx
    xor r11d, r10d
    movd xmm4, r11d
    pshufd xmm4, xmm4, 0            /* xmm4 = [start_byte ^ 0x80000000 x 4] */
.Linvalidate_simd:
    mov r10d, edx
    sub r10d, r9d
    cmp r10d, 4
    jb .Linvalidate_loop
    movdqu xmm0, [r8]
    movdqu xmm1, [r8 + 16]
    movdqu xmm2, [r8 + 32]
    movdqu xmm3, [r8 + 48]
    punpckhdq xmm0, xmm1            /* [e0, e1, la0, la1] */
    punpckhdq xmm2, xmm3            /* [e2, e3, la2, la3] */
    punpckhqdq xmm0, xmm2           /* [la0, la1, la2, la3] */
    pxor xmm0, xmm5
    movdqa xmm1, xmm4
    pcmpgtd xmm1, xmm0              /* all-1s where start_byte > la (safe) */
    pmovmskb r10d, xmm1
    cmp r10d, 0xffff
    jne .Linvalidate_loop
    add r8, 64
    add r9d, 4
    jmp .Linvalidate_simd

.Linvalidate_loop:
    cmp r9d, edx
    jae .Linvalidate_done
    cmp [r8 + 12], ecx
    jae .Linvalidate_done
    add r8, 16
    inc r9d
    jmp .Linvalidate_loop
.Linvalidate_done:
    mov [rax + 68], r9d
    xor eax, eax
    ret
.Linvalidate_argument:
    mov eax, 2
    ret

/* =========================================================================
 * Node Child Traversal
 * ironoak_node_child(nodes, node_count, node, index) -> child_id or NONE
 * ========================================================================= */
.p2align 4
.globl ENTRY(ironoak_node_child)
ENTRY(ironoak_node_child):
#ifdef _WIN32
    /* Win64: rcx=nodes, edx=node_count, r8d=node, r9d=index */
    mov r10, rcx
    mov r11d, edx
    mov eax, r8d
    mov ecx, r9d
#else
    /* SysV: rdi=nodes, esi=node_count, edx=node, ecx=index */
    mov r10, rdi
    mov r11d, esi
    mov eax, edx
#endif
    test r10, r10
    jz .Lchild_none
    cmp eax, r11d
    jae .Lchild_none
    shl rax, 5
    mov eax, [r10 + rax + 16]       /* first_child */
.Lchild_loop:
    cmp eax, r11d
    jae .Lchild_none
    test ecx, ecx
    jz .Lchild_found
    dec ecx
    shl rax, 5
    mov eax, [r10 + rax + 24]       /* next_sibling */
    jmp .Lchild_loop
.Lchild_found:
    ret
.Lchild_none:
    mov eax, -1
    ret

#if !defined(__APPLE__) && !defined(_WIN32)
.section .note.GNU-stack,"",@progbits
#endif
