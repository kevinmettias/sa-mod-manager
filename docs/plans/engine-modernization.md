# Engine modernization research

This is a research plan, not an implementation claim. It defines what the
manager can investigate or supply without replacing a proprietary engine, and
what must be proven before any runtime change is attempted.

## Scope by engine

| Game family | Engine reality | Modernization boundary |
|---|---|---|
| GTA San Andreas (1.0 US / Steam) | RenderWare 3.x, 32-bit, D3D9, ASI/CLEO/ModLoader extension ecosystem | The manager can model files, saves, input and environment; replacing the renderer or memory model is a separate binary-level project with compatibility risk. |
| GTA IV / EFLC | RAGE, 32-bit, ScriptHook/ASI ecosystem | Similar; archive and script formats are proprietary and treated as external-tool work. |
| GTA V | RAGE, 64-bit, ScriptHookV/ASI ecosystem | A richer 64-bit target, but still proprietary and externally hooked. |
| Saints Row 2 / 3 / Remastered | Proprietary engines, loose-file and VPP/archive deployment | The manager owns environment and save context; archive editing remains deferred. |
| Emulated guests (PCSX2 first) | Guest machine state plus host core | The manager records state/input/environment identity; the emulator owns execution and determinism. |

## Questions worth answering first

1. **What can change without a binary hook?** Settings, load order,
   configuration patches, save-state selection and launch arguments are
   reversible and already modeled. These are the safe modernization surface.
2. **What can an external runtime bridge observe?** Frame timing, input
   arrival, exit state and save writes can be recorded by a cooperative hook.
   The manager-side bridge protocol already exists; instrumentation is
   per-game.
3. **What would determinism require?** A fixed step or recorded frame stream, a
   declared core/guest image identity, recorded input, and a state hash. Without
   all four, a “replay” is a recording, not evidence.
4. **What belongs to XVPE?** Platform-independent mechanisms (input model,
   frame ledger, state-format identity) belong there. Game-specific offsets,
   anti-cheat interfaces and proprietary renderer replacements do not.

## Experiment ladder

Each rung must be reversible and evidenced before the next:

1. **Read-only telemetry** — process identity, executable hash, version, logs,
   save writes. No behavior change.
2. **Configuration and load-order experiments** — environment recipe plus save
   revision, compared by experiment bundle.
3. **Cooperative input recording** — canonical InputTrace captured beside a
   session; no injection into the game's input path.
4. **External observation hook** — a per-game bridge that reports frames and
   input arrival without altering gameplay logic.
5. **Script-level interventions** — CLEO/ModLoader or equivalent, with the
   original files retained and a rollback journal.
6. **Renderer or engine replacement** — out of scope until a separate project
   defines compatibility, anti-cheat, licensing and deterministic evidence.

## Evidence required before claiming modernization

- A recorded environment specification and content-derived game/package identity.
- A save revision and semantic save metadata.
- A canonical InputTrace plus session/execution record.
- Frame/timing capability declared by the runtime, not inferred.
- A verified experiment bundle, with results and validity criteria.
- A clean baseline and rollback path that never edits the original install
  in place when producing experimental transformations.

## Manager responsibilities

The manager owns environment composition, historical state, input/session
association, experiment identity and evidence retention. It does not own a
renderer, a memory patcher, anti-cheat bypass or a proprietary archive format.
Engine-modernization work that needs those belongs in a separately authorized
project and must consume the manager's records rather than invent parallel ones.

## Current status

- Read-only engine capability report: `engine inspect` reads executable bitness,
  large-address-aware state, Windows subsystem version, image base and the
  renderer/loader DLLs present.
- Read-only telemetry and environment/save/experiment records: implemented.
- Canonical input recording validation and PCSX2 state context: implemented.
- Manager-side runtime bridge contract and cooperative external hook:
  implemented; in-game instrumentation: unimplemented.
- Cooperative frame telemetry and deterministic guest replay: not implemented.
- Renderer/engine replacement: deliberately out of scope, requiring owner
  authorization, licensing review and a separate safety program.
