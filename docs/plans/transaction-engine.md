# Shared recoverable transaction state machine — design note

The December 7 review recommends introducing one recoverable transaction state
machine, because deployment, save sessions, bootstrap installs and update
batches each implement prepare / mutate / capture / commit / rollback / recover
separately. This note is the consolidation plan; it intentionally does not
change behavior yet. The contracts below are already enforced per system and
covered by tests, so they are the stable base to extract.

## Lifecycle the four systems share

| Stage | Meaning |
|---|---|
| prepare | Validate inputs and write a durable journal before any mutation. |
| preserve | Copy or hash everything a rollback needs (pre-session saves, version captures, profile snapshots). |
| mutate | Apply the planned changes; every touched path is recorded. |
| capture | Record the resulting state (progress revision, installed versions). |
| restore/rollback | Return the live tree to the preserved state. |
| finalize | Verify the result, write the terminal state, release locks. |
| recover | On the next start, continue from the last durable state; never invent progress. |

## Invariants (all currently implemented per system)

1. A journal exists before the first live mutation.
2. State transitions are written durably; recovery only moves forward from the
   persisted state.
3. A captured result is persisted before restoration; an interrupted restore is
   completed, not recaptured.
4. Recovery is idempotent and refuses while the owning process (or the game it
   launched) is still alive.
5. Locks are process-aware; overlapping resources are refused.
6. Failures keep the journal for explicit recovery and say what was preserved.
7. Content identity (SHA-256 manifests) decides drift; size/mtime alone is not
   treated as proof where a hash exists.

## Existing implementations and their states

| System | Journal | Durable states | Recovery entry |
|---|---|---|---|
| Native deployment | `journals/*.journal` + backups | prepare → mutate → rollback/finalize | `recover`, `cleanup-run` |
| Save session | `sessions/<id>.json` | prepared → materialized → captured → restoring → finalized (also restore-failed) | `saves session recover` |
| Bootstrap install | install manifest (in-progress marker) | installing → installed / failed | bootstrap recovery |
| Update batch | `update/batches/<id>.json` | running (pending/applied/failed per item) → applied/partial/rolled-back | `update rollback-batch` |

## Proposed module

`crates/sa-mod-manager-engine/src/workspace/transaction.rs`:

- `TransactionState` vocabulary shared by all four journals (the current
  strings stay on disk; the type parses/validates them and rejects unknown
  transitions).
- `Journal<T>`: atomic write of a typed record with `state`, `updated_unix`,
  and a schema version; `transition(&mut T, next_state)` writes before
  returning.
- `ResourceLockSet`: the process-aware lock logic already used by save sessions
  (pid/created, live-owner grace, overlap checks), generalized over resource
  paths.
- `recover_forward(session, steps)` for staged restoration that persists each
  transition.

## Incremental extraction order

1. **[done]** Move the lock implementation into `crates/sa-mod-manager-engine/src/workspace/transaction.rs`
   and make save sessions its first consumer (no behavior change): the durable
   lock record, parse (including legacy formats), process-alive check,
   journal-aware staleness, and resource-overlap checks live there now, with
   their tests. Save sessions pass a journal-state lookup so the module has no
   dependency on the save-session implementation.
2. **[done]** Add `Journal<T>` (typed, atomic whole-record write/read with a
   lifecycle label) and convert update batches and save sessions to it. The
   batch outline before mutation and the per-item rewrites keep their format.
   Update batches also carry a typed `BatchState`: every status change goes
   through `transition()`, and `rolled-back` is terminal (tested).
3. **[done for save sessions]** A typed save-session state vocabulary is
   implemented: `SessionState` parses every durable state (including the older
   `restored`), maps back to the on-disk string, drives `is_finalized` and the
   recovery branch, and all assignments go through `transition()`, which refuses
   to leave the terminal `finalized` state. The table-driven recovery matrix
   stays in the save-session tests for now; it moves next to the shared module
   when the vocabulary itself moves.
4. **[bootstrap done]** Bootstrap installs read and write their manifest
   through the shared `Journal` and speak a typed `BootstrapState`
   (`installing`/`installed`, with `in_progress` kept for older manifests).
   Native deployment still uses its line-oriented file journal; converting it
   is the next step because its journal carries file backups, not a single
   record.
5. Only then consider moving the generalized pieces to XVPE.

## Interruption test matrix

For every state a journal can durably hold, a test starts from that state on
disk, invokes recovery, and asserts: live files match the preserved state,
captured results exist only for real progress, the journal reaches a terminal
state, and locks are released. Save sessions already have this table; update
batches cover an interrupted running batch and the durable pending outline.

## Non-goals for this step

- No change to on-disk journal schemas; readers accept the existing strings.
- No new background daemon; recovery stays explicit or opt-in on start.
- No claim of exact state beyond what a capture records (save files, not game
  execution state).
