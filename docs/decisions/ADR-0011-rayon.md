# ADR-0011 · Batch dependency: rayon (run parallelism)

> English translation of [`../adr/ADR-0011-rayon.md`](../adr/ADR-0011-rayon.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (19 Nov 2026 — step 0 of T14b ratified by the human reviewer
via question tool, Q1–Q5 all as recommended; this ADR had already been
approved on that occasion, here its execution is recorded).
**Task**: T14b · **Interface**: I-09 (`DOC/Interfacce/I-09-batch.md`,
clarification ratified in the same step 0) · **Evidence**: minutes and probes
`TMP/t14b/passo0/` (parallelism probe, `rayon-tree.txt`, byte parity).

## Context

The `batch::run` of T13/T14 was sequential: one thread, one document at a
time. The step 0 probe measured that the single-document CLI spends 85–95% of
its per-document time building the `Engine` (font scanning), but in
the batch the engine is already shared (I-08/I-09) and the bottleneck becomes the
conversion itself: the probe on 78 documents measured **1831 → 716 ms warm
(×2.5–2.6 at 16 threads)**, with byte parity on every configuration (2/4/16 threads,
cold and warm engine). The suspected residual ceiling is the Mutex of the
shaping-plan cache (lock only for get/insert, never during
shaping): a declared gap, outside the T14b scope.

## Decision

Dependency **`rayon` 1.12.0** (MIT OR Apache-2.0), **confined to the `batch`
crate only** (no other workspace crate may depend on rayon: the I-13
GUI and the CLI stay unaware of the pool). Transitive tree of 5 crates — either,
rayon-core, crossbeam-deque, crossbeam-epoch, crossbeam-utils — all MIT OR
Apache-2.0 (census `rayon-tree.txt`, Sacra 9 satisfied).

The ratified design (D1–D5 of step 0):

- **D1** — parallelism lives **inside** `batch::run`: the I-09 signature is
  unchanged (`run(&Engine, &BatchPlan, &dyn Progress)`), the caller does not change.
- **D2** — the entries that need the engine become rayon tasks on the
  global pool; a **coordinator** (the caller's own thread) drains the
  workers' messages through an mpsc channel and emits the `Progress` events **in plan
  order**: the event sequence is byte-for-byte that of the sequential run and
  the `Progress` trait does **not** take `Send`/`Sync` bounds (the I-13 GUI stays
  untouched). Since `rayon::scope` requires a `Send` closure and `&dyn Progress` is
  not `Sync`, the rayon scope lives in a dedicated **driver
  thread** that captures only `Sync` data (engine, plan, sender); the receiver and the
  trait stay on the caller's thread. Zero `unsafe`.
- **D3** — in merge mode the workers return the `Composed` to the
  coordinator, which accumulates and merges **in plan order**.
- **D4** — write-error semantics: after a write
  failure the parallel run may have converted and written later entries (a
  side effect documented in the I-09 clarification); the return value stays
  the sequential one — the first write error in plan order, discarded
  rows.
- **D5** — optional CLI flag `--jobs <N>` (minimum 1), default = rayon
  pool (all logical cores); one-time per-process configuration via
  `batch::configure_workers` (build of the global pool, first-call-wins).

`Msg::Done` boxes its own payload in a `Box` (clippy `large_enum_variant`:
the `Outcome` carries an entire `RenderDocument` in merge mode).

## Consequences

- The output does not depend on the number of workers: parity is certified by the
  T14b gate (82 PDFs on corpus, separate + merge per tier, byte-identical
  between sequential run, default pool and `--jobs 2`).
- The L4 batch baseline goes from 2.273 s (T14, sequential) to **1.574 s** for
  78 documents (0.020 s/doc; **115.5×** vs LibreOffice 181.700 s). The gain
  is sub-linear compared to the pure probe because the baseline includes the
  per-tier invocations (process floor and non-amortizable font scanning).
- The per-document cost stays that of the probe when the batch is small;
  no measured regression on the single-document paths (raster gate and slow
  lane green).
- `configure_workers` is best-effort and per-process: the first configuration
  wins, later ones are ignored (error logged, dedicated test). The tests of the
  crate use the pool already initialized by the test process.
