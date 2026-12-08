# Research and integration contracts

This page names the records the manager exposes to other tools. All are
`version: 1` JSON with additive, defaulted fields: a reader must ignore fields
it does not know and may treat a missing optional field as absent, not as an
error. No record carries a machine-specific path in its identity digest.

## The four distinct records

| Record | Answers | Produced by |
|---|---|---|
| Environment specification | What environment is required: deployment mode, recipe digest, game version, profile manifest hash, mod source identities | `experiment spec`, embedded in an experiment record |
| Experiment specification | What experiment is requested: the environment inputs plus the save revision and linked artifact hashes | `experiment spec` |
| Execution record | What actually ran: managed session id, state, backend, game PID/exit code, result revision and diff counts | `experiment` record `execution` section |
| Evidence | What can be checked afterwards: record/specification digests, artifact SHA-256 values, save metadata, batch/item statuses, verification outcomes | `experiment verify`, operation phases, save-set revisions |

An experiment record is a snapshot of all four at collection time; the
specification is available separately so a plan can be reviewed before
execution. `experiment bundle` writes the specification, record and a
verification manifest together under one directory, rehashing linked artifacts
and recording the outcome. The manifest carries the content-derived save
identity and the semantic save metadata as evidence; semantic fields are not
folded into the environment digest, so a parser refinement cannot silently
redefine an old experiment's identity.

`experiment results` records the evidence side separately:

```json
{
  "observations": ["money unchanged"],
  "outcome": "confirmed",
  "conclusion": "the mod did not alter money",
  "evidence": ["save money delta was zero"],
  "recorded_unix": 0
}
```

`outcome` is `confirmed`, `refuted` or `inconclusive`. Results are deliberately
excluded from the environment/record digest: changing a conclusion does not
change what was executed, and verification reports a results difference as a
note rather than rewriting identity.

## Experiment specification (`ExperimentSpecification`)

```json
{
  "version": 1,
  "profile": "main",
  "profile_manifest_hash": "sha256:…",
  "environment": {
    "mode": "environment",
    "recipe_sha256": "sha256:…",
    "game_version": "1.0-us"
  },
  "save": {
    "name": "main",
    "revision": "rev-…",
    "content_sha256": "sha256:…",
    "linked_artifacts": [
      {"provider": "input-lab", "format": "xvpe-input-trace", "sha256": "sha256:…"}
    ]
  },
  "mods": [
    {"id": "mod-a", "enabled": true, "source_tree_sha256": "sha256:…"}
  ],
  "design": {
    "hypothesis": "the mod does not change save money",
    "intervention": "complete one mission",
    "independent_variables": ["mod set"],
    "controls": ["vanilla profile"],
    "measurements": ["save money delta"],
    "validity_criteria": ["same starting revision"]
  },
  "digest": "sha256:…"
}
```

The digest covers profile identity, environment inputs, the save selection
(including the revision's content-derived identity, not only its set name/id),
linked artifact hashes, every mod id/enabled/source hash, and the optional
operator-authored design. It excludes timestamps and paths. Two machines with
the same inputs produce the same specification digest, and independently
captured identical save states agree even when their set names or revision ids
differ.

## Input recordings

The manager does not define another input format. An `input-lab` or `xvpe`
artifact is validated as the canonical `xvpe-trainer-capture::InputTrace` wire
shape:

- TOML or JSON;
- a `profile` (string or tagged variant);
- `arrivals`, each with a `token` and an `at` stamp;
- optional `sticks`, `triggers`, `pointers` and `clicks`;
- `at` is the whole nanosecond count (`xvpe-serialization` writes `Duration`
  that way; its TOML backend writes the 128-bit value as a decimal string).
  JSON numbers and `{secs,nanos}` are accepted for tooling that already emits
  them;
- each stream is chronological, stick axes are in `-1..=1`, trigger depth in
  `0..=1`, and pointer positions are finite.

The artifact stays where the owning tool keeps it. The manager records its
provider, format, path and SHA-256 on a save revision, and includes the hash (not
the path) in the experiment identity.

## Emulator state

PCSX2 is the first supported emulator target. A `.p2s` file is a ZIP container;
the manager requires the `PCSX2 Savestate Version.id` entry, reports its recorded
version, and inventories recognized memory entries and their sizes. A
manager-derived layout hash over the sorted entry names/sizes identifies the
container layout for comparison; it is not a core-declared state-format hash.
Other emulator states may be linked as opaque machine state with an explicit
note. None is interpreted or restored as a save file. A state identity is its
SHA-256 and format/core, not the filename.

A complete emulator experiment needs more context than the state blob. The
manager reads an optional sidecar named `<state-file>.context.json`; a malformed
or unsupported sidecar fails validation, and a missing one is reported as
unknown rather than guessed:

```json
{"version":1,"core_id":"pcsx2","core_version":"2.0","system":"ps2",
 "image_sha256":"sha256:…","modifications":["sha256:…"],
 "config_sha256":"sha256:…","persistent_saves":["sha256:…"],
 "timing":"ntsc-60","determinism":"strict","host_extensions":[]}
```

The linked artifact and experiment record carry the validated context, so a
state's core/image/configuration/determinism identity is associated without
adding another state format. The table below names every field.

| Field | Meaning |
|---|---|
| `core_id`, `core_version` | Which emulator core wrote the state |
| `system` | Guest system identity |
| `image_sha256` | Original guest image identity |
| `modification_sha256[]` | Applied guest patches/mod identities |
| `config_sha256` | Emulator configuration that affects execution |
| `persistent_save_sha256[]` | Guest save files, when separate from machine state |
| `state_sha256`, `state_format` | The machine-state snapshot and its layout |
| `input_trace_sha256` | The canonical InputTrace used for the run |
| `timing`, `determinism` | Declared timing/frame capabilities and determinism strength |
| `host_extensions[]` | Host-side XVPE extensions or hooks |

This maps onto `xvpe-emulation-contract`'s distinction between a core's declared
state-layout identity, validated images/system files, and the replay inputs. The
manager does not invent a state format or claim determinism; a missing field is
reported as unknown.

## Operation lifecycle

Consequential package actions expose the same phases to humans and AI:

1. **Inspection** — read the durable plan or batch.
2. **Proposal** — list the exact items and artifacts, with a digest over every
   decision-bearing field.
3. **Preview** — the reviewed plan itself; applying never re-resolves versions.
4. **Validation** — name items lacking an immutable digest or restorable
   version.
5. **Authorization** — an explicit digest, refused if the target changed.
6. **Execution** — only from an authorized operation whose target still
   recomputes to the same digest.
7. **Verification** — re-read the durable batch and record the terminal status.

Update apply, batch rollback, library import, permanent deployment and profile
patch implement this lifecycle. `operation list` enumerates recorded operations
newest-first (states, targets, authorization digests), so a caller can resume an
authorization without knowing a generated id. A typed import binds the package
content identity and the exact analyzed plan; a typed deployment binds the same
identity and plan but writes game files; a typed patch binds the whole profile
document and the validated operation list, previews the target file and verifies
the exact written tail. Network storefront actions beyond discovery are not yet
wrapped; they must not claim the lifecycle until they do.

## Package discovery

`package browse` indexes installed packages. `storefront browse <dir>
[--query TEXT]` is the first discovery provider for packages that are *not*
installed: it runs the same analysis and refusals as import over a local folder
of archives or extracted packages and reports each entry as `installable`,
`needs-review` or `refused`, with its package identity, display name/version,
declared dependencies and whether that id is already imported. The query matches
those fields and the path. It extracts and imports nothing. A network provider
can return the same entry shape later.

`storefront install <dir> <package-id> [--profile name|--no-profile]` acts on a
discovered entry: it re-checks the source, imports under the analyzed package id
with the run lock, and optionally adds the imported config to the requested
profile. Refused entries cannot be installed through this path.

`storefront search <query>` is the first network discovery provider: it queries
GitHub's repository search over HTTPS and reports name, description, URL, stars,
update time and license. `--nexus <game-domain>` switches to the Nexus v1
search endpoint, using the configured API key only in the `apikey` header, and
reports name, summary, version, author, downloads and update time. Both are
external candidates, not verified installable packages; a release must still be
downloaded, reviewed and imported through the normal analysis path.

`storefront resolve --github owner/repo` or `--nexus DOMAIN MOD-ID` turns a
search result into concrete release assets or the Nexus main file, including
available size/hash and whether a page handoff is required. `storefront fetch`
streams the selected GitHub asset, or the Nexus main file when the account has a
direct link, to a new output file over HTTPS, verifies size/hash when supplied,
and refuses overwrite. Downloads are bounded (8 GiB, or the declared asset size
when smaller). A free Nexus account gets an explicit page-handoff error.
Neither resolve nor fetch imports; the downloaded artifact must still be
reviewed and imported through normal package analysis.

`storefront acquire` combines verified fetch with `operation propose-import`: it
downloads the selected artifact, analyzes it, and returns the operation id and
authorization digest. Nothing is imported until the caller authorizes the
proposal and runs `import --operation`.

`storefront search --save` merges external results into
`.sa-mod-manager/storefront/catalog.json`, keyed by provider and URL;
`storefront catalog [--query]` lists the persisted discoveries. Catalog entries
remain external candidates, not package identities or installability claims.

## Consumer notes- **Input Lab / Game Research Harness**: emit the canonical InputTrace wire
  shape; associate it with a save revision via `saves set link` or the runtime
  bridge, then export an experiment specification before running.
- **KWB**: the operation proposal follows KWB's preview-bound-to-exact-snapshot
  pattern: a changed proposal is a different proposal, and apply compares the
  identity it was handed.
- **Nomos**: a conformance/standards toolchain, not a runtime contract; the
  operation/experiment JSON is the interface.
- **Study Lab**: consume the specification digest and evidence hashes; do not
  infer machine paths from records.
