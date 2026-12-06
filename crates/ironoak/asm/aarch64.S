/* The runtime has no allocator, callbacks, or non-assembly parser fallback. */
#ifdef __APPLE__
#define ENTRY(name) _##name
#else
#define ENTRY(name) name
#endif

.text
.p2align 2
.globl ENTRY(ironoak_parse)
ENTRY(ironoak_parse):
    mov x1, #0
    mov x4, #0
    mov w16, #0
    b .Lparse_entry
.globl ENTRY(ironoak_parse_modes)
ENTRY(ironoak_parse_modes):
    mov x1, #0
    mov x4, #0
    mov w16, #1
    b .Lparse_entry
.globl ENTRY(ironoak_parse_context)
ENTRY(ironoak_parse_context):
    mov x4, #0
    mov w16, #2
    b .Lparse_entry
.globl ENTRY(ironoak_parse_with_resume)
ENTRY(ironoak_parse_with_resume):
    cmp w3, #4
    b.hi .Linvalid_mode_kind
    cmp w3, #3
    b.hs .Lambiguity_entry
    mov w16, w3
    b .Lparse_entry
.Linvalid_mode_kind:
    cbz x0, .Lnull_argument
    mov w9, #2
    str w9, [x0, #80]
    mov w0, #2
    ret
.globl ENTRY(ironoak_parse_ambiguous)
ENTRY(ironoak_parse_ambiguous):
    mov w3, #3
    mov x4, #0
.Lambiguity_entry:
    cbz x0, .Lnull_argument
    cbz x2, .Lambiguity_null_ambig
    sub sp, sp, #80
    stp x29, x30, [sp]
    stp x19, x20, [sp, #16]
    mov x29, sp
    str x0, [sp, #32]
    str x1, [sp, #40]
    str x2, [sp, #48]
    str x4, [sp, #56]
    str wzr, [sp, #64]           /* full_restarts = 0 */
    mov w9, #0
    cbz x4, .Lambiguity_store_max_restarts
    ldr w9, [x4, #52]            /* resume.reserved0 high 32 bits = max_full_restarts */
.Lambiguity_store_max_restarts:
    str w9, [sp, #68]
    ldr w9, [x2, #8]
    cbz w9, .Lambiguity_state_valid
    ldr x10, [x2]
    cbz x10, .Lambiguity_bad_argument
.Lambiguity_state_valid:
    ldr w9, [x2, #20]
    cbz w9, .Lambiguity_outer_capacity
    cbz x4, .Lambiguity_reset_fresh
    ldr w9, [x4, #32]
    cbz w9, .Lambiguity_reset_fresh
    cmp w3, #4
    b.eq .Lambiguity_bad_argument
    b .Lambiguity_attempt_resumed
.Lambiguity_reset_fresh:
    str wzr, [x2, #12]
    str wzr, [x2, #16]
    str wzr, [x2, #24]
    cmp w3, #4
    cset w9, eq
    str w9, [x2, #28]
.Lambiguity_attempt:
    ldr x19, [sp, #32]
    ldr x20, [sp, #48]
    ldr w9, [x20, #24]
    ldr w10, [x20, #20]
    cmp w9, w10
    b.hs .Lambiguity_outer_capacity
    add w9, w9, #1
    str w9, [x20, #24]
    str wzr, [x19, #68]
    str wzr, [x19, #88]
    b .Lambiguity_dispatch
.Lambiguity_attempt_resumed:
    ldr x19, [sp, #32]
    ldr x20, [sp, #48]
    ldr w9, [x20, #16]           /* active_depth */
    ldr w10, [x20, #12]          /* decision_count */
    cmp w9, w10
    b.hi .Lambiguity_bad_argument
    ldr w11, [x20, #8]           /* decision_capacity */
    cmp w10, w11
    b.hi .Lambiguity_bad_argument
    ldr w9, [x20, #24]
    ldr w10, [x20, #20]
    cmp w9, w10
    b.hs .Lambiguity_outer_capacity
    add w9, w9, #1
    str w9, [x20, #24]
    str wzr, [x20, #28]          /* reserved = 0 for resumed ambiguity search */
.Lambiguity_dispatch:
    ldr x0, [sp, #32]
    ldr x1, [sp, #40]
    ldr x2, [sp, #48]
    ldr x4, [sp, #56]
    mov w16, #3
    ldr x9, [x0]
    cbz x9, .Lambiguity_parse_attempt
    ldr w9, [x9]
    cmp w9, #5
    cinc w16, w16, eq
.Lambiguity_parse_attempt:
    bl .Lparse_entry
    cmp w0, #11
    b.ne .Lambiguity_return
    ldr w9, [sp, #68]            /* max_full_restarts */
    cbz w9, .Lambiguity_do_backtrack
    ldr w10, [sp, #64]           /* full_restarts */
    add w10, w10, #1
    str w10, [sp, #64]
    cmp w10, w9
    b.hi .Lambiguity_outer_capacity
.Lambiguity_do_backtrack:
    ldr x20, [sp, #48]
    ldr w9, [x20, #16]
    str w9, [x20, #12]
    cbz w9, .Lambiguity_fallback
    sub w9, w9, #1
.Lambiguity_backtrack:
    ldr x10, [x20]
    add x10, x10, x9, lsl #3
    ldp w11, w12, [x10]
    ldr x13, [x19]
    ldr w14, [x13, #144]
    cmp w11, w14
    b.hs .Lbad_table_outer
    ldr x14, [x13, #160]
    add x14, x14, x11, lsl #4
    ldr w14, [x14, #12]
    add w15, w12, #1
    cmp w15, w14
    b.lo .Lambiguity_try_next
    cbz w9, .Lambiguity_fallback
    sub w9, w9, #1
    b .Lambiguity_backtrack
.Lambiguity_try_next:
    str w15, [x10, #4]
    add w9, w9, #1
    str w9, [x20, #12]
    str wzr, [x20, #16]
    b .Lambiguity_attempt
.Lambiguity_fallback:
    str wzr, [x20, #12]
    str wzr, [x20, #16]
    mov w9, #1
    str w9, [x20, #28]
    b .Lambiguity_attempt
.Lambiguity_return:
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp]
    add sp, sp, #80
    ret
.Lambiguity_bad_argument:
    mov w0, #2
    ldr x9, [sp, #32]
    cbz x9, .Lambiguity_return
    str w0, [x9, #80]
    b .Lambiguity_return
.Lambiguity_outer_capacity:
    mov w0, #10
    ldr x9, [sp, #32]
    cbz x9, .Lambiguity_return
    str w0, [x9, #80]
    b .Lambiguity_return
.Lbad_table_outer:
    mov w0, #6
    ldr x9, [sp, #32]
    cbz x9, .Lambiguity_return
    str w0, [x9, #80]
    b .Lambiguity_return
.Lambiguity_null_ambig:
    mov w9, #2
    str w9, [x0, #80]
    mov w0, #2
    ret

/* Fixed frame (2416 bytes) anchored at x29; dynamic buffers grow below sp.
 * 416: mode_count, 420: mode_frame_idx, 424: dyn_lookahead_hi
 * 428: classifier_count, 432: classifier_0, 436: runtime_flags
 * 440: cp_tail (monotonic), 444: undo_seq (monotonic)
 * 448: hash_table_ptr, 456: cp_base_ptr, 464: undo_base_ptr
 * 472: cached_productions, 480: cached_parse_gotos
 * 488: cached_reduction_actions, 496: cached_scope_actions, 504: cached_conflict_lookup
 * 2336: resume_control_ptr, 2352: cp_head, 2356: undo_hwm, 2360: fast_tables_ptr
 * 2368: tmp_lr, 2376: cached_lex_trans16, 2384: cached_lex_accept_loop
 * 2392: cached_mode_start_row, 2400: cached_mode_action_row, 2408: cached_mode_id, 2412: lex_mode_delim_state */
.Lparse_entry:
    cbz x0, .Lnull_argument
    sub sp, sp, #2416
    stp x29, x30, [sp]
    mov x29, sp
    str x1, [x29, #2304]
    str xzr, [x29, #2328]
    str x4, [x29, #2336]
    cmp w16, #3
    b.lo .Lnot_ambiguous_entry
    str x2, [x29, #2328]
.Lnot_ambiguous_entry:
    str w16, [x29, #416]
    stp x19, x20, [x29, #16]
    stp x21, x22, [x29, #32]
    stp x23, x24, [x29, #48]
    stp x25, x26, [x29, #64]
    stp x27, x28, [x29, #80]
    mov x19, x0
    mov w17, #0
    mov w27, #0
    str wzr, [x29, #428]
    str wzr, [x29, #432]
    str wzr, [x29, #436]
    str wzr, [x29, #440]
    str wzr, [x29, #444]
    str wzr, [x29, #2352]
    str wzr, [x29, #2356]
    stp xzr, xzr, [x29, #448]
    stp xzr, xzr, [x29, #464]
    stp xzr, xzr, [x29, #480]
    stp xzr, xzr, [x29, #496]
    str wzr, [x19, #36]
    str wzr, [x19, #52]
    str wzr, [x19, #76]
    str wzr, [x19, #80]
    str wzr, [x19, #84]
    str wzr, [x19, #88]
    mov w9, #-1
    str w9, [x19, #72]
    str w9, [x19, #92]
    ldr x20, [x19]
    cbz x20, .Lbad_argument
    ldr w9, [x20]
    ldr w10, [x29, #416]
    add w10, w10, #1
    cmp w9, w10
    b.ne .Lbad_abi
    ldr w9, [x20, #4]
    ldr w10, [x20, #8]
    ldr w11, [x20, #12]
    cmp w10, #2
    b.lo .Lbad_table
    adds w12, w10, w11
    b.cs .Lbad_table
    cmp w9, w12
    b.ne .Lbad_table
    cbz w11, .Lbad_table
    ldr w12, [x20, #28]
    cmp w12, w10
    b.lo .Lbad_table
    cmp w12, w9
    b.hs .Lbad_table
    ldr w9, [x20, #16]
    cbz w9, .Lbad_table
    ldr w9, [x20, #24]
    cbz w9, .Lbad_table
    mov x9, #32
.Lcheck_tables:
    ldr x10, [x20, x9]
    cbz x10, .Lbad_table
    add x9, x9, #8
    cmp x9, #80
    b.lo .Lcheck_tables
    ldr x9, [x20, #64]
    str x9, [x29, #472]
    ldr x9, [x20, #56]
    str x9, [x29, #480]
    ldr w9, [x29, #416]
    cbz w9, .Lmodes_initialized
    ldr w9, [x20, #88]
    cbnz w9, .Lmode_count_present
    ldr w10, [x29, #416]
    sub w10, w10, #2
    cmp w10, #2
    b.hi .Lbad_table
.Lmode_count_empty_valid:
    ldr w10, [x20, #92]
    cbnz w10, .Lbad_table
    str wzr, [x29, #416]
    b .Lmodes_initialized
.Lmode_count_present:
    cmp w9, #256
    b.hi .Lbad_table
    str w9, [x29, #416]
    ldr w9, [x20, #92]
    cbnz w9, .Lbad_table
    ldr x9, [x20, #96]
    cbz x9, .Lbad_table
    ldr x9, [x20, #104]
    cbz x9, .Lbad_table
    str wzr, [x29, #420]
    str xzr, [x29, #512]
    str xzr, [x29, #520]
    str xzr, [x29, #528]
.Lmodes_initialized:
    ldr x21, [x19, #8]
    ldr x28, [x19, #16]
    lsr x9, x28, #32
    cbnz x9, .Lbad_argument
    cbz x28, .Lsource_valid
    cbz x21, .Lbad_argument
.Lsource_valid:
    ldr x22, [x19, #24]
    ldr x23, [x19, #40]
    ldr x24, [x19, #56]
    cbz x22, .Lbad_argument
    cbz x23, .Lbad_argument
    cbz x24, .Lbad_argument
    ldr w9, [x19, #32]
    cbz w9, .Lnodes_full
    ldr w9, [x19, #48]
    cbz w9, .Lstack_full
    ldr w9, [x19, #64]
    ldr w10, [x19, #68]
    cmp w10, w9
    b.hi .Lbad_argument
    ldr w9, [x20]
    cmp w9, #3
    b.lo .Lnames_initialized
.Lcontext_metadata:
    ldr x9, [x29, #2304]
    cbz x9, .Lbad_argument
    ldr w10, [x20, #116]
    cbnz w10, .Lbad_table
    ldr w10, [x20, #112]
    cbz w10, .Lname_classifiers_valid
    ldr x10, [x20, #120]
    cbz x10, .Lbad_table
.Lname_classifiers_valid:
    ldr x10, [x20, #128]
    cbz x10, .Lbad_table
    ldr x10, [x20, #136]
    cbz x10, .Lbad_table
    ldr w10, [x20]
    cmp w10, #4
    b.eq .Lambiguity_metadata
    cmp w10, #5
    b.ne .Lcontext_names_supported
    ldr x10, [x20, #176]
    cbz x10, .Lbad_table
    ldr w10, [x20, #144]
    cbnz w10, .Lambiguity_metadata
    ldr w10, [x20, #148]
    cbnz w10, .Lbad_table
    ldr x10, [x20, #152]
    cbz x10, .Lbad_table
    b .Lcontext_names_supported
.Lambiguity_metadata:
    ldr w10, [x20, #144]
    cbz w10, .Lbad_table
    ldr w10, [x20, #148]
    cbz w10, .Lbad_table
    ldr x10, [x20, #152]
    cbz x10, .Lbad_table
    ldr x10, [x20, #160]
    cbz x10, .Lbad_table
    ldr x10, [x20, #168]
    cbz x10, .Lbad_table
.Lcontext_names_supported:
    str wzr, [x9, #12]
    str wzr, [x9, #28]
    ldr w10, [x9, #8]
    cbz w10, .Lname_bindings_valid
    ldr x10, [x9]
    cbz x10, .Lbad_argument
.Lname_bindings_valid:
    ldr w10, [x9, #24]
    cbnz w10, .Lname_scopes_present
    mov w0, #9
    b .Lstore_status
.Lname_scopes_present:
    ldr x10, [x9, #16]
    cbz x10, .Lbad_argument
    str wzr, [x10]
    mov w10, #1
    str w10, [x9, #28]
    /* Cache context table pointers and allocate O(1) name hash table if needed. */
    ldr x10, [x20, #128]
    str x10, [x29, #488]
    ldr x10, [x20, #136]
    str x10, [x29, #496]
    mov w14, #2                  /* runtime_flags bit 1: has_context */
    ldr x10, [x29, #2336]
    cbz x10, .Lcheck_classifiers
    ldr x10, [x10, #48]          /* resume.reserved0 bit 0: skip_context_actions */
    tbz x10, #0, .Lcheck_classifiers
    mov w14, #0
.Lcheck_classifiers:
    ldr w10, [x20, #112]
    str w10, [x29, #428]
    cbz w10, .Lcheck_active_conflicts
    orr w14, w14, #4             /* runtime_flags bit 2: has_classifiers */
    ldr x11, [x20, #120]
    ldr w12, [x11]
    str w12, [x29, #432]
    sub sp, sp, #1024
    mov x11, sp
    str x11, [x29, #448]
    movi v0.16b, #0xff
    mov w12, #16
.Linit_name_hash:
    stp q0, q0, [x11], #32
    stp q0, q0, [x11], #32
    subs w12, w12, #1
    b.ne .Linit_name_hash
.Lcheck_active_conflicts:
    ldr w10, [x20]
    cmp w10, #5
    b.ne .Lcheck_abi4_conflicts
    orr w14, w14, #8             /* runtime_flags bit 3: is_abi5 */
.Lcheck_abi4_conflicts:
    cmp w10, #4
    b.lo .Lstore_runtime_flags
    ldr x11, [x29, #2328]
    cbz x11, .Lstore_runtime_flags
    ldr w12, [x11, #28]
    cbnz w12, .Lstore_runtime_flags
    ldr w12, [x20, #144]
    cbz w12, .Lstore_runtime_flags
    orr w14, w14, #1             /* runtime_flags bit 0: has_active_conflicts */
    ldr x12, [x20, #152]
    str x12, [x29, #504]
    /* Checkpoint + undo buffers (56 KB) are allocated lazily on first conflict. */
.Lstore_runtime_flags:
    str w14, [x29, #436]
.Lnames_initialized:
    ldr x21, [x20, #48]
    str xzr, [x29, #2360]
    ldr x9, [x29, #2336]
    cbz x9, .Lfast_tables_init_done
    ldr x10, [x9, #56]               /* resume.reserved1 = fast_tables_ptr */
    cbz x10, .Lfast_tables_init_done
    str x10, [x29, #2360]            /* fast_tables_ptr */
    ldp x11, x12, [x10, #32]         /* lex_trans16, lex_accept_loop */
    str x11, [x29, #2376]
    str x12, [x29, #2384]
    mov w9, #-1
    str w9, [x29, #2408]             /* cached_mode_id = -1 (cold) */
    ldr w14, [x29, #436]
    orr w14, w14, #256               /* runtime_flags bit 8: has_fast_lexer */
    ldr x11, [x10, #56]              /* fast_tables.flags */
    tbz x11, #0, .Lfast_tables_no_comb
    mov x21, x10                     /* x21 = fast_tables_ptr when comb active */
    orr w14, w14, #512               /* runtime_flags bit 9: has_fast_comb */
.Lfast_tables_no_comb:
    str w14, [x29, #436]
    /* Preload NEON constants for 16B parallel tbl DFA self-loop engine (v18, v19). */
    movz x9, #0x0201
    movk x9, #0x0804, lsl #16
    movk x9, #0x2010, lsl #32
    movk x9, #0x8040, lsl #48
    dup v18.2d, x9
    movi v19.16b, #7
.Lfast_tables_init_done:
    ldr x24, [x20, #72]
    /* Keep action and flag tables in registers throughout parsing. */
    stp wzr, wzr, [x29, #112]
    str wzr, [x29, #120]
    /* Fast SIMD scan of symbol_flags[2..terminal_count] for layout bits (2..4). */
    ldr x9, [x20, #72]
    ldr w10, [x20, #8]
    mov w11, #2
    movi v0.16b, #0
    mov w12, #0
    add x13, x9, #8
    sub w14, w10, #2
.Llayout_simd:
    cmp w14, #4
    b.lo .Llayout_simd_tail
    ldr q1, [x13], #16
    orr v0.16b, v0.16b, v1.16b
    sub w14, w14, #4
    b .Llayout_simd
.Llayout_simd_tail:
    cbz w14, .Llayout_simd_reduce
    ldr w15, [x13], #4
    orr w12, w12, w15
    sub w14, w14, #1
    b .Llayout_simd_tail
.Llayout_simd_reduce:
    ext v1.16b, v0.16b, v0.16b, #8
    orr v0.16b, v0.16b, v1.16b
    fmov x13, d0
    orr x13, x13, x13, lsr #32
    orr w12, w12, w13
    tst w12, #0x1c
    b.eq .Llayout_symbols_done
.Llayout_symbols:
    cmp w11, w10
    b.hs .Llayout_symbols_done
    ldr w12, [x9, x11, lsl #2]
    tbz w12, #2, .Llayout_check_indent
    str w11, [x29, #112]
.Llayout_check_indent:
    tbz w12, #3, .Llayout_check_dedent
    str w11, [x29, #116]
.Llayout_check_dedent:
    tbz w12, #4, .Llayout_symbol_next
    str w11, [x29, #120]
.Llayout_symbol_next:
    add w11, w11, #1
    b .Llayout_symbols
.Llayout_symbols_done:
    ldr w9, [x20]
    cmp w9, #5
    b.ne .Llayout_prefix_checked
    ldp w9, w10, [x29, #112]
    ldr w11, [x29, #120]
    orr w9, w9, w10
    orr w9, w9, w11
    cbnz w9, .Lbad_table
.Llayout_prefix_checked:
    ldr w9, [x29, #112]
    cbz w9, .Llayout_initialized
    ldr w10, [x29, #116]
    ldr w11, [x29, #120]
    cbz w10, .Lbad_table
    cbz w11, .Lbad_table
    str wzr, [x19, #68]
    stp wzr, wzr, [x29, #124]
    stp wzr, wzr, [x29, #132]
    mov w9, #1
    str w9, [x29, #140]
    str wzr, [x29, #160]
    ldr w9, [x29, #436]
    orr w9, w9, #16              /* runtime_flags bit 4: has_layout */
    str w9, [x29, #436]
.Llayout_initialized:
    mov w9, #-1
    stp wzr, w9, [x23]
    mov w27, #1
    mov x25, #0
    mov x26, #0
    ldr x9, [x29, #2336]
    cbz x9, .Lresume_init_done
    ldr x10, [x9]
    cbz x10, .Lresume_init_done
    ldr w10, [x9, #8]
    cbz w10, .Lresume_init_done
    ldr w10, [x29, #436]
    orr w10, w10, #64            /* runtime_flags bit 6: capture_enabled */
    ldr w11, [x9, #32]
    cbnz w11, .Lresume_activate
    /* Fresh parse with snapshot capture enabled: reset capture cursor. */
    str wzr, [x9, #12]
    ldr w11, [x9, #16]
    str w11, [x9, #20]
    str w11, [x29, #2344]
    str wzr, [x9, #24]
    str wzr, [x9, #28]
    str w10, [x29, #436]
    b .Lresume_init_done
.Lresume_activate:
    orr w10, w10, #32            /* runtime_flags bit 5: resume_active */
    str w10, [x29, #436]
    ldr w11, [x9, #20]
    str w11, [x29, #2344]
    ldr w11, [x9, #36]           /* resume_snap_idx */
    ldr w12, [x9, #8]            /* snap_cap */
    cmp w11, w12
    b.hs .Lbad_argument
    ldr w13, [x9, #12]           /* snap_count */
    cmp w13, w12
    b.hi .Lbad_argument
    ldr x12, [x9]                /* snaps base */
    add x12, x12, x11, lsl #9
    add x12, x12, x11, lsl #7    /* snap_ptr = snaps + idx * 640 */
    ldp w25, w26, [x12]          /* src_pos, tok_idx */
    cmp x25, x28
    b.hi .Lbad_argument
    ldr w13, [x19, #64]          /* token_capacity */
    cmp w26, w13
    b.hi .Lbad_argument
    ldp w17, w27, [x12, #8]      /* node_count, stack_len */
    ldr w13, [x19, #32]
    cmp w17, w13
    b.hi .Lbad_argument
    cbz w27, .Lbad_argument
    ldr w13, [x19, #48]
    cmp w27, w13
    b.hi .Lbad_argument
    /* Validate resumed parser stack states against grammar->state_count. */
    ldr w13, [x20, #16]
    mov w0, #0
.Lresume_check_stack:
    ldr x1, [x23, x0, lsl #3]
    cmp w1, w13
    b.hs .Lbad_argument
    add w0, w0, #1
    cmp w0, w27
    b.lo .Lresume_check_stack
    ldr w11, [x9, #40]           /* resume_reused_tokens */
    str w11, [x19, #88]
    /* Restore mode frame 0 if mode grammar. */
    ldr w11, [x29, #416]
    cbz w11, .Lresume_check_layout
    ldr w0, [x12, #72]           /* mode_frame0.mode_id */
    cmp w0, w11
    b.hs .Lbad_argument
    ldr w0, [x12, #92]           /* mode_frame0.delim_state must be 0 */
    cbnz w0, .Lbad_argument
    str wzr, [x29, #420]
    ldp x0, x1, [x12, #72]
    str x0, [x29, #512]
    str x1, [x29, #520]
    ldr x0, [x12, #88]
    str x0, [x29, #528]
    ldr w0, [x12, #96]
    str w0, [x29, #2048]
.Lresume_check_layout:
    tbz w10, #4, .Lresume_check_names
    ldp w0, w1, [x12, #24]       /* depth, brackets */
    cmp w0, #7
    b.hi .Lbad_argument
    str w26, [x19, #68]          /* layout fresh-lex appends at tok_idx */
    stp w0, w1, [x29, #124]
    ldp w0, w1, [x12, #32]       /* line_start_offset, at_line_start */
    str w0, [x29, #132]
    str wzr, [x29, #136]         /* pending = 0 */
    str w1, [x29, #140]
    ldp x0, x1, [x12, #40]       /* indent_stack[0..4] */
    stp x0, x1, [x29, #160]
    ldp x0, x1, [x12, #56]       /* indent_stack[4..8] */
    stp x0, x1, [x29, #176]
.Lresume_check_names:
    tbz w10, #1, .Lresume_init_done
    ldr w11, [x12, #16]          /* snap.binding_count */
    cbz w11, .Lresume_init_done
    ldr x1, [x29, #2304]
    ldr w2, [x1, #8]             /* binding_capacity */
    cmp w11, w2
    b.hi .Lbad_argument
    str w11, [x1, #12]           /* names->binding_count = snap.binding_count */
    ldr x13, [x29, #448]         /* hash_table_ptr */
    cbz x13, .Lresume_init_done
    ldr x14, [x1]                /* bindings base */
    ldr x15, [x19, #8]           /* source base */
    mov w0, #0
.Lresume_rebuild_hash:
    add x2, x14, x0, lsl #4
    ldp w4, w7, [x2]
    cmp w4, w7
    b.hs .Lbad_argument
    cmp w7, w28
    b.hi .Lbad_argument
    sub w5, w7, w4
    ldrb w6, [x15, x4]
    sub w7, w7, #1
    ldrb w7, [x15, x7]
    eor w6, w6, w5
    eor w6, w6, w7, lsl #3
    and w6, w6, #255
    ldr w7, [x13, x6, lsl #2]
    str w7, [x2, #12]
    str w0, [x13, x6, lsl #2]
    add w0, w0, #1
    cmp w0, w11
    b.lo .Lresume_rebuild_hash
.Lresume_init_done:
    ldr w16, [x29, #436]
    ldr x30, [x20, #8]
.Lconsume:
    tbz w16, #6, .Lconsume_fetch
    ldr w10, [x29, #2344]        /* cached next_capture_tok */
    cmp w26, w10
    b.hs .Ltry_capture
.Lconsume_fetch:
    tbnz w16, #4, .Lconsume_layout
    b .Lnext_token               /* zero-call tail branch: x30 stays live! */
.Lconsume_layout:
    bl .Llayout_next
    cmn w0, #1
    b.eq .Lreturn_status
    ldr x30, [x20, #8]
.Lconsumed_token_fast:
    stp w0, w1, [x29, #96]
    str w2, [x29, #104]
    sub w9, w27, #1
    add x9, x23, x9, lsl #3
    ldr w9, [x9]
    mov w11, w0
    b .Laction_have_sym
.Laction:
    sub w9, w27, #1
    add x9, x23, x9, lsl #3
    ldr w9, [x9]
.Laction_valid_state:
    ldr w11, [x29, #96]
.Laction_have_sym:
    tbz w16, #2, .Lname_classified
    ldr w12, [x29, #428]
    cmp w12, #1
    b.ne .Lcall_classify_name
    ldr w13, [x29, #432]
    cmp w11, w13
    b.ne .Lname_classified
.Lcall_classify_name:
    mov w0, w11
    bl .Lclassify_name
    cmn w0, #1
    b.eq .Lreturn_status
    mov w11, w0
    ldr x30, [x20, #8]
.Lname_classified:
    str w11, [x29, #2312]
    cmp w11, w30
    b.hs .Lbad_table
.Laction_classified_fast:
    tbz w16, #9, .Laction_slow
    /* FastTables comb action lookup: fuses parse_actions + conflict_lookup + scope_actions,
     * with ZERO multiply and 3x-11x smaller cache footprint! */
    ldp x14, x15, [x21]              /* x14 = act_meta, x15 = act_comb */
    ldr x12, [x14, x9, lsl #3]       /* lo32 = base, hi32 = check_id */
    add w13, w12, w11                /* comb_idx = base + sym */
    ldr w10, [x15, x13, lsl #2]      /* hi16 = check, lo16 = enc */
    lsr x12, x12, #32
    cmp w12, w10, lsr #16
    b.ne .Lft_action_zero
    tbnz w10, #15, .Lft_reduce       /* ~70%: REDUCE(enc & 0x7FFF) */
    and w10, w10, #0xffff
    cmp w10, #0x4000
    b.hs .Lft_action_high
    /* ~29%: SHIFT_NO_SCOPE(target = w10). Zero scope_actions or conflict_lookup fetch! */
    mov w12, #0
    b .Lshift_no_scope
.Lft_action_high:
    cmp w10, #0x7000
    b.hs .Lft_conflict_or_accept
    /* SHIFT_WITH_SCOPE: target = w10 - 0x4000 */
    sub w10, w10, #0x4000
    mov w12, #0
    tbz w16, #1, .Lshift_no_scope
    umaddl x9, w9, w30, x11
    ldr x12, [x29, #496]
    ldr w12, [x12, x9, lsl #2]
    b .Lshift_no_scope
.Lft_conflict_or_accept:
    sub w8, w10, #0x7000
    cmp w8, #0xfff
    b.eq .Laccept
    /* CONFLICT: w8 = w10 - 0x7000 (skips 5.7 MB conflict_lookup table!) */
    umaddl x9, w9, w30, x11
    tbnz w16, #0, .Lambiguity_conflict_decoded
    /* Fallback mode: execute primary choice[0] directly. */
    ldr w13, [x20, #144]
    cmp w8, w13
    b.hs .Lbad_table
    ldr x13, [x20, #160]
    add x13, x13, x8, lsl #4
    ldr w14, [x13, #8]
    ldr w15, [x13, #12]
    cbz w15, .Lbad_table
    ldr w13, [x20, #148]
    cmp w14, w13
    b.hs .Lbad_table
    ldr x13, [x20, #168]
    ldr w10, [x13, x14, lsl #2]
    b .Laction_ready
.Lft_action_zero:
    tbz w16, #3, .Lsyntax_error
    umaddl x9, w9, w30, x11
    mov w10, #0
    b .Lprefix_check_abi5
.Laction_slow:
    umaddl x9, w9, w30, x11
    ldr w10, [x21, x9, lsl #2]
    /* Preserve every raw action, including reductions. Commit a prefix only once. */
    cbnz w10, .Lprefix_checked
    tbz w16, #3, .Lprefix_checked
.Lprefix_check_abi5:
    ldr w12, [x29, #96]
    cmp w11, w12
    b.ne .Lprefix_checked
    ldr x12, [x20, #176]
    add x12, x12, x11, lsl #3
    ldp w0, w1, [x12]
    cmn w0, #1
    b.ne .Lprefix_enabled
    cbnz w1, .Lbad_table
    b .Lprefix_checked
.Lprefix_enabled:
    cmp w11, #2
    b.lo .Lbad_table
    cmp w0, #2
    b.lo .Lbad_table
    cmp w0, w30
    b.hs .Lbad_table
    cmp w0, w11
    b.eq .Lbad_table
    cbz w1, .Lbad_table
    ldr w6, [x24, x11, lsl #2]
    bic w6, w6, #1
    cbnz w6, .Lbad_table
    ldr w6, [x24, x0, lsl #2]
    bic w6, w6, #1
    cbnz w6, .Lbad_table
    ldr x12, [x20, #176]
    add x12, x12, x0, lsl #3
    ldp w6, w7, [x12]
    cmn w6, #1
    b.ne .Lbad_table
    cbnz w7, .Lbad_table
    sub x2, x9, x11
    add x2, x2, x0
    ldr x12, [x20, #48]
    ldr w3, [x12, x2, lsl #2]
    cbz w3, .Lprefix_checked
    ldp w4, w5, [x29, #100]
    sub w6, w5, w4
    cmp w1, w6
    b.hs .Lbad_table
    add w4, w4, w1
    ldr x6, [x19, #8]
    ldrb w8, [x6, x4]
    and w8, w8, #0xc0
    cmp w8, #0x80
    b.eq .Lbad_table
    /* Fresh, non-layout attempts cannot have a cached suffix. */
    cbz w26, .Lbad_table
    ldr w6, [x19, #68]
    cmp w26, w6
    b.ne .Lbad_table
    cmp w25, w5
    b.ne .Lbad_table
    sub w6, w26, #1
    ldr x7, [x19, #56]
    add x7, x7, x6, lsl #4
    ldr w6, [x7]
    cmp w6, w11
    b.ne .Lbad_table
    ldr w6, [x7, #4]
    ldr w8, [x29, #100]
    cmp w6, w8
    b.ne .Lbad_table
    ldr w6, [x7, #8]
    cmp w6, w5
    b.ne .Lbad_table
    ldr w13, [x20, #88]
    mov w14, #0
    ldr x12, [x20, #104]
.Lprefix_modes:
    cmp w14, w13
    b.hs .Lprefix_commit
    umaddl x15, w14, w30, x11
    ldr x15, [x12, x15, lsl #3]
    cbnz x15, .Lbad_table
    umaddl x15, w14, w30, x0
    ldr x15, [x12, x15, lsl #3]
    cbnz x15, .Lbad_table
    add w14, w14, #1
    b .Lprefix_modes
.Lprefix_commit:
    str w0, [x29, #96]
    str w0, [x29, #2312]
    str w4, [x29, #104]
    str w0, [x7]
    str w4, [x7, #8]
    mov w25, w4
    mov x9, x2
    mov w10, w3
.Lprefix_checked:
    tbz w16, #0, .Laction_ready
    ldr x13, [x29, #504]
    ldr w8, [x13, x9, lsl #2]
    cbz w8, .Laction_ready
    sub w8, w8, #1
.Lambiguity_conflict_decoded:
    ldr w13, [x20, #144]
    cmp w8, w13
    b.hs .Lbad_table
    ldr x12, [x29, #2328]
    ldr x13, [x20, #160]
    add x13, x13, x8, lsl #4
    ldr w14, [x13, #8]
    ldr w15, [x13, #12]
    cbz w15, .Lbad_table
    add x1, x14, x15
    ldr w2, [x20, #148]
    cmp x1, x2
    b.hi .Lbad_table
    ldr w0, [x12, #16]
    ldr w1, [x12, #12]
    ldr x2, [x12]
    cmp w0, w1
    b.lo .Lambiguity_decision_exists
    ldr w3, [x12, #8]
    cmp w0, w3
    b.hs .Lambiguity_capacity
    add x2, x2, x0, lsl #3
    stp w8, wzr, [x2]
    add w1, w0, #1
    str w1, [x12, #12]
    mov w4, #0
    b .Lambiguity_decision_ready
.Lambiguity_decision_exists:
    add x2, x2, x0, lsl #3
    ldp w3, w4, [x2]
    cmp w3, w8
    b.ne .Lambiguity_decision_reset
    cmp w4, w15
    b.hs .Lbad_table
    b .Lambiguity_decision_ready
.Lambiguity_decision_reset:
    stp w8, wzr, [x2]
    add w1, w0, #1
    str w1, [x12, #12]
    mov w4, #0
.Lambiguity_decision_ready:
    add w1, w0, #1
    str w1, [x12, #16]
    /* Push an in-place rollback checkpoint whenever untried choices remain. */
    add w2, w4, #1
    cmp w2, w15
    b.hs .Lambiguity_select_action
    ldr x6, [x29, #456]
    cbnz x6, .Lambiguity_cp_have_buf
    /* Lazily allocate 73,728B (8192B 64-entry cp ring + 65536B 4096x16B undo ring) with 4KB probing. */
    mov w5, #18
.Lprobe_cp_stack:
    sub sp, sp, #4096
    ldr wzr, [sp]
    subs w5, w5, #1
    b.ne .Lprobe_cp_stack
    mov x6, sp
    str x6, [x29, #456]
    add x7, x6, #8192
    str x7, [x29, #464]
.Lambiguity_cp_have_buf:
    ldr w5, [x29, #440]          /* cp_tail */
    ldr w2, [x29, #2352]         /* cp_head */
    sub w3, w5, w2
    cmp w3, #64
    b.lo .Lambiguity_cp_slot
    add w2, w2, #1               /* ring evict oldest checkpoint only */
    str w2, [x29, #2352]
.Lambiguity_cp_slot:
    and w2, w5, #63
    add x6, x6, x2, lsl #7
    stp w0, w8, [x6]
    stp w4, w15, [x6, #8]
    stp w14, w27, [x6, #16]
    stp w17, w25, [x6, #24]
    ldr w7, [x19, #68]
    stp w26, w7, [x6, #32]
    ldp w1, w2, [x29, #96]
    stp w1, w2, [x6, #40]
    ldr w1, [x29, #104]
    ldr w2, [x29, #2312]
    stp w1, w2, [x6, #48]
    str x9, [x6, #56]
    ldr x1, [x29, #2304]
    ldr w2, [x1, #12]
    ldr w3, [x1, #28]
    stp w2, w3, [x6, #64]
    ldr w2, [x29, #444]
    ldr w3, [x19, #76]
    stp w2, w3, [x6, #72]
    ldr w2, [x19, #92]
    ldr w3, [x29, #420]
    stp w2, w3, [x6, #80]
    cbz w26, .Lambiguity_cp_no_prev_tok
    sub w1, w26, #1
    ldr x2, [x19, #56]
    add x2, x2, x1, lsl #4
    ldr w1, [x2]
    ldr w2, [x2, #8]
    stp w1, w2, [x6, #88]
    b .Lambiguity_cp_mode
.Lambiguity_cp_no_prev_tok:
    stp wzr, wzr, [x6, #88]
.Lambiguity_cp_mode:
    ldr w1, [x29, #416]
    cbz w1, .Lambiguity_cp_done
    add x1, x29, #512
    add w2, w3, w3, lsl #1
    add x1, x1, x2, lsl #3
    ldp x2, x7, [x1]
    stp x2, x7, [x6, #96]
    ldr x2, [x1, #16]
    add x1, x29, #2048
    ldr w7, [x1, x3, lsl #2]
    str x2, [x6, #112]
    str w7, [x6, #120]
.Lambiguity_cp_done:
    add w5, w5, #1
    str w5, [x29, #440]
    orr w16, w16, #128           /* runtime_flags bit 7: cp_active */
    str w16, [x29, #436]
.Lambiguity_select_action:
    add w14, w14, w4
    ldr x13, [x20, #168]
    ldr w10, [x13, x14, lsl #2]
.Laction_ready:
    /* Hot dispatch order: ~70% reduces (bit 31 set), ~30% shifts; errors/accept cold. */
    tbnz w10, #31, .Lreduce
    subs w10, w10, #1
    ldr w11, [x20, #16]
    cmp w10, w11
    b.hs .Laction_special

    /* Shift path: w12 carries shift scope_action (0 if none), preserved across node allocation. */
    mov w12, #0
    tbz w16, #1, .Lshift_no_scope
    ldr x12, [x29, #496]
    ldr w12, [x12, x9, lsl #2]
.Lshift_no_scope:
    ldr w9, [x19, #48]
    cmp w27, w9
    b.hs .Lstack_full
    ldr w0, [x29, #2312]
    ldr w1, [x24, x0, lsl #2]
    and w1, w1, #1
    ldp w2, w3, [x29, #100]
    cmp w0, #1
    b.ne .Lshift_allocate
    tbnz w16, #5, .Lresume_fallback
    orr w1, w1, #6
    bl .Lrecord_error
    ldr x30, [x20, #8]
.Lshift_allocate:
    ldr w4, [x19, #32]
    cmp w17, w4
    b.hs .Lnodes_full
    add x6, x22, x17, lsl #5
    stp w0, w1, [x6]
    stp w2, w3, [x6, #8]
    mov w7, #-1
    stp w7, w7, [x6, #16]
    stp w7, w7, [x6, #24]
    add x9, x23, x27, lsl #3
    stp w10, w17, [x9]
    add w17, w17, #1
    add w27, w27, #1
    cbz w12, .Lconsume
    mov w0, w12
    bl .Lname_scope_action
    cmn w0, #1
    b.eq .Lreturn_status
    ldr x30, [x20, #8]
    b .Lconsume
.Laction_special:
    cmn w10, #1
    b.eq .Lsyntax_error
    mov w11, #0x7ffffffe
    cmp w10, w11
    b.eq .Laccept
    b .Lbad_table

.Lft_reduce:
    and w9, w10, #0x7fff
    ldr x14, [x21, #64]              /* x14 = fast_prods (4B/prod, hot in L1!) */
    ldr w14, [x14, x9, lsl #2]       /* nt_idx(0..13) | named(14) | has_act(15) | rhs_len(16..31) */
    tbz w16, #1, .Lft_reduce_no_prod_store
    tst w14, #0x8000                 /* has_reduce_action? */
    csinv w15, w9, wzr, ne           /* prod if has_reduce_action else -1 (branchless!) */
    str w15, [x29, #2316]
.Lft_reduce_no_prod_store:
    and w0, w14, #0x3fff             /* nonterm_idx (ZERO sub!) */
    lsr w11, w14, #16                /* rhs_len */
    add w10, w0, w30                 /* lhs = nonterm_idx + term_count */
    cmp w11, w27
    b.hs .Lbad_table
    sub w9, w27, w11
    add x12, x23, x9, lsl #3
.Lft_reduce_goto:
    /* Hoisted comb goto lookup (ZERO multiply, 13x-31x smaller table!). */
    ldr w3, [x12, #-8]               /* uncovered state */
    ldp x14, x15, [x21, #16]         /* x14 = goto_meta, x15 = goto_comb */
    ldr x14, [x14, x3, lsl #3]       /* lo32 = base, hi32 = check_id */
    add w3, w14, w0                  /* comb_idx = base + nonterm_idx */
    ldr w0, [x15, x3, lsl #2]        /* hi16 = check, lo16 = goto_state */
    lsr x14, x14, #32
    cmp w14, w0, lsr #16
    b.ne .Lbad_table
    and w0, w0, #0xffff
    b .Lreduce_undo_check

.Lreduce:
    mvn w9, w10
    ldr w10, [x20, #20]
    cmp w9, w10
    b.hs .Lbad_table
    tbz w16, #1, .Lreduce_no_prod_store
    str w9, [x29, #2316]
.Lreduce_no_prod_store:
    ldr x10, [x29, #472]
    add x10, x10, x9, lsl #3
    ldp w10, w11, [x10]
    sub w0, w10, w30                 /* nonterm_idx = lhs - term_count */
    lsr x4, x30, #32                 /* w4 = nonterm_count */
    cmp w0, w4                       /* unsigned check: term_count <= lhs < symbol_count */
    b.hs .Lbad_table
    cmp w11, w27
    b.hs .Lbad_table
    sub w9, w27, w11
    add x12, x23, x9, lsl #3
    tbnz w16, #9, .Lft_reduce_goto
    /* Hoist parse_gotos load BEFORE node allocation/linking to hide L2 latency! */
    ldr w3, [x12, #-8]               /* uncovered state */
    umaddl x3, w3, w4, x0            /* goto cell index */
    ldr x4, [x29, #480]              /* cached_parse_gotos */
    ldr w0, [x4, x3, lsl #2]         /* w0 = preloaded goto_state */
.Lreduce_undo_check:
    /* Log popped stack entries into the 4096x16B circular undo ring when cp_active (bit 7). */
    tbz w16, #7, .Lreduce_undo_done
    cbz w11, .Lreduce_undo_done
    ldr w6, [x29, #444]
    add w7, w6, w11
    ldr x8, [x29, #464]
    cmp w11, #1
    b.ne .Lreduce_undo_multi
    and w15, w6, #4095
    add x8, x8, x15, lsl #4
    ldp w1, w2, [x12]
    stp w9, w1, [x8]
    str w2, [x8, #8]
    str w7, [x29, #444]
    b .Lreduce_single
.Lreduce_undo_multi:
    mov w14, #0
.Lreduce_undo_loop:
    add w15, w6, w14
    and w15, w15, #4095
    add x3, x8, x15, lsl #4
    add w15, w9, w14
    add x1, x12, x14, lsl #3
    ldp w2, w4, [x1]
    stp w15, w2, [x3]
    str w4, [x3, #8]
    add w14, w14, #1
    cmp w14, w11
    b.lo .Lreduce_undo_loop
    str w7, [x29, #444]
.Lreduce_undo_done:
    cmp w11, #1
    b.eq .Lreduce_single
    cmp w11, #2
    b.eq .Lreduce_pair
    ldr w1, [x24, x10, lsl #2]
    and w1, w1, #1
    cbz w11, .Lreduce_empty
    /* rhs_len >= 3: single pass over children (w0 holds preloaded goto_state). */
    ldr w4, [x19, #32]
    cmp w17, w4
    b.hs .Lnodes_full
    mov w13, w17
    ldr w7, [x12, #4]
    cmp w7, w13
    b.hs .Lbad_table
    add x5, x22, x7, lsl #5
    ldr w2, [x5, #8]
    ldr w6, [x5, #4]
    str w13, [x5, #28]
    add x14, x22, x13, lsl #5
    str w7, [x14, #16]
    mov w15, #1
.Lreduce_children:
    add x9, x12, x15, lsl #3
    ldr w7, [x9, #4]
    cmp w7, w13
    b.hs .Lbad_table
    add x8, x22, x7, lsl #5
    ldr w9, [x8, #4]
    orr w6, w6, w9
    str w13, [x8, #28]
    str w7, [x5, #24]
    mov x5, x8
    add w15, w15, #1
    cmp w15, w11
    b.lo .Lreduce_children
    ldr w3, [x5, #12]
    tst w6, #6
    cset w9, ne
    orr w1, w1, w9, lsl #2
    stp w10, w1, [x14]
    stp w2, w3, [x14, #8]
    str w7, [x14, #20]
    mov w7, #-1
    stp w7, w7, [x14, #24]
    add w17, w17, #1
    b .Lreduce_goto_nonempty
.Lreduce_empty:
    /* Empty reduction grows the stack by 1: check both capacities before mutating node_count. */
    ldr w4, [x19, #48]
    cmp w27, w4
    b.hs .Lstack_full
    ldr w4, [x19, #32]
    cmp w17, w4
    b.hs .Lnodes_full
    ldr w2, [x29, #100]
    mov w13, w17
    add x14, x22, x13, lsl #5
    stp w10, w1, [x14]
    stp w2, w2, [x14, #8]
    mov w7, #-1
    stp w7, w7, [x14, #16]
    stp w7, w7, [x14, #24]
    add w17, w17, #1
.Lreduce_goto_nonempty:
    /* w0 = preloaded goto_state, w11 = rhs_len, w13 = parent node, x12 = &stack[new_base]. */
    mov w9, w0
    ldr w4, [x20, #16]
    cmp w9, w4
    b.hs .Lbad_table
    sub w5, w27, w11
    stp w9, w13, [x12]
    add w27, w5, #1
    tbz w16, #1, .Lreduce_fast_next
    ldr w0, [x29, #2316]
    tbnz w0, #31, .Lreduce_fast_next /* -1 from fast_prods: 99.5% skip 16B reduction_actions! */
    ldr x12, [x29, #488]
    add x2, x12, x0, lsl #4
    ldp x3, x4, [x2]
    orr x5, x3, x4
    cbz x5, .Lreduce_fast_next
    mov w1, w13
    bl .Lname_reduce_action
    cmn w0, #1
    b.eq .Lreturn_status
    ldr x30, [x20, #8]
    b .Laction
.Lreduce_fast_next:
    ldr w11, [x29, #2312]
    b .Laction_classified_fast

/* Binary productions (rhs_len == 2): link both children straight-line with preloaded goto_state (w0). */
.Lreduce_pair:
    ldr w5, [x12, #4]
    ldr w7, [x12, #12]
    cmp w5, w17
    b.hs .Lbad_table
    cmp w7, w17
    b.hs .Lbad_table
    ldr w4, [x19, #32]
    cmp w17, w4
    b.hs .Lnodes_full
    add x14, x22, x5, lsl #5
    add x8, x22, x7, lsl #5
    ldr w2, [x14, #8]
    ldr w3, [x8, #12]
    ldr w6, [x14, #4]
    ldr w9, [x8, #4]
    orr w6, w6, w9
    ldr w1, [x24, x10, lsl #2]
    and w1, w1, #1
    tst w6, #6
    cset w9, ne
    orr w1, w1, w9, lsl #2
    mov w13, w17
    add x6, x22, x13, lsl #5
    stp w10, w1, [x6]
    stp w2, w3, [x6, #8]
    stp w5, w7, [x6, #16]
    mov w9, #-1
    stp w9, w9, [x6, #24]
    stp w7, w13, [x14, #24]
    str w13, [x8, #28]
    add w17, w17, #1
    b .Lreduce_goto_nonempty

/* Unit productions (rhs_len == 1): link first child, then enter fused unit-reduction chain
 * keeping (start, end, err_bit, sym, node_cap, goto_row, state, node) live in registers with
 * ZERO stack writes and ZERO redundant undo-log entries across back-to-back unit reductions! */
.Lreduce_single:
    ldr w5, [x12, #4]
    cmp w5, w17
    b.hs .Lbad_table
    add x14, x22, x5, lsl #5
    ldp w2, w3, [x14, #8]
    ldr w1, [x24, x10, lsl #2]
    and w1, w1, #1
    ldr w9, [x14, #4]
    tst w9, #6
    cset w9, ne
    lsl w6, w9, #2                   /* w6 = invariant err_bit (0 or 4) */
    orr w1, w1, w6
    ldr w4, [x19, #32]               /* w4 = invariant node_capacity */
    cmp w17, w4
    b.hs .Lnodes_full
    mov w13, w17
    add x8, x22, x13, lsl #5
    stp w10, w1, [x8]
    stp w2, w3, [x8, #8]
    stp w5, w5, [x8, #16]
    mov w7, #-1
    stp w7, w7, [x8, #24]
    str w13, [x14, #28]
    add w17, w17, #1
    mov w9, w0
    tbnz w16, #9, .Lreduce_single_comb_check
    ldr w5, [x20, #16]
    cmp w9, w5
    b.hs .Lbad_table
    tbnz w16, #1, .Lreduce_single_ctx_flush
    tst w16, #15                     /* conflicts (0), context (1), classifiers (2), or ABI5 (3)? */
    b.ne .Lreduce_single_slow_flush
    tbz w16, #8, .Lreduce_single_slow_flush /* raw unvalidated C-ABI? */
    /* Enter fused dense unit-reduction chain (Go, Python, Bash, JSON, TOML, HTML, SQL).
     * Uses packed 4B fast_prods (no symbol_flags load!) and overlaps goto load with node writes! */
    ldr w0, [x12, #-8]               /* uncovered_state (INVARIANT!) */
    lsr x1, x30, #32                 /* nonterm_count */
    ldr x8, [x29, #480]              /* cached_parse_gotos */
    umaddl x0, w0, w1, xzr
    add x8, x8, x0, lsl #2           /* x8 = &parse_gotos[uncovered_state * nonterm_count] */
    ldr x7, [x29, #2360]             /* fast_tables_ptr */
    ldr x7, [x7, #64]                /* x7 = fast_prods (4B/prod!) */
    ldr w11, [x29, #2312]            /* classified_sym (INVARIANT!) */
.Ldense_unit_chain:
    umaddl x0, w9, w30, x11
    ldr w10, [x21, x0, lsl #2]
    tbz w10, #31, .Ldense_chain_exit_nonreduce
    mvn w0, w10
    ldr w1, [x7, x0, lsl #2]         /* fast_prods[prod]: nt_idx|named|act|rhs_len */
    lsr w10, w1, #15
    cmp w10, #2                      /* rhs_len == 1 && !has_reduce_action? */
    b.ne .Ldense_chain_exit_multi
    and w0, w1, #0x3fff              /* nonterm_idx (ZERO sub!) */
    ldr w9, [x8, x0, lsl #2]         /* 1-load goto_state (overlaps node writes!) */
    cmp w17, w4
    b.hs .Lnodes_full
    add x10, x22, x17, lsl #5
    add w0, w0, w30                  /* lhs */
    ubfx w1, w1, #14, #1             /* is_named (ZERO symbol_flags load!) */
    orr w1, w1, w6
    stp w0, w1, [x10]
    stp w2, w3, [x10, #8]
    stp w13, w13, [x10, #16]
    mov w1, #-1
    stp w1, w1, [x10, #24]
    add x1, x22, x13, lsl #5
    str w17, [x1, #28]
    cmp w9, w5
    b.hs .Lbad_table
    mov w13, w17
    add w17, w17, #1
    b .Ldense_unit_chain
.Ldense_chain_exit_nonreduce:
    stp w9, w13, [x12]
    b .Laction_ready
.Ldense_chain_exit_multi:
    stp w9, w13, [x12]
    mvn w10, w0
    b .Lreduce
.Lreduce_single_slow_flush:
    stp w9, w13, [x12]
    ldr w11, [x29, #2312]
    b .Laction_classified_fast
.Lreduce_single_ctx_flush:
    stp w9, w13, [x12]
    b .Lreduce_single_ctx

.Lreduce_single_comb_check:
    /* Comb grammar (C, C++, TS, Rust, PHP, Java, C#): check context on first unit reduce. */
    tbz w16, #1, .Lft_unit_chain_enter
    ldr w0, [x29, #2316]
    tbz w0, #31, .Lreduce_single_ctx_flush
.Lft_unit_chain_enter:
    /* Software-pipelined comb unit-reduction chain:
     * x7 = fast_prods (4B/prod: eliminates symbol_flags & reduction_actions loads!),
     * x8 = goto_meta[uncovered_state], x5 = goto_comb, x14/x15 = act_meta/act_comb. */
    ldr w0, [x12, #-8]               /* uncovered_state (INVARIANT!) */
    ldp x1, x5, [x21, #16]           /* x1 = goto_meta, x5 = goto_comb */
    ldr x8, [x1, x0, lsl #3]         /* x8 = goto_meta[uncovered_state] (INVARIANT!) */
    ldp x14, x15, [x21]              /* x14 = act_meta, x15 = act_comb */
    ldr x7, [x21, #64]               /* x7 = fast_prods (4B/prod!) */
    ldr w11, [x29, #2312]            /* w11 = classified_sym (INVARIANT!) */
    ldr x1, [x14, x9, lsl #3]        /* preload act_meta[state] */
.Lft_unit_chain:
    add w0, w1, w11                  /* comb_idx = base + sym */
    ldr w10, [x15, x0, lsl #2]       /* act_comb[comb_idx] */
    lsr x1, x1, #32
    cmp w1, w10, lsr #16
    b.ne .Lft_chain_exit_zero
    tbz w10, #15, .Lft_chain_exit_nonreduce
    and w0, w10, #0x7fff             /* w0 = prod */
    ldr w1, [x7, x0, lsl #2]         /* fast_prods[prod]: nt_idx|named|act|rhs_len */
    lsr w10, w1, #15
    cmp w10, #2                      /* rhs_len == 1 && !has_reduce_action? */
    b.ne .Lft_chain_exit_multi
    and w0, w1, #0x3fff              /* nonterm_idx (ZERO sub!) */
    add w10, w8, w0                  /* goto_base + nonterm_idx */
    ldr w9, [x5, x10, lsl #2]        /* goto_comb[...] (in flight while writing node!) */
    cmp w17, w4
    b.hs .Lnodes_full
    add x10, x22, x17, lsl #5
    add w0, w0, w30                  /* lhs */
    ubfx w1, w1, #14, #1             /* is_named (ZERO symbol_flags load!) */
    orr w1, w1, w6
    stp w0, w1, [x10]
    stp w2, w3, [x10, #8]
    stp w13, w13, [x10, #16]
    mov w1, #-1
    stp w1, w1, [x10, #24]
    add x1, x22, x13, lsl #5
    str w17, [x1, #28]
    lsr x1, x8, #32
    cmp w1, w9, lsr #16
    b.ne .Lbad_table
    and w9, w9, #0xffff              /* w9 = next goto_state */
    mov w13, w17
    add w17, w17, #1
    ldr x1, [x14, x9, lsl #3]        /* next act_meta[w9] */
    b .Lft_unit_chain
.Lft_chain_exit_nonreduce:
    stp w9, w13, [x12]
    and w10, w10, #0xffff
    cmp w10, #0x4000
    b.hs .Lft_action_high
    mov w12, #0
    b .Lshift_no_scope
.Lft_chain_exit_zero:
    stp w9, w13, [x12]
    b .Lft_action_zero
.Lft_chain_exit_multi:
    stp w9, w13, [x12]
    mov w10, w0
    b .Lft_reduce

.Lreduce_single_ctx:
    ldr x12, [x29, #488]
    ldr w0, [x29, #2316]
    add x2, x12, x0, lsl #4
    ldp x3, x4, [x2]
    orr x5, x3, x4
    cbz x5, .Lreduce_fast_next
    mov w1, w13
    bl .Lname_reduce_action
    cmn w0, #1
    b.eq .Lreturn_status
    ldr x30, [x20, #8]
    b .Laction

.Lsyntax_error:
    ldr x9, [x29, #2328]
    cbz x9, .Lsyntax_recover
    ldr w10, [x20]
    cmp w10, #4
    b.lo .Lsyntax_recover
    ldr w10, [x9, #28]
    cbnz w10, .Lsyntax_recover
    ldr w10, [x9, #16]
    cbz w10, .Lsyntax_recover
    /* Try O(rollback_distance) in-place checkpoint rollback before full restart. */
    ldr w5, [x29, #440]          /* cp_tail */
    ldr w0, [x29, #2352]         /* cp_head */
    cmp w5, w0
    b.eq .Lsyntax_full_restart
    sub w5, w5, #1
    and w1, w5, #63
    ldr x6, [x29, #456]
    add x6, x6, x1, lsl #7
    /* Verify top checkpoint's undo range has not been overwritten in the 4096-entry ring. */
    ldr w7, [x29, #444]          /* current undo_seq */
    ldr w1, [x29, #2356]         /* undo_hwm */
    cmp w7, w1
    csel w1, w7, w1, hi          /* undo_hwm = max(undo_hwm, undo_seq) */
    str w1, [x29, #2356]
    subs w1, w1, #4096           /* valid_from = hwm.saturating_sub(4096) */
    csel w1, wzr, w1, ls
    ldr w8, [x6, #72]            /* saved undo_seq */
    cmp w8, w1
    b.lo .Lsyntax_full_restart
    ldp w0, w1, [x9, #20]
    cmp w1, w0
    b.hs .Lambiguity_capacity
    add w1, w1, #1
    str w1, [x9, #24]
    ldp w4, w15, [x6, #8]
    add w4, w4, #1
    str w4, [x6, #8]
    add w0, w4, #1
    cmp w0, w15
    cinc w5, w5, lo
    str w5, [x29, #440]
    ldr w2, [x6]
    ldr x3, [x9]
    add x3, x3, x2, lsl #3
    str w4, [x3, #4]
    add w2, w2, #1
    stp w2, w2, [x9, #12]
    /* Unified LIFO undo loop: restores stack, node links, scopes, bindings, and mode frames. */
    ldr w7, [x29, #444]          /* current undo_seq */
    ldr w17, [x6, #24]
    ldr x10, [x29, #464]
    mov w14, #-1
.Lrollback_undo_loop:
    cmp w7, w8
    b.ls .Lrollback_undo_done
    sub w7, w7, #1
    and w11, w7, #4095
    add x11, x10, x11, lsl #4
    ldp w0, w1, [x11]
    ldp w2, w3, [x11, #8]
    tst w0, #0xe0000000
    b.ne .Lrollback_undo_special
    add x13, x23, x0, lsl #3
    stp w1, w2, [x13]
    cmp w2, w17
    b.hs .Lrollback_undo_loop
    add x13, x22, x2, lsl #5
    stp w14, w14, [x13, #24]
    b .Lrollback_undo_loop
.Lrollback_undo_special:
    lsr w11, w0, #29
    and w12, w0, #0x1fffffff
    cmp w11, #1
    b.eq .Lrollback_undo_scope
    cmp w11, #2
    b.eq .Lrollback_undo_bind_push
    cmp w11, #3
    b.eq .Lrollback_undo_bind_pop
    cmp w11, #4
    b.eq .Lrollback_undo_mode_lo
    cmp w11, #5
    b.eq .Lrollback_undo_mode_hi
    /* tag 6: UNDO_MODE_BODY */
    add x13, x29, #2048
    str w1, [x13, x12, lsl #2]
    b .Lrollback_undo_loop
.Lrollback_undo_scope:
    ldr x13, [x29, #2304]
    ldr x15, [x13, #16]
    str w1, [x15, x12, lsl #2]
    b .Lrollback_undo_loop
.Lrollback_undo_bind_push:
    ldr x9, [x29, #448]
    cbz x9, .Lrollback_undo_loop
    ldr x13, [x29, #2304]
    ldr x15, [x13]
    add x15, x15, x12, lsl #4
    ldp w1, w2, [x15]
    ldr w3, [x15, #12]
    ldr x4, [x19, #8]
    sub w0, w2, w1
    ldrb w11, [x4, x1]
    sub w13, w2, #1
    ldrb w13, [x4, x13]
    eor w11, w11, w0
    eor w11, w11, w13, lsl #3
    and w11, w11, #255
    str w3, [x9, x11, lsl #2]
    b .Lrollback_undo_loop
.Lrollback_undo_bind_pop:
    ldr x13, [x29, #2304]
    ldr x15, [x13]
    add x15, x15, x12, lsl #4
    stp w1, w2, [x15]
    ldr x9, [x29, #448]
    cbz x9, .Lrollback_undo_bind_pop_nohash
    ldr x4, [x19, #8]
    sub w0, w2, w1
    ldrb w11, [x4, x1]
    sub w13, w2, #1
    ldrb w13, [x4, x13]
    eor w11, w11, w0
    eor w11, w11, w13, lsl #3
    and w11, w11, #255
    ldr w0, [x9, x11, lsl #2]
    stp w3, w0, [x15, #8]
    str w12, [x9, x11, lsl #2]
    b .Lrollback_undo_loop
.Lrollback_undo_bind_pop_nohash:
    stp w3, wzr, [x15, #8]
    b .Lrollback_undo_loop
.Lrollback_undo_mode_lo:
    add x13, x29, #512
    add w15, w12, w12, lsl #1
    add x13, x13, x15, lsl #3
    stp w1, w2, [x13]
    str w3, [x13, #8]
    b .Lrollback_undo_loop
.Lrollback_undo_mode_hi:
    add x13, x29, #512
    add w15, w12, w12, lsl #1
    add x13, x13, x15, lsl #3
    str w1, [x13, #12]
    stp w2, w3, [x13, #16]
    b .Lrollback_undo_loop
.Lrollback_undo_done:
    ldr w0, [x29, #2352]
    cmp w5, w0
    b.eq .Lrollback_zero_undo
    str w8, [x29, #444]
    b .Lrollback_names
.Lrollback_zero_undo:
    str wzr, [x29, #440]
    str wzr, [x29, #2352]
    str wzr, [x29, #444]
    str wzr, [x29, #2356]
    ldr w0, [x29, #436]
    bic w0, w0, #128
    str w0, [x29, #436]
.Lrollback_names:
    ldr x1, [x29, #2304]
    cbz x1, .Lrollback_modes
    ldp w10, w11, [x6, #64]
    str w10, [x1, #12]
    str w11, [x1, #28]
.Lrollback_modes:
    ldr w0, [x29, #416]
    cbz w0, .Lrollback_core
    ldr w3, [x6, #84]
    str w3, [x29, #420]
    add x1, x29, #512
    add w2, w3, w3, lsl #1
    add x1, x1, x2, lsl #3
    ldp x2, x7, [x6, #96]
    stp x2, x7, [x1]
    ldr x2, [x6, #112]
    str x2, [x1, #16]
    ldr w7, [x6, #120]
    add x1, x29, #2048
    str w7, [x1, x3, lsl #2]
.Lrollback_core:
    ldr w27, [x6, #20]
    ldr w25, [x6, #28]
    ldp w26, w0, [x6, #32]
    str w0, [x19, #68]
    cbz w26, .Lrollback_lookahead
    sub w1, w26, #1
    ldr x2, [x19, #56]
    add x2, x2, x1, lsl #4
    ldp w0, w1, [x6, #88]
    str w0, [x2]
    str w1, [x2, #8]
.Lrollback_lookahead:
    /* Discard any prefix snapshots captured past the rollback point w26. */
    ldr w0, [x29, #436]
    tbz w0, #6, .Lrollback_snaps_done
    ldr x1, [x29, #2336]
    cbz x1, .Lrollback_snaps_done
    ldr w2, [x1, #12]
    cbz w2, .Lrollback_snaps_done
    ldr x3, [x1]
.Lrollback_snaps_loop:
    sub w7, w2, #1
    add x8, x3, x7, lsl #9
    add x8, x8, x7, lsl #7
    ldr w0, [x8, #4]             /* snap.tok_idx */
    cmp w0, w26
    b.ls .Lrollback_snaps_store
    mov w2, w7
    cbnz w2, .Lrollback_snaps_loop
    str wzr, [x1, #12]
    ldr w0, [x1, #16]
    str w0, [x1, #20]
    str w0, [x29, #2344]
    b .Lrollback_snaps_done
.Lrollback_snaps_store:
    str w2, [x1, #12]
    ldr w7, [x1, #16]
    add w0, w0, w7
    str w0, [x1, #20]
    str w0, [x29, #2344]
.Lrollback_snaps_done:
    ldp w0, w1, [x6, #40]
    stp w0, w1, [x29, #96]
    ldp w0, w1, [x6, #48]
    str w0, [x29, #104]
    str w1, [x29, #2312]
    ldr w0, [x6, #76]
    str w0, [x19, #76]
    ldr w0, [x6, #80]
    str w0, [x19, #92]
    ldr x9, [x6, #56]
    ldr w4, [x6, #8]
    ldr w14, [x6, #16]
    add w14, w14, w4
    ldr x13, [x20, #168]
    ldr w10, [x13, x14, lsl #2]
    ldr x30, [x20, #8]
    ldr w16, [x29, #436]
    b .Laction_ready
.Lsyntax_full_restart:
    tbnz w16, #5, .Lresume_fallback
    mov w0, #11
    b .Lstore_status
.Lsyntax_recover:
    tbnz w16, #5, .Lresume_fallback
    mov w0, #1
    mov w1, #7
    ldp w2, w3, [x29, #100]
    bl .Lnew_node
    cmn w0, #1
    b.eq .Lreturn_status
    bl .Lrecord_error
    ldr x30, [x20, #8]
    ldr w9, [x29, #96]
    cbnz w9, .Lconsume
    ldr w0, [x20, #28]
    mov w1, #7
    mov w2, #0
    mov w3, w28
    bl .Lnew_node
    cmn w0, #1
    b.eq .Lreturn_status
    b .Lfinish
.Laccept:
    ldr x9, [x29, #2304]
    cbz x9, .Laccept_names_valid
    ldr w10, [x19, #76]
    cbnz w10, .Laccept_names_valid
    ldr w10, [x9, #28]
    cmp w10, #1
    b.ne .Lbad_table
.Laccept_names_valid:
    ldr w9, [x29, #96]
    cbnz w9, .Lbad_table
    cmp w27, #2
    b.ne .Lbad_table
    ldr w0, [x23, #12]
    cmp w0, w17
    b.hs .Lbad_table
    add x9, x22, x0, lsl #5
    ldr w9, [x9]
    ldr w10, [x20, #28]
    cmp w9, w10
    b.ne .Lbad_table
.Lfinish:
    mov w25, w0
    str w25, [x19, #72]
    add x12, x22, x25, lsl #5
    str wzr, [x12, #8]
    str w28, [x12, #12]
    ldr w9, [x19, #76]
    cbz w9, .Lsuccess
    ldr w9, [x12, #4]
    orr w9, w9, #4
    str w9, [x12, #4]
.Lfinish_roots:
    mov w26, #0
    mov w16, w17
    mov w15, #0
    mov w21, w25
    mov w9, #-1
    stp w9, w9, [x29, #96]       /* 96: cached_parent, 100: cached_child */
/* Attach incomplete roots first, then put diagnostics inside their containers. */
.Lorphans:
    cmp w26, w16
    b.hs .Lorphan_pass
    cmp w26, w25
    b.eq .Lnext_orphan
    add x13, x22, x26, lsl #5
    ldr w9, [x13, #28]
    cmn w9, #1
    b.ne .Lnext_orphan
    ldr w9, [x13]
    cmp w9, #1
    cset w9, eq
    cmp w9, w15
    b.ne .Lnext_orphan
    mov w10, w25
    add x12, x22, x10, lsl #5
    ldr w1, [x13, #8]
    ldr w5, [x13, #12]
    cbz w15, .Lorphan_container
    /* Diagnostics arrive in source order. Retry the last containing branch. */
    mov w10, w21
.Lorphan_cached_container:
    add x12, x22, x10, lsl #5
    ldr w4, [x12, #8]
    cmp w4, w1
    b.hi .Lorphan_cached_parent
    ldr w4, [x12, #12]
    cmp w4, w5
    b.hs .Lorphan_container
.Lorphan_cached_parent:
    ldr w10, [x12, #28]
    cmn w10, #1
    b.ne .Lorphan_cached_container
    mov w10, w25
    add x12, x22, x10, lsl #5
.Lorphan_container:
    /* Ordered children cannot contain a later, nonempty diagnostic. */
    ldr w2, [x12, #20]
    cmn w2, #1
    b.eq .Lorphan_attach
    add x9, x22, x2, lsl #5
    ldr w4, [x9, #12]
    cmp w4, w1
    b.lo .Lorphan_attach
    b.hi .Lorphan_search
    cmp w1, w5
    b.lo .Lorphan_attach
.Lorphan_search:
    ldr w2, [x12, #16]
    cbz w15, .Lorphan_descend
    ldp w3, w4, [x29, #96]
    cmp w3, w10
    b.ne .Lorphan_descend
    cmn w4, #1
    b.eq .Lorphan_descend
    add x9, x22, x4, lsl #5
    ldr w6, [x9, #8]
    cmp w6, w1
    b.hs .Lorphan_descend
    mov w2, w4
.Lorphan_descend:
    cmn w2, #1
    b.eq .Lorphan_attach
    add x9, x22, x2, lsl #5
    ldr w4, [x9, #8]
    cmp w4, w1
    b.hi .Lorphan_attach
    ldr w4, [x9]
    ldr w6, [x20, #8]
    cmp w4, w6
    b.lo .Lorphan_descend_next
    ldr w4, [x9, #12]
    cmp w4, w5
    b.lo .Lorphan_descend_next
    mov w10, w2
    mov x12, x9
    b .Lorphan_container
.Lorphan_descend_next:
    ldr w2, [x9, #24]
    b .Lorphan_descend
.Lorphan_attach:
    mov w21, w10
    str w10, [x13, #28]
    mov w11, w10
.Lorphan_error_flags:
    add x9, x22, x11, lsl #5
    ldr w4, [x9, #4]
    tbnz w4, #2, .Lorphan_insert
    orr w4, w4, #4
    str w4, [x9, #4]
    ldr w11, [x9, #28]
    cmn w11, #1
    b.ne .Lorphan_error_flags
.Lorphan_insert:
    ldr w3, [x12, #20]
    cmn w3, #1
    b.eq .Lorphan_insert_head
    add x9, x22, x3, lsl #5
    ldr w4, [x9, #8]
    cmp w4, w1
    b.lo .Lorphan_append
    b.hi .Lorphan_insert_head
    ldr w4, [x9, #12]
    cmp w4, w5
    b.ls .Lorphan_append
.Lorphan_insert_head:
    ldr w2, [x12, #16]
    mov w3, #-1
    cbz w15, .Linsert_orphan
    ldp w4, w6, [x29, #96]
    cmp w4, w10
    b.ne .Linsert_orphan
    cmn w6, #1
    b.eq .Linsert_orphan
    add x9, x22, x6, lsl #5
    ldr w4, [x9, #8]
    cmp w4, w1
    b.hs .Linsert_orphan
    mov w3, w6
    ldr w2, [x9, #24]
    b .Linsert_orphan
.Lorphan_append:
    mov w2, #-1
    b .Lorphan_position
.Linsert_orphan:
    cmn w2, #1
    b.eq .Lorphan_position
    add x9, x22, x2, lsl #5
    ldr w4, [x9, #8]
    cmp w4, w1
    b.hi .Lorphan_position
    b.lo .Lorphan_insert_next
    ldr w4, [x9, #12]
    cmp w4, w5
    b.hi .Lorphan_position
.Lorphan_insert_next:
    mov w3, w2
    ldr w2, [x9, #24]
    b .Linsert_orphan
.Lorphan_position:
    str w2, [x13, #24]
    cmn w3, #1
    b.ne .Lorphan_after
    str w26, [x12, #16]
    b .Lorphan_tail
.Lorphan_after:
    add x9, x22, x3, lsl #5
    str w26, [x9, #24]
.Lorphan_tail:
    cmn w2, #1
    b.ne .Lorphan_cache_cursor
    str w26, [x12, #20]
.Lorphan_cache_cursor:
    cbz w15, .Lnext_orphan
    stp w10, w26, [x29, #96]
.Lnext_orphan:
    add w26, w26, #1
    b .Lorphans
.Lorphan_pass:
    cbnz w15, .Lsuccess
    mov w15, #1
    mov w26, #0
    mov w21, w25
    b .Lorphans
.Lsuccess:
    mov w0, #0
    b .Lstore_status
.Lbad_abi:
    mov w0, #1
    b .Lstore_status
.Lbad_argument:
    mov w0, #2
    b .Lstore_status
.Lnodes_full:
    mov w0, #3
    b .Lstore_status
.Lstack_full:
    mov w0, #4
    b .Lstore_status
.Lbad_table:
    mov w0, #6
    b .Lstore_status
.Lambiguity_capacity:
    mov w0, #10
    b .Lstore_status
.Lresume_fallback:
    mov w0, #12
.Lstore_status:
    str w0, [x19, #80]
.Lreturn_status:
    str w17, [x19, #36]
    str w27, [x19, #52]
    ldr w0, [x19, #80]
    mov sp, x29
    ldp x19, x20, [x29, #16]
    ldp x21, x22, [x29, #32]
    ldp x23, x24, [x29, #48]
    ldp x25, x26, [x29, #64]
    ldp x27, x28, [x29, #80]
    ldp x29, x30, [x29]
    add sp, sp, #2416
    ret
.Lnull_argument:
    mov w0, #2
    ret

/* Cold out-of-line prefix snapshot capture (zero token-array scanning). */
.Ltry_capture:
    cmp x25, x28
    b.hs .Lconsume_fetch
    ldr w0, [x19, #76]
    cbnz w0, .Lcap_disable
    cmp w27, #64
    b.hi .Lconsume_fetch
    ldr x9, [x29, #2336]
    ldp w0, w1, [x9, #8]         /* w0 = snap_cap, w1 = snap_count */
    cmp w1, w0
    b.hs .Lcap_disable
    ldr w0, [x29, #416]
    cbz w0, .Lcap_check_layout
    ldr w0, [x29, #420]
    cbnz w0, .Lconsume_fetch
    ldr w0, [x29, #532]          /* frame[0].delimiter_state */
    cbnz w0, .Lconsume_fetch
.Lcap_check_layout:
    tbz w16, #4, .Lcap_check_context
    ldr w0, [x29, #136]          /* pending must be 0 */
    cbnz w0, .Lconsume_fetch
    ldr w0, [x29, #124]          /* depth must be <= 7 */
    cmp w0, #7
    b.hi .Lconsume_fetch
.Lcap_check_context:
    mov w4, #0                   /* binding_count */
    mov w5, #0                   /* decision_count */
    tbz w16, #1, .Lcap_check_ambiguity
    ldr x0, [x29, #2304]
    ldr w2, [x0, #28]            /* scope_count */
    cmp w2, #1
    b.ne .Lconsume_fetch
    ldr w4, [x0, #12]            /* binding_count */
.Lcap_check_ambiguity:
    ldr x0, [x29, #2328]
    cbz x0, .Lcap_write
    ldr w5, [x0, #16]            /* active_depth */
.Lcap_write:
    ldr x6, [x9]                 /* snaps base */
    add x6, x6, x1, lsl #9
    add x6, x6, x1, lsl #7       /* snap_ptr = snaps + snap_count * 640 */
    stp w25, w26, [x6]
    stp w17, w27, [x6, #8]
    stp w4, w5, [x6, #16]
    tbz w16, #4, .Lcap_write_mode
    ldp w0, w2, [x29, #124]      /* depth, brackets */
    stp w0, w2, [x6, #24]
    ldr w0, [x29, #132]          /* line_start_offset */
    ldr w2, [x29, #140]          /* at_line_start */
    stp w0, w2, [x6, #32]
    ldp x0, x2, [x29, #160]      /* indent_stack[0..4] */
    stp x0, x2, [x6, #40]
    ldp x0, x2, [x29, #176]      /* indent_stack[4..8] */
    stp x0, x2, [x6, #56]
.Lcap_write_mode:
    ldr w0, [x29, #416]
    cbz w0, .Lcap_copy_stack
    ldr x0, [x29, #512]
    ldr x2, [x29, #520]
    stp x0, x2, [x6, #72]
    ldr x0, [x29, #528]
    str x0, [x6, #88]
    ldr w0, [x29, #2048]
    str w0, [x6, #96]
.Lcap_copy_stack:
    add x7, x6, #128
    mov w0, #0
.Lcap_stack_loop:
    ldr x2, [x23, x0, lsl #3]
    str x2, [x7, x0, lsl #3]
    add w0, w0, #1
    cmp w0, w27
    b.lo .Lcap_stack_loop
    add w1, w1, #1
    str w1, [x9, #12]            /* snap_count += 1 */
    ldr w0, [x9, #16]            /* capture_stride */
    add w0, w26, w0
    str w0, [x9, #20]            /* next_capture_tok = tok_idx + stride */
    str w0, [x29, #2344]
    b .Lconsume_fetch
.Lcap_disable:
    mov w0, #-1
    str w0, [x29, #2344]
    b .Lconsume_fetch

/* Cached token IDs stay raw. O(1) hash-indexed name lookup. Preserve x9. */
.Lclassify_name:
    ldr w1, [x29, #428]
    cbz w1, .Lname_unchanged
    ldr x2, [x20, #120]
.Lname_candidate:
    ldr w3, [x2], #4
    cmp w3, w0
    b.eq .Lname_candidate_found
    subs w1, w1, #1
    b.ne .Lname_candidate
.Lname_unchanged:
    ret
.Lname_candidate_found:
    ldp w6, w7, [x29, #100]
    cmp w6, w7
    b.hs .Lname_invalid
    cmp w7, w28
    b.hi .Lname_invalid
    ldr x1, [x29, #2304]
    ldr w2, [x1, #12]
    cbz w2, .Lname_unchanged
    ldr x1, [x1]
    ldr x8, [x19, #8]
    sub w7, w7, w6
    ldrb w12, [x8, x6]
    add w13, w6, w7
    sub w13, w13, #1
    ldrb w13, [x8, x13]
    eor w12, w12, w7
    eor w12, w12, w13, lsl #3
    and w12, w12, #255
    ldr x13, [x29, #448]
    ldr w2, [x13, x12, lsl #2]
.Lname_binding_next:
    cmn w2, #1
    b.eq .Lname_unchanged
    add x3, x1, x2, lsl #4
    ldp w4, w5, [x3]
    sub w5, w5, w4
    cmp w5, w7
    b.ne .Lname_binding_step
    add x4, x8, x4
    add x14, x8, x6
    cmp w5, #8
    b.lo .Lname_compare_byte
.Lname_compare_8:
    ldr x10, [x4], #8
    ldr x11, [x14], #8
    cmp x10, x11
    b.ne .Lname_binding_step
    sub w5, w5, #8
    cbz w5, .Lname_binding_hit
    cmp w5, #8
    b.hs .Lname_compare_8
.Lname_compare_byte:
    ldrb w10, [x4], #1
    ldrb w11, [x14], #1
    cmp w10, w11
    b.ne .Lname_binding_step
    subs w5, w5, #1
    b.ne .Lname_compare_byte
.Lname_binding_hit:
    ldr w0, [x3, #8]
    ret
.Lname_binding_step:
    ldr w2, [x3, #12]
    b .Lname_binding_next

/* Reduction rows select a complete RHS child, never a guessed token spelling. */
.Lname_reduce_action:
    ldr x2, [x29, #488]
    add x2, x2, x0, lsl #4
    ldp w3, w4, [x2]
    ldp w5, w6, [x2, #8]
    cbnz w3, .Lname_reduce_present
    orr w7, w4, w5
    orr w7, w7, w6
    cbnz w7, .Lname_invalid
    mov w0, #0
    ret
.Lname_reduce_present:
    cmp w3, #2
    b.eq .Lname_reduce_pop
    cmp w3, #1
    b.ne .Lname_invalid
    cbnz w6, .Lname_invalid
    cmp w5, #2
    b.lo .Lname_invalid
    ldr w6, [x20, #8]
    cmp w5, w6
    b.hs .Lname_invalid
    ldr w6, [x24, x5, lsl #2]
    tbnz w6, #1, .Lname_invalid
    ldr x2, [x29, #472]
    add x2, x2, x0, lsl #3
    ldr w6, [x2, #4]
    cmp w4, w6
    b.hs .Lname_invalid
    cmp w1, w17
    b.hs .Lname_invalid
    add x2, x22, x1, lsl #5
    ldr w3, [x2, #16]
.Lname_child:
    cmp w3, w1
    b.hs .Lname_invalid
    add x2, x22, x3, lsl #5
    cbz w4, .Lname_child_found
    ldr w3, [x2, #24]
    sub w4, w4, #1
    b .Lname_child
.Lname_child_found:
    ldp w4, w7, [x2, #8]
    cmp w4, w7
    b.hs .Lname_invalid
    cmp w7, w28
    b.hi .Lname_invalid
    ldr x1, [x29, #2304]
    ldr w6, [x1, #12]
    ldr w3, [x1, #8]
    cmp w6, w3
    b.hs .Lname_bindings_full
    ldr x2, [x1]
    add x2, x2, x6, lsl #4
    ldr x10, [x29, #448]
    cbz x10, .Lname_bind_no_hash
    ldr x8, [x19, #8]
    sub w11, w7, w4
    ldrb w12, [x8, x4]
    sub w13, w7, #1
    ldrb w13, [x8, x13]
    eor w12, w12, w11
    eor w12, w12, w13, lsl #3
    and w12, w12, #255
    ldr w13, [x10, x12, lsl #2]
    stp w4, w7, [x2]
    stp w5, w13, [x2, #8]
    str w6, [x10, x12, lsl #2]
    b .Lname_bind_done
.Lname_bind_no_hash:
    stp w4, w7, [x2]
    stp w5, wzr, [x2, #8]
.Lname_bind_done:
    tbz w16, #7, .Lname_bind_finish
    ldr w9, [x29, #444]
    ldr x10, [x29, #464]
    and w11, w9, #4095
    add x10, x10, x11, lsl #4
    orr w12, w6, #0x40000000     /* tag 2: UNDO_BIND_PUSH */
    str w12, [x10]
    add w9, w9, #1
    str w9, [x29, #444]
.Lname_bind_finish:
    add w6, w6, #1
    str w6, [x1, #12]
    mov w0, #0
    ret
.Lname_reduce_pop:
    orr w7, w4, w5
    cbnz w7, .Lname_invalid
    cbz w6, .Lname_invalid
    lsr w7, w6, #16
    cbnz w7, .Lname_invalid
    mov w0, w6
    b .Lname_scope_action

/* Scope markers restore the exact binding prefix. The implicit root cannot pop. */
.Lname_scope_action:
    and w2, w0, #0xffff
    lsr w3, w0, #16
    ldr x1, [x29, #2304]
    ldr w4, [x1, #28]
    cmp w2, w4
    b.hs .Lname_invalid
    sub w5, w4, w2
    adds w7, w5, w3
    b.cs .Lname_scopes_full
    ldr w6, [x1, #24]
    cmp w7, w6
    b.hi .Lname_scopes_full
    ldr x8, [x1, #16]
    ldr w6, [x1, #12]
    cbz w2, .Lname_scope_push
    ldr w10, [x8, x5, lsl #2]
    cmp w10, w6
    b.hi .Lname_invalid
    /* Unlink popped bindings in LIFO order and log UNDO_BIND_POP when cp_active. */
    cmp w6, w10
    b.ls .Lname_scope_undo_scopes
    ldr x11, [x29, #448]
    ldr x12, [x1]
    ldr x13, [x19, #8]
    mov w14, w6
.Lname_scope_unlink:
    sub w14, w14, #1
    add x15, x12, x14, lsl #4
    ldp w0, w4, [x15]
    tbz w16, #7, .Lname_scope_unlink_hash
    ldr w9, [x15, #8]            /* old symbol */
    ldr w6, [x29, #444]
    ldr x3, [x29, #464]
    and w0, w6, #4095
    add x3, x3, x0, lsl #4
    ldr w0, [x15]
    orr w4, w14, #0x60000000     /* tag 3: UNDO_BIND_POP */
    stp w4, w0, [x3]
    ldr w4, [x15, #4]
    stp w4, w9, [x3, #8]
    add w6, w6, #1
    str w6, [x29, #444]
.Lname_scope_unlink_hash:
    cbz x11, .Lname_scope_unlink_next
    ldr w9, [x15, #12]
    sub w4, w4, w0
    ldrb w6, [x13, x0]
    add w0, w0, w4
    sub w0, w0, #1
    ldrb w0, [x13, x0]
    eor w6, w6, w4
    eor w6, w6, w0, lsl #3
    and w6, w6, #255
    str w9, [x11, x6, lsl #2]
.Lname_scope_unlink_next:
    cmp w14, w10
    b.hi .Lname_scope_unlink
.Lname_scope_undo_scopes:
    /* Log popped scope markers when cp_active (eliminates all scope-pop checkpoint wipes!). */
    tbz w16, #7, .Lname_scope_apply_pop
    add w14, w5, w2              /* old scope_count */
    ldr w11, [x29, #444]
    ldr x12, [x29, #464]
.Lname_scope_undo_loop:
    sub w14, w14, #1
    ldr w9, [x8, x14, lsl #2]
    and w0, w11, #4095
    add x15, x12, x0, lsl #4
    orr w4, w14, #0x20000000     /* tag 1: UNDO_SCOPE_POP */
    stp w4, w9, [x15]
    add w11, w11, #1
    cmp w14, w5
    b.hi .Lname_scope_undo_loop
    str w11, [x29, #444]
.Lname_scope_apply_pop:
    mov w6, w10
    str w6, [x1, #12]
.Lname_scope_push:
    cmp w5, w7
    b.hs .Lname_scope_done
    str w6, [x8, x5, lsl #2]
    add w5, w5, #1
    b .Lname_scope_push
.Lname_scope_done:
    str w7, [x1, #28]
    mov w0, #0
    ret
.Lname_invalid:
    mov w0, #6
    b .Lname_error
.Lname_bindings_full:
    mov w0, #8
    b .Lname_error
.Lname_scopes_full:
    mov w0, #9
.Lname_error:
    str w0, [x19, #80]
    mov w0, #-1
    ret

/* Only x9 is scratch. Preserve token and parser registers. */
.Lrecord_error:
    ldr w9, [x19, #76]
    add w9, w9, #1
    str w9, [x19, #76]
    ldr w9, [x29, #100]
    str w9, [x19, #92]
    ret

/* Inputs w0..w3. Preserve x10..x16; w17 holds the node count until return. */
.Lnew_node:
    mov w4, w17
    ldr w5, [x19, #32]
    cmp w4, w5
    b.hs .Lnew_node_full
    add x6, x22, x4, lsl #5
    stp w0, w1, [x6]
    stp w2, w3, [x6, #8]
    mov w7, #-1
    stp w7, w7, [x6, #16]
    stp w7, w7, [x6, #24]
    mov w0, w4
    add w4, w4, #1
    mov w17, w4
    ret
.Lnew_node_full:
    mov w4, #3
    str w4, [x19, #80]
    mov w0, #-1
    ret

/* Return a non-skipped token. x25 is source cursor; x26 is cache cursor.
 * Mode state: 416 count; 420 frame index; 424 dynamic lookahead high-water.
 * Frames: 512..2047, 24 bytes each: mode/depth, delimiter start/end, target/state.
 * Body source starts: 2048..2303, one 32-bit offset per mode frame.
 * Cached and scanned tokens apply the same action before skip handling. */
.Lnext_token:
    cmp x25, x28
    b.hs .Llex_eof
    ldr w9, [x19, #68]
    cmp w26, w9
    b.hs .Llex_scan
    ldr x9, [x19, #56]
    add x9, x9, x26, lsl #4
    ldp w0, w1, [x9]
    ldr w2, [x9, #8]
    cmp w1, w25
    b.ne .Llex_bad_table
    cmp w2, w1
    b.ls .Llex_bad_table
    cmp w2, w28
    b.hi .Llex_bad_table
    ldr w9, [x19, #88]
    add w9, w9, #1
    str w9, [x19, #88]
    b .Llex_deliver
.Llex_scan:
    str w25, [x29, #424]
    ldr w9, [x29, #416]
    cbz w9, .Llex_scan_nomode
    ldr w9, [x29, #420]
    add x0, x29, #512
    add w9, w9, w9, lsl #1
    add x0, x0, x9, lsl #3
    ldr w10, [x0, #20]
    cmp w10, #2
    b.eq .Llex_scan_delim
    tbnz w16, #8, .Llex_dfa16_mode_ready
    b .Llex_dfa
.Llex_scan_nomode:
    tbnz w16, #8, .Llex_dfa16_nomode
    b .Llex_dfa
.Llex_scan_delim:
    ldr x4, [x19, #8]
    cbz x25, .Llex_delimiter_line
    sub x9, x25, #1
    ldrb w9, [x4, x9]
    cmp w9, #10
    b.eq .Llex_delimiter_line
    ldr w9, [x29, #420]
    add x3, x29, #2048
    ldr w9, [x3, x9, lsl #2]
    cmp w25, w9
    b.ne .Llex_dfa
.Llex_delimiter_line:
    ldp w6, w7, [x0, #8]
    ldr w8, [x0, #16]
    mov x11, x25
    tbnz w8, #27, .Llex_delimiter_indent_start
    tbnz w8, #28, .Llex_delimiter_ws
    tbz w8, #25, .Llex_delimiter_compare
.Llex_delimiter_tabs:
    cmp x11, x28
    b.hs .Llex_delimiter_miss
    ldrb w9, [x4, x11]
    add x10, x11, #1
    str w10, [x29, #424]
    cmp w9, #9
    b.ne .Llex_delimiter_compare
    add x11, x11, #1
    b .Llex_delimiter_tabs
.Llex_delimiter_ws:
    cmp x11, x28
    b.hs .Llex_delimiter_miss
    ldrb w9, [x4, x11]
    add x10, x11, #1
    str w10, [x29, #424]
    cmp w9, #32
    b.eq .Llex_delimiter_ws_next
    cmp w9, #9
    b.ne .Llex_delimiter_compare
.Llex_delimiter_ws_next:
    add x11, x11, #1
    b .Llex_delimiter_ws
.Llex_delimiter_indent_start:
    mov w12, #0
    mov w13, #0
.Llex_delimiter_indent:
    cmp x11, x28
    b.hs .Llex_delimiter_miss
    ldrb w9, [x4, x11]
    add x10, x11, #1
    str w10, [x29, #424]
    cmp w9, #32
    b.eq .Llex_delimiter_indent_byte
    cmp w9, #9
    b.ne .Llex_delimiter_indent_end
.Llex_delimiter_indent_byte:
    cbz w12, .Llex_delimiter_indent_kind
    cmp w12, w9
    b.eq .Llex_delimiter_indent_kind
    mov w13, #1
.Llex_delimiter_indent_kind:
    mov w12, w9
    add x11, x11, #1
    b .Llex_delimiter_indent
.Llex_delimiter_indent_end:
    sub w5, w11, w25
.Llex_delimiter_compare:
    cmp w6, w7
    b.hs .Llex_delimiter_tail
    cmp x11, x28
    b.hs .Llex_delimiter_miss
    ldrb w9, [x4, x6]
    ldrb w10, [x4, x11]
    add x11, x11, #1
    str w11, [x29, #424]
    add w6, w6, #1
    cmp w9, w10
    b.ne .Llex_delimiter_miss
    b .Llex_delimiter_compare
.Llex_delimiter_tail:
    mov w14, w11
    cmp x11, x28
    b.hs .Llex_delimiter_match
    ldrb w9, [x4, x11]
    add x11, x11, #1
    str w11, [x29, #424]
    tbnz w8, #26, .Llex_delimiter_boundary
    cmp w9, #10
    b.ne .Llex_delimiter_miss
    b .Llex_delimiter_match
.Llex_delimiter_boundary:
    cmp w9, #128
    b.hs .Llex_delimiter_miss
    sub w10, w9, #48
    cmp w10, #9
    b.ls .Llex_delimiter_miss
    orr w10, w9, #32
    sub w10, w10, #97
    cmp w10, #25
    b.ls .Llex_delimiter_miss
    cmp w9, #95
    b.eq .Llex_delimiter_miss
.Llex_delimiter_match:
    tbz w8, #27, .Llex_delimiter_ready
    cbnz w13, .Llex_delimiter_invalid_indent
    cbz w5, .Llex_delimiter_ready
    ldr w6, [x29, #420]
    add x3, x29, #2048
    ldr w6, [x3, x6, lsl #2]
    /* Check only the required prefix. Extra body indentation remains literal. */
.Llex_delimiter_body_line:
    cmp w6, w25
    b.hs .Llex_delimiter_ready
    mov w3, #0
.Llex_delimiter_body_prefix:
    cmp w3, w5
    b.hs .Llex_delimiter_body_tail
    cmp w6, w25
    b.hs .Llex_delimiter_ready
    ldrb w9, [x4, x6]
    cmp w9, w12
    b.eq .Llex_delimiter_body_space
    cmp w9, #10
    b.eq .Llex_delimiter_body_blank
    cmp w9, #13
    b.ne .Llex_delimiter_invalid_indent
    add w10, w6, #1
    cmp w10, w25
    b.hs .Llex_delimiter_invalid_indent
    ldrb w9, [x4, x10]
    cmp w9, #10
    b.ne .Llex_delimiter_invalid_indent
    mov w6, w10
.Llex_delimiter_body_blank:
    add w6, w6, #1
    b .Llex_delimiter_body_line
.Llex_delimiter_body_space:
    add w6, w6, #1
    add w3, w3, #1
    b .Llex_delimiter_body_prefix
.Llex_delimiter_body_tail:
    cmp w6, w25
    b.hs .Llex_delimiter_ready
    ldrb w9, [x4, x6]
    add w6, w6, #1
    cmp w9, #10
    b.ne .Llex_delimiter_body_tail
    b .Llex_delimiter_body_line
.Llex_delimiter_invalid_indent:
    mov w13, #1
    b .Llex_delimiter_emit
.Llex_delimiter_ready:
    ubfx w13, w8, #8, #16
.Llex_delimiter_emit:
    mov w10, w25
    mov w15, w11
    b .Llex_matched
.Llex_delimiter_miss:
    /* The DFA still owns the body token. Preserve bytes inspected by matching. */
.Llex_dfa:
    tbnz w16, #8, .Llex_dfa16
    ldr x6, [x20, #32]
    ldr x7, [x20, #40]
    ldr w8, [x20, #24]
    ldr x4, [x19, #8]
.Llex_dfa_fast:
    mov x10, x25
    mov x11, x25
    mov w12, #0
    mov w13, #-1
    mov w14, w25
    ldr w9, [x29, #416]
    cbz w9, .Llex_start_ready
    ldr w9, [x29, #420]
    add x0, x29, #512
    add w9, w9, w9, lsl #1
    add x0, x0, x9, lsl #3
    ldr w9, [x0]
    ldr x0, [x20, #96]
    ldr w12, [x0, x9, lsl #2]
    cmp w12, w8
    b.hs .Llex_bad_scanned_table
.Llex_start_ready:
    mov w3, #-1
.Llex_byte:
    cmp x11, x28
    b.hs .Llex_matched
    ldrb w9, [x4, x11]
    add x11, x11, #1
    add x0, x6, x12, lsl #10
    ldr w12, [x0, x9, lsl #2]
    cmn w12, #1
    b.eq .Llex_matched
.Llex_after_trans:
    cmp w12, w8
    b.hs .Llex_bad_scanned_table
    ldr w0, [x7, x12, lsl #2]
    cmn w0, #1
    b.eq .Llex_byte
    cmp w0, #2
    b.lo .Llex_bad_scanned_table
    mov w13, w0
    mov w14, w11
    cmp w12, w3
    b.eq .Llex_same_state
    mov w3, w12
    b .Llex_byte
/* Equal DFA states: fast 4-byte probe with partial-advance + direct -1 exit
 * (zero rescanning on short tokens), 16-byte NEON repeated-byte run skipper,
 * and 8-byte parallel table loop for long heterogeneous runs. */
.Llex_same_state:
    add x5, x6, x12, lsl #10
    sub x3, x28, x11
    cmp x3, #4
    b.lo .Llex_same_to_byte
    ldr w9, [x4, x11]
    and x0, x9, #255
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss0
    ubfx x0, x9, #8, #8
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss1
    ubfx x0, x9, #16, #8
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss2
    lsr x0, x9, #24
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss3
    add x11, x11, #4
    /* Only try 16B repeated-byte NEON skip on long runs (>= 16B remaining & 4 identical bytes). */
    sub x3, x28, x11
    cmp x3, #16
    b.lo .Llex_same_loop8
    and w2, w9, #255
    orr w1, w2, w2, lsl #8
    orr w1, w1, w1, lsl #16
    cmp w9, w1
    b.ne .Llex_same_loop8
    dup v0.16b, w2
.Llex_same_repeat16:
    ldr q1, [x4, x11]
    cmeq v1.16b, v1.16b, v0.16b
    uminv b2, v1.16b
    fmov w0, s2
    cbz w0, .Llex_same_loop8
    add x11, x11, #16
    sub x3, x28, x11
    cmp x3, #16
    b.hs .Llex_same_repeat16
.Llex_same_loop8:
    sub x3, x28, x11
    cmp x3, #8
    b.lo .Llex_same_tail4
    ldr x9, [x4, x11]
    and x0, x9, #255
    ubfx x1, x9, #8, #8
    ubfx x2, x9, #16, #8
    ubfx x3, x9, #24, #8
    ldr w0, [x5, x0, lsl #2]
    ldr w1, [x5, x1, lsl #2]
    ldr w2, [x5, x2, lsl #2]
    ldr w3, [x5, x3, lsl #2]
    eor w0, w0, w12
    eor w1, w1, w12
    eor w2, w2, w12
    eor w3, w3, w12
    orr w0, w0, w1
    orr w2, w2, w3
    orr w0, w0, w2
    cbnz w0, .Llex_same_break4_sync
    ubfx x1, x9, #32, #8
    ubfx x2, x9, #40, #8
    ubfx x3, x9, #48, #8
    lsr x9, x9, #56
    ldr w1, [x5, x1, lsl #2]
    ldr w2, [x5, x2, lsl #2]
    ldr w3, [x5, x3, lsl #2]
    ldr w9, [x5, x9, lsl #2]
    eor w1, w1, w12
    eor w2, w2, w12
    eor w3, w3, w12
    eor w9, w9, w12
    orr w1, w1, w2
    orr w3, w3, w9
    orr w1, w1, w3
    cbnz w1, .Llex_same_adv4_break
    add x11, x11, #8
    b .Llex_same_loop8
.Llex_same_adv4_break:
    add x11, x11, #4
.Llex_same_break4_sync:
    mov w14, w11
    b .Llex_same_break4
.Llex_same_tail4:
    mov w14, w11
    cmp x3, #4
    b.lo .Llex_same_to_byte
.Llex_same_break4:
    ldr w9, [x4, x11]
    and x0, x9, #255
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss0
    ubfx x0, x9, #8, #8
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss1
    ubfx x0, x9, #16, #8
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss2
    lsr x0, x9, #24
    ldr w0, [x5, x0, lsl #2]
    cmp w0, w12
    b.ne .Llex_same_miss3
    add x11, x11, #4
    mov w14, w11
.Llex_same_to_byte:
    mov w3, w12
    b .Llex_byte
.Llex_same_miss3:
    add x11, x11, #3
    b .Llex_same_finish_miss
.Llex_same_miss2:
    add x11, x11, #2
    b .Llex_same_finish_miss
.Llex_same_miss1:
    add x11, x11, #1
.Llex_same_finish_miss:
    mov w14, w11
.Llex_same_miss0:
    add x11, x11, #1
    mov w3, w12
    mov w12, w0
    cmn w12, #1
    b.eq .Llex_matched
    b .Llex_after_trans
.Llex_matched:
    sub w3, w11, w10
    ldr w0, [x19, #84]
    adds w0, w0, w3
    csinv w0, w0, wzr, cc
    str w0, [x19, #84]
    cmn w13, #1
    b.ne .Llex_save
    mov w13, #1
    add w14, w10, #1
.Llex_save:
    ldr w9, [x29, #424]
    cmp w11, w9
    csel w15, w11, w9, hs
    ldr w9, [x19, #64]
    cmp w26, w9
    b.hs .Llex_full
    ldr x9, [x19, #56]
    add x9, x9, x26, lsl #4
    stp w13, w10, [x9]
    stp w14, w15, [x9, #8]
    add w9, w26, #1
    str w9, [x19, #68]
    mov w0, w13
    mov w1, w10
    mov w2, w14
    ldr w9, [x20, #8]
    cmp w0, w9
    b.hs .Llex_bad_table
    ldr w10, [x29, #416]
    cbz w10, .Llex_fresh_skip_check
    /* Mode grammar fast path: 64-bit zero check handles MODE_STAY (0,0) in 1 branch
     * and keeps x4/x6/x7/w8 live across skipped tokens! */
    ldr w11, [x29, #420]
    add x12, x29, #512
    add w13, w11, w11, lsl #1
    add x12, x12, x13, lsl #3
    ldr w13, [x12]
    cmp w13, w10
    b.hs .Llex_bad_table
    umaddl x14, w13, w9, x0
    ldr x15, [x20, #104]
    ldr x15, [x15, x14, lsl #3]
    cbnz x15, .Llex_mode_nonzero
    mov w25, w2
    add w26, w26, #1
    ldr w9, [x24, x0, lsl #2]
    tbz w9, #1, .Llex_ret_fast
    cmp x25, x28
    b.hs .Llex_eof
    ldr w13, [x12, #20]
    cmp w13, #2
    b.eq .Llex_scan
    str w25, [x29, #424]
    tbnz w16, #8, .Llex_dfa16
    b .Llex_dfa_fast
.Llex_fresh_skip_check:
    mov w25, w2
    add w26, w26, #1
    ldr w9, [x24, x0, lsl #2]
    tbz w9, #1, .Llex_ret_fast
    cmp x25, x28
    b.hs .Llex_eof
    str w25, [x29, #424]
    tbnz w16, #8, .Llex_dfa16
    b .Llex_dfa_fast

/* FastTables 16-bit DFA lexer + hybrid 4B probe / 16B NEON tbl + hoisted start_row_ptr (x1),
 * hoisted mode_action_row (x2), packed bit-14 is_skip (ZERO symbol_flags load!), peeled byte-0,
 * register-accumulated lexed_bytes (w8), and deferred ctx.token_count flush! */
.Llex_dfa16:
    ldr x6, [x29, #2376]             /* cached_lex_trans16 */
    ldr x7, [x29, #2384]             /* cached_lex_accept_loop */
    ldr x4, [x19, #8]                /* x4 = source */
    mov w8, #0                       /* accumulated lexed_bytes across skipped tokens */
    ldr w9, [x29, #416]              /* mode_count */
    cbz w9, .Llex16_nomode_setup
    ldr w11, [x29, #420]             /* mode_frame_idx */
    add x0, x29, #512
    add w11, w11, w11, lsl #1
    add x0, x0, x11, lsl #3
    ldr w10, [x0, #20]               /* delim_state */
    b .Llex_dfa16_mode_check
.Llex_dfa16_nomode:
    ldr x6, [x29, #2376]
    ldr x7, [x29, #2384]
    ldr x4, [x19, #8]
    mov w8, #0
.Llex16_nomode_setup:
    mov x1, x6                       /* x1 = hoisted &lex_trans16[0] */
    mov x2, #0                       /* x2 = 0 (non-mode) */
    b .Llex_dfa16_fast
.Llex_dfa16_mode_ready:
    /* Entered directly from .Llex_scan with x0 = &mode_frames[idx] and w10 = delim_state! */
    ldr x6, [x29, #2376]
    ldr x7, [x29, #2384]
    ldr x4, [x19, #8]
    mov w8, #0
.Llex_dfa16_mode_check:
    str w10, [x29, #2412]
    ldr w9, [x0]                     /* current mode_id */
    ldr w11, [x29, #2408]            /* cached_mode_id */
    cmp w9, w11
    b.ne .Llex16_mode_cache_miss
    ldr x1, [x29, #2392]             /* 95%+ HIT: cached start_row_ptr + mode_action_row, ZERO multiply! */
    ldr x2, [x29, #2400]
    b .Llex_dfa16_fast
.Llex16_mode_cache_miss:
    ldr x1, [x20, #96]               /* mode_start_states */
    ldr w12, [x1, x9, lsl #2]        /* start_state */
    add x1, x6, x12, lsl #9          /* x1 = &lex_trans16[start_state * 256] */
    ldr w2, [x20, #8]                /* terminal_count */
    umaddl x2, w9, w2, xzr
    ldr x12, [x20, #104]             /* mode_actions */
    add x2, x12, x2, lsl #3          /* x2 = &mode_actions[mode * term_count] */
    str x1, [x29, #2392]
    str x2, [x29, #2400]
    str w9, [x29, #2408]
    b .Llex_dfa16_fast
.Llex_dfa16_fast:
    /* Peeled byte-0 transition: x25 < x28 guaranteed by caller & skip loop! */
    mov x10, x25
    ldrb w9, [x4, x25]
    add x11, x25, #1
    mov w13, #-1
    mov w14, w25
    mov w3, #-1
    ldrsh w12, [x1, x9, lsl #1]
    tbnz w12, #31, .Llex16_matched
    b .Llex16_after_trans
.Llex16_byte:
    cmp x11, x28
    b.hs .Llex16_matched
    ldrb w9, [x4, x11]
    add x11, x11, #1
    add x0, x6, x12, lsl #9          /* state * 512 bytes (u16[256]) */
    ldrsh w12, [x0, x9, lsl #1]
    tbnz w12, #31, .Llex16_matched   /* 0xFFFF -> -1 in 1 instruction! */
.Llex16_after_trans:
    ldr w0, [x7, x12, lsl #2]        /* lo14 = accept, bit14 = is_skip, bit15 = non-acc, hi16 = loop_id */
    tbnz w0, #15, .Llex16_byte       /* non-accepting (0xFFFF) */
    and w13, w0, #0x7fff             /* best_sym | (is_skip << 14) */
    mov w14, w11                     /* best_end */
    cmp w12, w3
    b.eq .Llex16_neon_self           /* confirmed 2-byte self-loop -> hybrid 4B/16B NEON! */
    mov w3, w12
    b .Llex16_byte
.Llex16_neon_self:
    /* Hybrid self-loop: 4B scalar probe avoids GP<->NEON domain crossing on 2..5B tokens,
     * then transitions into 16B parallel NEON 256-bit tbl for all >= 6B runs! */
    add x5, x6, x12, lsl #9
    sub x3, x28, x11
    cmp x3, #4
    b.lo .Llex16_neon_tail
    ldr w9, [x4, x11]
    and x15, x9, #255
    ldrsh w15, [x5, x15, lsl #1]
    cmp w15, w12
    b.ne .Llex16_probe_miss0
    ubfx x15, x9, #8, #8
    ldrsh w15, [x5, x15, lsl #1]
    cmp w15, w12
    b.ne .Llex16_probe_miss1
    ubfx x15, x9, #16, #8
    ldrsh w15, [x5, x15, lsl #1]
    cmp w15, w12
    b.ne .Llex16_probe_miss2
    lsr x15, x9, #24
    ldrsh w15, [x5, x15, lsl #1]
    cmp w15, w12
    b.ne .Llex16_probe_miss3
    add x11, x11, #4
    mov w14, w11
    sub x3, x28, x11
    cmp x3, #16
    b.lo .Llex16_neon_tail
    lsr w0, w0, #16                  /* mask_id */
    ldr x15, [x29, #2360]            /* fast_tables_ptr (only loaded on >= 6B runs!) */
    ldr x15, [x15, #48]              /* self_loop_masks */
    add x15, x15, x0, lsl #5         /* &self_loop_masks[mask_id] (32B) */
    ldp q16, q17, [x15]              /* 256-bit byte membership bitmap */
.Llex16_neon_loop:
    ldr q0, [x4, x11]
    ushr v1.16b, v0.16b, #3          /* byte idx 0..31 */
    and v2.16b, v0.16b, v19.16b      /* bit idx 0..7 */
    tbl v1.16b, {v16.16b, v17.16b}, v1.16b
    tbl v2.16b, {v18.16b}, v2.16b
    cmtst v1.16b, v1.16b, v2.16b     /* 0xFF if self-loop, 0x00 if exit */
    mvn v1.16b, v1.16b               /* 0xFF if exit */
    shrn v1.8b, v1.8h, #4            /* 4 bits per byte -> 64-bit mask */
    fmov x0, d1
    cbnz x0, .Llex16_neon_hit
    add x11, x11, #16
    sub x3, x28, x11
    cmp x3, #16
    b.hs .Llex16_neon_loop
    mov w14, w11
.Llex16_neon_tail:
    mov w3, w12
    b .Llex16_byte
.Llex16_probe_miss3:
    add x11, x11, #3
    b .Llex16_probe_finish_miss
.Llex16_probe_miss2:
    add x11, x11, #2
    b .Llex16_probe_finish_miss
.Llex16_probe_miss1:
    add x11, x11, #1
.Llex16_probe_finish_miss:
    mov w14, w11
.Llex16_probe_miss0:
    add x11, x11, #1
    mov w3, w12
    mov w12, w15
    tbnz w12, #31, .Llex16_matched
    b .Llex16_after_trans
.Llex16_neon_hit:
    rbit x0, x0
    clz x0, x0
    lsr x0, x0, #2                   /* exact count 0..15 of self-looping bytes */
    add x11, x11, x0
    mov w14, w11                     /* best_end = x11 */
    ldrb w9, [x4, x11]               /* exit byte */
    add x11, x11, #1                 /* lookahead = x11 + 1 */
    ldrsh w12, [x5, x9, lsl #1]
    tbnz w12, #31, .Llex16_matched
    mov w3, #-1
    b .Llex16_after_trans

.Llex16_matched:
    /* Accumulate lexed_bytes in w8 (flushed ONCE on return/eof/mode/full, never on skips!). */
    sub w3, w11, w10
    adds w8, w8, w3
    csinv w8, w8, wzr, cc
    cmn w13, #1
    b.ne .Llex16_save
    mov w13, #1
    add w14, w10, #1
.Llex16_save:
    and w0, w13, #0x3fff             /* clean terminal symbol (bit 14 is is_skip) */
    mov w15, w11
    cbz x2, .Llex16_store_tok        /* non-mode (hoisted x2): lookahead_end is always w11! */
    ldr w9, [x29, #424]
    cmp w11, w9
    csel w15, w11, w9, hs
.Llex16_store_tok:
    ldr w9, [x19, #64]               /* token_capacity */
    cmp w26, w9
    b.hs .Llex16_full
    ldr x9, [x19, #56]               /* tokens */
    add x9, x9, x26, lsl #4
    stp w0, w10, [x9]
    stp w14, w15, [x9, #8]
    cbz x2, .Llex16_skip_nomode
    /* Hoisted mode_action_row (x2): ONE load, ZERO umaddl, ZERO frame_idx*24! */
    ldr x15, [x2, x0, lsl #3]
    cbnz x15, .Llex16_mode_nonzero
    mov w25, w14
    add w26, w26, #1
    tbz w13, #14, .Llex16_ret_flush  /* packed bit-14 is_skip: ZERO symbol_flags load! */
    cmp x25, x28
    b.hs .Llex16_eof_flush
    ldr w9, [x29, #2412]             /* hoisted delim_state */
    cmp w9, #2
    b.eq .Llex16_delim_flush
    str w25, [x29, #424]
    b .Llex_dfa16_fast
.Llex16_skip_nomode:
    mov w25, w14
    add w26, w26, #1
    tbz w13, #14, .Llex16_ret_flush  /* packed bit-14 is_skip: ZERO symbol_flags load! */
    cmp x25, x28
    b.hs .Llex16_eof_flush
    b .Llex_dfa16_fast
.Llex16_ret_flush:
    mov w1, w10
    mov w2, w14
    str w26, [x19, #68]              /* flush ctx.token_count ONCE */
    ldr w9, [x19, #84]
    adds w9, w9, w8
    csinv w9, w9, wzr, cc
    str w9, [x19, #84]               /* flush ctx.lexed_bytes ONCE */
    tbz w16, #4, .Lconsumed_token_fast
    ret
.Llex16_eof_flush:
    str w26, [x19, #68]
    ldr w9, [x19, #84]
    adds w9, w9, w8
    csinv w9, w9, wzr, cc
    str w9, [x19, #84]
    b .Llex_eof
.Llex16_delim_flush:
    str w26, [x19, #68]
    ldr w9, [x19, #84]
    adds w9, w9, w8
    csinv w9, w9, wzr, cc
    str w9, [x19, #84]
    b .Llex_scan
.Llex16_full:
    str w26, [x19, #68]
    ldr w9, [x19, #84]
    adds w9, w9, w8
    csinv w9, w9, wzr, cc
    str w9, [x19, #84]
    b .Llex_full
.Llex16_mode_nonzero:
    mov w1, w10
    mov w2, w14
    add w9, w26, #1
    str w9, [x19, #68]
    ldr w9, [x19, #84]
    adds w9, w9, w8
    csinv w9, w9, wzr, cc
    str w9, [x19, #84]
    ldr w9, [x20, #8]                /* terminal_count */
    ldr w10, [x29, #416]             /* mode_count */
    ldr w11, [x29, #420]             /* mode_frame_idx */
    add x12, x29, #512
    add w13, w11, w11, lsl #1
    add x12, x12, x13, lsl #3
    b .Llex_mode_nonzero
.Llex_ret_fast:
    tbz w16, #4, .Lconsumed_token_fast
    ret
.Llex_deliver:
    ldr w9, [x20, #8]
    cmp w0, w9
    b.hs .Llex_bad_table
    ldr w10, [x29, #416]
    cbz w10, .Llex_mode_applied
    ldr w11, [x29, #420]
    add x12, x29, #512
    add w13, w11, w11, lsl #1
    add x12, x12, x13, lsl #3
    ldr w13, [x12]
    cmp w13, w10
    b.hs .Llex_bad_table
    umaddl x14, w13, w9, x0
    ldr x15, [x20, #104]
    ldr x15, [x15, x14, lsl #3]
    cbz x15, .Llex_mode_applied
.Llex_mode_nonzero:
    lsr x14, x15, #32
    ubfx w13, w15, #0, #16
    lsr w15, w15, #16
    and w15, w15, #0xffff
    cbz w15, .Llex_mode_dispatch
    sub w3, w2, w1
    cmp w15, w3
    b.hi .Llex_bad_table
    add w2, w1, w15
    /* Keep the full lookahead_end so edits invalidate the complete probe. */
    ldr x3, [x19, #56]
    add x3, x3, x26, lsl #4
    str w2, [x3, #8]
.Llex_mode_dispatch:
    tbz w16, #7, .Llex_mode_dispatch_go
    str x30, [x29, #2368]
    mov w3, w11
    bl .Lundo_save_mode_frame
    ldr x30, [x29, #2368]
.Llex_mode_dispatch_go:
    cmp w13, #1
    b.eq .Llex_mode_push
    cmp w13, #5
    b.eq .Llex_mode_switch
    cmp w13, #6
    b.eq .Llex_mode_enter
    cmp w13, #7
    b.eq .Llex_mode_capture
    cmp w13, #8
    b.eq .Llex_mode_begin
    cbnz w14, .Llex_bad_table
    cbz w13, .Llex_mode_applied
    cmp w13, #2
    b.eq .Llex_mode_pop
    cmp w13, #3
    b.eq .Llex_mode_open
    cmp w13, #4
    b.ne .Llex_bad_table
    ldr w13, [x12, #4]
    cbz w13, .Llex_mode_close_zero
    sub w13, w13, #1
    str w13, [x12, #4]
    b .Llex_mode_applied
.Llex_mode_close_zero:
    cbz w11, .Llex_mode_applied
.Llex_mode_pop:
    cbz w11, .Llex_bad_table
    sub w11, w11, #1
    str w11, [x29, #420]
    b .Llex_mode_applied
.Llex_mode_open:
    ldr w13, [x12, #4]
    adds w13, w13, #1
    b.cs .Llex_mode_full
    str w13, [x12, #4]
    b .Llex_mode_applied
.Llex_mode_push:
    cmp w14, w10
    b.hs .Llex_bad_table
    add w11, w11, #1
    cmp w11, #64
    b.hs .Llex_mode_full
    str w11, [x29, #420]
    stp w14, wzr, [x12, #24]
    str xzr, [x12, #32]
    str xzr, [x12, #40]
    b .Llex_mode_applied
.Llex_mode_switch:
    cmp w14, w10
    b.hs .Llex_bad_table
    str w14, [x12]
    b .Llex_mode_applied
.Llex_mode_enter:
    lsr w13, w14, #16
    cmp w13, w10
    b.hs .Llex_bad_table
    and w14, w14, #0xffff
    cmp w14, w10
    b.hs .Llex_bad_table
    add w15, w11, #1
    cmp w15, #64
    b.hs .Llex_mode_full
    str w13, [x12]
    b .Llex_mode_push
.Llex_mode_capture:
    cbz w11, .Llex_bad_table
    lsr w13, w14, #29
    cbnz w13, .Llex_bad_table
    and w13, w14, #255
    cmp w13, w10
    b.hs .Llex_bad_table
    ubfx w13, w14, #8, #16
    cmp w13, #2
    b.lo .Llex_bad_table
    cmp w13, w9
    b.hs .Llex_bad_table
    ldr w13, [x24, x13, lsl #2]
    tbnz w13, #1, .Llex_bad_table
    mov w13, w1
    mov w15, w2
    tbz w14, #24, .Llex_mode_capture_span
    add w13, w13, #1
    sub w15, w15, #1
.Llex_mode_capture_span:
    cmp w13, w15
    b.hs .Llex_bad_table
    sub x12, x12, #24
    ldr w3, [x12, #20]
    cbnz w3, .Llex_mode_full
    tbz w16, #7, .Llex_mode_capture_write
    str x30, [x29, #2368]
    sub w3, w11, #1
    bl .Lundo_save_mode_frame
    ldr x30, [x29, #2368]
.Llex_mode_capture_write:
    stp w13, w15, [x12, #8]
    mov w3, #1
    stp w14, w3, [x12, #16]
    sub w11, w11, #1
    str w11, [x29, #420]
    b .Llex_mode_applied
.Llex_mode_begin:
    cmp w14, w10
    b.hi .Llex_bad_table
    cbz w14, .Llex_mode_begin_pending
    sub w13, w14, #1
    str w13, [x12]
.Llex_mode_begin_pending:
    ldr w13, [x12, #20]
    cmp w13, #1
    b.ne .Llex_mode_applied
    add w11, w11, #1
    cmp w11, #64
    b.hs .Llex_mode_full
    ldr w14, [x12, #16]
    and w13, w14, #255
    cmp w13, w10
    b.hs .Llex_bad_table
    ldr x3, [x12, #8]
    stp w13, wzr, [x12, #24]
    str x3, [x12, #32]
    mov w13, #2
    stp w14, w13, [x12, #40]
    str wzr, [x12, #20]
    str w11, [x29, #420]
    add x3, x29, #2048
    str w2, [x3, x11, lsl #2]
    b .Llex_mode_applied

/* Save mode frame w3 (24B + 4B body_start) into 3 undo ring entries (tags 4, 5, 6).
 * Preserves all registers except x3. */
.Lundo_save_mode_frame:
    sub sp, sp, #64
    stp x0, x1, [sp]
    stp x2, x5, [sp, #16]
    stp x9, x10, [sp, #32]
    stp x12, x13, [sp, #48]
    add x12, x29, #512
    add w5, w3, w3, lsl #1
    add x12, x12, x5, lsl #3     /* &frames[w3] */
    ldr w9, [x29, #444]          /* undo_seq */
    ldr x10, [x29, #464]         /* undo_base */
    /* Entry 0: tag 4 = UNDO_MODE_LO (bytes 0..11) */
    and w5, w9, #4095
    add x13, x10, x5, lsl #4
    orr w0, w3, #0x80000000
    ldp w1, w2, [x12]
    ldr w5, [x12, #8]
    stp w0, w1, [x13]
    stp w2, w5, [x13, #8]
    /* Entry 1: tag 5 = UNDO_MODE_HI (bytes 12..23) */
    add w9, w9, #1
    and w5, w9, #4095
    add x13, x10, x5, lsl #4
    mov w0, #0xa0000000
    orr w0, w0, w3
    ldr w1, [x12, #12]
    ldp w2, w5, [x12, #16]
    stp w0, w1, [x13]
    stp w2, w5, [x13, #8]
    /* Entry 2: tag 6 = UNDO_MODE_BODY */
    add w9, w9, #1
    and w5, w9, #4095
    add x13, x10, x5, lsl #4
    orr w0, w3, #0xc0000000
    add x12, x29, #2048
    ldr w1, [x12, x3, lsl #2]
    stp w0, w1, [x13]
    add w9, w9, #1
    str w9, [x29, #444]
.Lundo_save_mode_ret:
    ldp x0, x1, [sp]
    ldp x2, x5, [sp, #16]
    ldp x9, x10, [sp, #32]
    ldp x12, x13, [sp, #48]
    add sp, sp, #64
    ret
.Llex_mode_applied:
    mov w25, w2
    add w26, w26, #1
    ldr w9, [x24, x0, lsl #2]
    tbnz w9, #1, .Lnext_token
    tbz w16, #4, .Lconsumed_token_fast
    ret
.Llex_mode_full:
    mov w9, #7
    b .Llex_failure
.Llex_eof:
    mov w0, #0
    mov w1, w28
    mov w2, w28
    tbz w16, #4, .Lconsumed_token_fast
    ret
.Llex_full:
    mov w9, #5
    b .Llex_failure
.Llex_bad_table:
    mov w9, #6
    b .Llex_failure
.Llex_bad_scanned_table:
    sub w3, w11, w10
    ldr w0, [x19, #84]
    adds w0, w0, w3
    csinv w0, w0, wzr, cc
    str w0, [x19, #84]
    mov w9, #6
.Llex_failure:
    str w9, [x19, #80]
    mov w0, #-1
    tbz w16, #4, .Lreturn_status
    ret

/* Frame: 112..120 layout IDs; 124 depth; 128 brackets; 132 line/target indent;
 * 136 pending; 140 line start; 144..148 token; 108 end; 152 LR; 160..412 indents.
 * Layout grammars rebuild their cache. Virtual tokens never enter that cache. */
.Llayout_next:
    str x30, [x29, #152]
    ldr w9, [x29, #136]
    cbnz w9, .Llayout_pending
.Llayout_read:
    bl .Lnext_token
    cmn w0, #1
    b.eq .Llayout_return
    cbz w0, .Llayout_eof
    ldr w9, [x24, x0, lsl #2]
    tbnz w9, #2, .Llayout_newline
    stp w0, w1, [x29, #144]
    str w2, [x29, #108]
    ldr w9, [x29, #128]
    cbnz w9, .Llayout_deliver
    ldr w9, [x29, #140]
    cbz w9, .Llayout_deliver
    ldr w10, [x29, #132]
    mov w11, #0
    ldr x4, [x19, #8]
.Llayout_spaces:
    cmp w10, w1
    b.hs .Llayout_compare
    ldrb w9, [x4, x10]
    cmp w9, #32
    b.eq .Llayout_space_inc
    cmp w9, #9
    b.ne .Llayout_bad_indent
    orr w11, w11, #7
.Llayout_space_inc:
    add w10, w10, #1
    add w11, w11, #1
    b .Llayout_spaces
.Llayout_compare:
    str wzr, [x29, #140]
    str w11, [x29, #132]
    ldr w9, [x29, #124]
    add x10, x29, #160
    ldr w12, [x10, x9, lsl #2]
    cmp w11, w12
    b.eq .Llayout_deliver
    b.lo .Llayout_queue_dedent
    cmp w9, #63
    b.hs .Llayout_limit
    add w9, w9, #1
    str w9, [x29, #124]
    str w11, [x10, x9, lsl #2]
    mov w9, #1
    str w9, [x29, #136]
    ldr w0, [x29, #116]
    mov w2, w1
    b .Llayout_return
.Llayout_queue_dedent:
    mov w9, #1
    str w9, [x29, #136]
.Llayout_pending:
    ldr w9, [x29, #124]
    ldr w11, [x29, #132]
    add x10, x29, #160
    ldr w12, [x10, x9, lsl #2]
    cmp w11, w12
    b.eq .Llayout_pending_done
    b.hi .Llayout_mismatched_indent
    cbz w9, .Llayout_mismatched_indent
    sub w9, w9, #1
    str w9, [x29, #124]
    ldr w0, [x29, #120]
    ldr w1, [x29, #148]
    mov w2, w1
    b .Llayout_return
.Llayout_pending_done:
    str wzr, [x29, #136]
    ldp w0, w1, [x29, #144]
    ldr w2, [x29, #108]
    cbz w0, .Llayout_return
    b .Llayout_deliver
.Llayout_bad_indent:
    ldr w9, [x29, #436]
    tbnz w9, #5, .Llayout_resume_fallback
    str wzr, [x29, #140]
    mov w0, #1
    ldr w1, [x29, #132]
    ldr w2, [x29, #148]
    mov w9, #1
    str w9, [x29, #136]
    ldr w10, [x29, #124]
    add x9, x29, #160
    ldr w10, [x9, x10, lsl #2]
    str w10, [x29, #132]
    b .Llayout_return
.Llayout_mismatched_indent:
    ldr w9, [x29, #436]
    tbnz w9, #5, .Llayout_resume_fallback
    str wzr, [x29, #136]
    mov w0, #1
    ldr w1, [x29, #148]
    mov w2, w1
    mov w9, #1
    str w9, [x29, #136]
    add x10, x29, #160
    ldr w9, [x29, #124]
    ldr w11, [x10, x9, lsl #2]
    str w11, [x29, #132]
    b .Llayout_return
.Llayout_resume_fallback:
    mov w9, #12
    str w9, [x19, #80]
    mov w0, #-1
    b .Llayout_return
.Llayout_newline:
    ldr w9, [x29, #128]
    cbnz w9, .Llayout_read
    ldr w9, [x29, #140]
    str w2, [x29, #132]
    cbnz w9, .Llayout_read
    mov w9, #1
    str w9, [x29, #140]
    b .Llayout_return
.Llayout_deliver:
    ldr w9, [x24, x0, lsl #2]
    tbz w9, #5, .Llayout_close
    ldr w10, [x29, #128]
    add w10, w10, #1
    str w10, [x29, #128]
.Llayout_close:
    tbz w9, #6, .Llayout_mark_line
    ldr w10, [x29, #128]
    cbz w10, .Llayout_mark_line
    sub w10, w10, #1
    str w10, [x29, #128]
.Llayout_mark_line:
    str wzr, [x29, #140]
    b .Llayout_return
.Llayout_eof:
    stp w0, w1, [x29, #144]
    str w2, [x29, #108]
    str wzr, [x29, #132]
    mov w9, #1
    str w9, [x29, #136]
    ldr w9, [x29, #140]
    cbnz w9, .Llayout_pending
    mov w9, #1
    str w9, [x29, #140]
    ldr w0, [x29, #112]
    b .Llayout_return
.Llayout_limit:
    mov w9, #4
    str w9, [x19, #80]
    mov w0, #-1
.Llayout_return:
    ldr x30, [x29, #152]
    ret

.p2align 2
.globl ENTRY(ironoak_invalidate)
ENTRY(ironoak_invalidate):
    cbz x0, .Linvalidate_argument
    cbz x1, .Linvalidate_argument
    ldp w2, w3, [x1]
    ldr w4, [x1, #8]
    cmp w2, w3
    b.hi .Linvalidate_argument
    cmp w4, w2
    b.lo .Linvalidate_argument
    ldr x5, [x0, #16]
    lsr x6, x5, #32
    cbnz x6, .Linvalidate_argument
    cmp x3, x5
    b.hi .Linvalidate_argument
    sub x5, x5, x3
    add x5, x5, x4
    lsr x5, x5, #32
    cbnz x5, .Linvalidate_argument
    ldr w3, [x0, #68]
    ldr w4, [x0, #64]
    cmp w3, w4
    b.hi .Linvalidate_argument
    ldr x4, [x0, #56]
    cbz x4, .Linvalidate_argument
    mov w5, #0
    dup v16.4s, w2
.Linvalidate_simd:
    sub w7, w3, w5
    cmp w7, #4
    b.lo .Linvalidate_loop
    ld4 {v0.4s, v1.4s, v2.4s, v3.4s}, [x4], #64
    cmhs v3.4s, v3.4s, v16.4s
    umaxv s3, v3.4s
    fmov w7, s3
    cbnz w7, .Linvalidate_simd_hit
    add w5, w5, #4
    b .Linvalidate_simd
.Linvalidate_simd_hit:
    sub x4, x4, #64
.Linvalidate_loop:
    cmp w5, w3
    b.hs .Linvalidate_done
    ldr w6, [x4, #12]
    cmp w6, w2
    b.hs .Linvalidate_done
    add x4, x4, #16
    add w5, w5, #1
    b .Linvalidate_loop
.Linvalidate_done:
    str w5, [x0, #68]
    mov w0, #0
    ret
.Linvalidate_argument:
    mov w0, #2
    ret

.p2align 2
.globl ENTRY(ironoak_node_child)
ENTRY(ironoak_node_child):
    cbz x0, .Lchild_none
    cmp w2, w1
    b.hs .Lchild_none
    add x4, x0, x2, lsl #5
    ldr w2, [x4, #16]
.Lchild_loop:
    cmp w2, w1
    b.hs .Lchild_none
    cbz w3, .Lchild_found
    sub w3, w3, #1
    add x4, x0, x2, lsl #5
    ldr w2, [x4, #24]
    b .Lchild_loop
.Lchild_found:
    mov w0, w2
    ret
.Lchild_none:
    mov w0, #-1
    ret

#ifndef __APPLE__
.section .note.GNU-stack,"",@progbits
#endif
