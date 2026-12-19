//! Host-adaptive, zero-dependency multi-core batch parsing.
//!
//! Uses `std::thread::available_parallelism` and `std::thread::scope` with
//! Longest-Processing-Time-First (LPT) ordering, adaptive-granularity atomic
//! work stealing, and per-worker `Parser` arena reuse.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use crate::{Error, Language, Limits, Parser, Tree};

/// Default minimum bytes per worker to amortize thread wake-up and cache warm-up.
const DEFAULT_MIN_BYTES_PER_WORKER: usize = 128 * 1024;

/// File size threshold above which workers claim one file at a time for optimal makespan.
const LARGE_FILE_BYTES: usize = 8 * 1024;

/// Maximum micro-batch size when claiming small files at the LPT tail.
const MAX_SMALL_BATCH: usize = 4;

/// Hard upper bound on spawned worker threads to prevent thread/stack exhaustion.
const MAX_PARALLEL_WORKERS: usize = 256;

/// Configuration for host-adaptive parallel batch parsing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParallelConfig {
    /// Upper bound on worker threads. `0` (default) queries the host via
    /// [`std::thread::available_parallelism`].
    pub max_workers: usize,
    /// Minimum average input bytes per worker thread before spawning additional
    /// workers (default: `131_072` / 128 KiB).
    pub min_bytes_per_worker: usize,
    /// Arena limits used when constructing each worker's reusable [`Parser`].
    pub limits: Limits,
}

impl Default for ParallelConfig {
    fn default() -> Self {
        Self {
            max_workers: 0,
            min_bytes_per_worker: DEFAULT_MIN_BYTES_PER_WORKER,
            limits: Limits::default(),
        }
    }
}

/// Return the host's logical parallelism (always at least `1`).
pub fn host_parallelism() -> usize {
    thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
}

/// Choose an optimal worker count for a batch of input byte lengths.
///
/// Combines three physical bounds:
/// 1. **Host parallelism:** capped at `max_workers` (or [`host_parallelism`] when `0`).
/// 2. **Amdahl critical-path bound:** `ceil(total_bytes / max_file_bytes)` — extra
///    threads cannot finish faster than the single largest file.
/// 3. **Amortization bound:** `total_bytes / min_bytes_per_worker` — prevents small
///    batches from paying thread-spawn and cache-warmup overhead.
pub fn choose_workers_for_lengths(
    lengths: &[usize],
    max_workers: usize,
    min_bytes_per_worker: usize,
) -> usize {
    if lengths.len() <= 1 {
        return 1;
    }
    let cap = if max_workers == 0 {
        host_parallelism()
    } else {
        max_workers
    }
    .min(MAX_PARALLEL_WORKERS);
    if cap <= 1 {
        return 1;
    }
    let mut total_bytes: usize = 0;
    let mut max_bytes: usize = 0;
    for &len in lengths {
        total_bytes = total_bytes.saturating_add(len);
        if len > max_bytes {
            max_bytes = len;
        }
    }
    if max_bytes == 0 {
        return 1;
    }
    let min_bytes = min_bytes_per_worker.max(1);
    if total_bytes < min_bytes.saturating_mul(2) {
        return 1;
    }
    let by_critical_path = total_bytes.div_ceil(max_bytes);
    let by_amortization = total_bytes / min_bytes;
    cap.min(lengths.len())
        .min(by_critical_path)
        .min(by_amortization)
        .max(1)
}

/// Choose an optimal worker count for a slice of UTF-8 sources.
pub fn choose_workers<S: AsRef<str>>(
    sources: &[S],
    max_workers: usize,
    min_bytes_per_worker: usize,
) -> usize {
    let lengths: Vec<usize> = sources.iter().map(|s| s.as_ref().len()).collect();
    choose_workers_for_lengths(&lengths, max_workers, min_bytes_per_worker)
}

/// Reusable multi-core parser pool for a single [`Language`].
///
/// Maintains one persistent [`Parser`] per active worker across batches so
/// arenas are allocated once and reused with zero per-file heap churn.
pub struct ParallelParser<'g> {
    language: Language<'g>,
    config: ParallelConfig,
    parsers: Vec<Parser<'g>>,
}

impl<'g> ParallelParser<'g> {
    /// Create a parallel parser using default host-adaptive settings.
    pub fn new(language: Language<'g>) -> Self {
        Self::with_config(language, ParallelConfig::default())
    }

    /// Create a parallel parser with explicit arena limits and default core scaling.
    pub fn with_limits(language: Language<'g>, limits: Limits) -> Self {
        Self::with_config(
            language,
            ParallelConfig {
                limits,
                ..ParallelConfig::default()
            },
        )
    }

    /// Create a parallel parser with full scheduling and limit configuration.
    pub fn with_config(language: Language<'g>, config: ParallelConfig) -> Self {
        Self {
            language,
            config,
            parsers: Vec::new(),
        }
    }

    /// Return the scheduling configuration.
    pub fn config(&self) -> ParallelConfig {
        self.config
    }

    /// Return how many worker threads this parser would span for `sources`.
    pub fn workers_for<S: AsRef<str>>(&self, sources: &[S]) -> usize {
        choose_workers(
            sources,
            self.config.max_workers,
            self.config.min_bytes_per_worker,
        )
    }

    /// Parse all `sources` in parallel, returning results in original input order.
    ///
    /// Each parsed [`Tree`] is compacted to its exact active node count and its
    /// oversized parsing arena is immediately recycled on the worker thread so
    /// retaining many trees does not hold multi-megabyte buffer slack per file.
    pub fn parse_all<S: AsRef<str> + Sync>(
        &mut self,
        sources: &[S],
    ) -> Vec<Result<Tree<'g>, Error>> {
        self.parse_map(sources, |_, mut result| {
            if let Ok(tree) = &mut result {
                tree.compact_and_recycle();
            }
            result
        })
    }

    /// Parse all `sources` in parallel, running `f(index, result)` on each worker
    /// thread immediately after parsing and collecting outputs in original input order.
    ///
    /// Prefer this over [`Self::parse_all`] when extracting compact summaries,
    /// symbol tables, or IR so each [`Tree`] can be dropped immediately on the worker.
    pub fn parse_map<S, T, F>(&mut self, sources: &[S], f: F) -> Vec<T>
    where
        S: AsRef<str> + Sync,
        T: Send,
        F: Fn(usize, Result<Tree<'g>, Error>) -> T + Sync,
    {
        if sources.is_empty() {
            return Vec::new();
        }
        let lengths: Vec<usize> = sources.iter().map(|s| s.as_ref().len()).collect();
        let workers = choose_workers_for_lengths(
            &lengths,
            self.config.max_workers,
            self.config.min_bytes_per_worker,
        );
        self.ensure_parsers(workers);

        if workers <= 1 {
            let parser = &mut self.parsers[0];
            let out: Vec<T> = sources
                .iter()
                .enumerate()
                .map(|(idx, src)| f(idx, parser.parse(src.as_ref())))
                .collect();
            parser.reclaim_for_parallel_reuse();
            return out;
        }

        let order = lpt_order(&lengths);
        let cursor = AtomicUsize::new(0);
        let n = order.len();
        let f_ref = &f;
        let order_ref = &order;
        let lengths_ref = &lengths;

        let buckets: Vec<Vec<(usize, T)>> = thread::scope(|scope| {
            let mut handles = Vec::with_capacity(workers);
            for parser in self.parsers.iter_mut().take(workers) {
                let cursor_ref = &cursor;
                handles.push(
                    thread::Builder::new()
                        .stack_size(16 * 1024 * 1024)
                        .spawn_scoped(scope, move || {
                            let mut local = Vec::with_capacity((n / workers).saturating_add(4));
                            loop {
                                let cur = cursor_ref.load(Ordering::Relaxed);
                                if cur >= n {
                                    break;
                                }
                                let batch =
                                    claim_batch(lengths_ref[order_ref[cur]], n - cur, workers);
                                let start = cursor_ref.fetch_add(batch, Ordering::Relaxed);
                                if start >= n {
                                    break;
                                }
                                let end = start.saturating_add(batch).min(n);
                                for &orig_idx in &order_ref[start..end] {
                                    let res = parser.parse(sources[orig_idx].as_ref());
                                    local.push((orig_idx, f_ref(orig_idx, res)));
                                }
                            }
                            parser.reclaim_for_parallel_reuse();
                            local
                        })
                        .expect("ironoak worker thread spawn"),
                );
            }
            handles
                .into_iter()
                .map(|h| match h.join() {
                    Ok(bucket) => bucket,
                    Err(payload) => std::panic::resume_unwind(payload),
                })
                .collect()
        });

        scatter_in_order(n, buckets)
    }

    fn ensure_parsers(&mut self, workers: usize) {
        while self.parsers.len() < workers {
            self.parsers
                .push(Parser::with_limits(self.language, self.config.limits));
        }
    }
}

/// Parse a heterogeneous (multi-language) batch of `(Language, source)` items in
/// parallel using global LPT ordering, adaptive work stealing, and per-worker
/// language parser reuse.
///
/// Outputs are returned in original input order.
pub fn parse_polyglot_map<'g, S, T, F>(
    inputs: &[(Language<'g>, S)],
    config: ParallelConfig,
    f: F,
) -> Vec<T>
where
    S: AsRef<str> + Sync,
    T: Send,
    F: Fn(usize, Result<Tree<'g>, Error>) -> T + Sync,
{
    if inputs.is_empty() {
        return Vec::new();
    }
    let lengths: Vec<usize> = inputs.iter().map(|(_, s)| s.as_ref().len()).collect();
    let workers =
        choose_workers_for_lengths(&lengths, config.max_workers, config.min_bytes_per_worker);

    if workers <= 1 {
        let mut cache: HashMap<usize, Parser<'g>> = HashMap::new();
        return inputs
            .iter()
            .enumerate()
            .map(|(idx, (lang, src))| {
                let key = lang.grammar_key();
                let parser = cache
                    .entry(key)
                    .or_insert_with(|| Parser::with_limits(*lang, config.limits));
                f(idx, parser.parse(src.as_ref()))
            })
            .collect();
    }

    let order = lpt_order(&lengths);
    let cursor = AtomicUsize::new(0);
    let n = order.len();
    let f_ref = &f;
    let order_ref = &order;
    let lengths_ref = &lengths;

    let buckets: Vec<Vec<(usize, T)>> = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let cursor_ref = &cursor;
            handles.push(
                thread::Builder::new()
                    .stack_size(16 * 1024 * 1024)
                    .spawn_scoped(scope, move || {
                        let mut cache: HashMap<usize, Parser<'g>> = HashMap::new();
                        let mut local = Vec::with_capacity((n / workers).saturating_add(4));
                        loop {
                            let cur = cursor_ref.load(Ordering::Relaxed);
                            if cur >= n {
                                break;
                            }
                            let batch = claim_batch(lengths_ref[order_ref[cur]], n - cur, workers);
                            let start = cursor_ref.fetch_add(batch, Ordering::Relaxed);
                            if start >= n {
                                break;
                            }
                            let end = start.saturating_add(batch).min(n);
                            for &orig_idx in &order_ref[start..end] {
                                let (lang, src) = &inputs[orig_idx];
                                let key = lang.grammar_key();
                                let parser = cache
                                    .entry(key)
                                    .or_insert_with(|| Parser::with_limits(*lang, config.limits));
                                let res = parser.parse(src.as_ref());
                                local.push((orig_idx, f_ref(orig_idx, res)));
                            }
                        }
                        local
                    })
                    .expect("ironoak worker thread spawn"),
            );
        }
        handles
            .into_iter()
            .map(|h| match h.join() {
                Ok(bucket) => bucket,
                Err(payload) => std::panic::resume_unwind(payload),
            })
            .collect()
    });

    scatter_in_order(n, buckets)
}

#[inline]
fn lpt_order(lengths: &[usize]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lengths.len()).collect();
    order.sort_unstable_by(|&a, &b| lengths[b].cmp(&lengths[a]));
    order
}

#[inline]
fn claim_batch(head_len: usize, remaining: usize, workers: usize) -> usize {
    if head_len > LARGE_FILE_BYTES {
        1
    } else {
        (remaining / workers.saturating_mul(4).max(1)).clamp(1, MAX_SMALL_BATCH)
    }
}

fn scatter_in_order<T>(len: usize, buckets: Vec<Vec<(usize, T)>>) -> Vec<T> {
    let mut slots: Vec<Option<T>> = (0..len).map(|_| None).collect();
    for bucket in buckets {
        for (idx, val) in bucket {
            slots[idx] = Some(val);
        }
    }
    slots
        .into_iter()
        .map(|slot| slot.expect("every input index processed exactly once"))
        .collect()
}
