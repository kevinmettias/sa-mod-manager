# XVPE boundary migration decision

Status: **in progress, private phase**. This file records the decision and its
history. Gates, phases, steps, tests and current blockers are kept once, in
`docs/plans/xvpe-migration-plan.md`. Until 2026-12-10 this file repeated them,
and the copies drifted (two pin SHAs, a host location still marked "needs
approval" after it was approved).

## Boundary

- **XVPE owns generic infrastructure and the product host.** That includes CLI,
  UI, orchestration, package management, the transaction engine, content
  identity, experiment/research infrastructure, storefront/provider mechanisms,
  the semantic-transformation framework, the runtime bridge, deployment engines,
  document reading, importers of other tools' state, and the adapter package
  schema the host loads (MM-D19).
- **This repository retains only game, engine, developer and publisher logic**:
  - GTA and Saints Row adapters, and engine or developer crates where two games
    share logic;
  - save locations, format semantics, and install, placement and load-order
    data;
  - version detection, bootstrap/ModLoader/CLEO conventions, and ecosystem
    manifest readers;
  - compatibility catalogs, and game-specific tests/fixtures.
- **Game logic is split further, one repository per game** (owner,
  2026-12-12), with shared repositories for what a developer's games or one
  engine share. This repository holds every adapter until that split (the
  plan's MM-D18 and Phase 6).

This is a repository split, not a four-crate rename. The product host is an
XVPE application; this repository becomes a source of adapter packages. Since
2026-12-12 the host loads adapters as versioned packages rather than linking
them (MM-D19, MM-D20 in the XVPE program README), so no XVPE build needs this
repository, and an adapter needs no XVPE source.
See `docs/plans/xvpe-boundary-inventory.md` for the module classification.

## Decision history

- **2026-12-08** (`b7fbc1a`): the project-local `xvpe-*` crates were renamed
  `sa-mod-manager-*`, because they meant something different from canonical XVPE
  (`docs/plans/xvpe-integration.md`).
- **2026-12-08:** the owner approved the repository split: XVPE owns generic
  infrastructure and the host; this repository keeps adapters. Licensing
  metadata was removed for the private phase, and licensing/attribution is
  deferred until a public release.
- **2026-12-10:** the owner approved starting both repositories in parallel,
  with XVPE owning the adapter contract and the host at
  `crates/apps/xvpe-mod-manager` (`docs/plans/xvpe-parallel-bootstrap.md`).
- **2026-12-10, design pass:** design decisions MM-D1 to MM-D13.
  - MM-D1 to MM-D11 are in the XVPE program README
    (`f:/repos/xvpe/docs/plans/programs/mod-manager-adapter/README.md`): the
    composition root, contract v0.1, contract growth families, the six layers,
    document reading, importers of other tools' state, target neutrality and the
    process surface.
  - MM-D12 (a usable product at every step) and MM-D13 (what downgrade means)
    are in the plan.
  - The pin moved from the v0 contract commit to the v0.1 commit, once that
    lands.
  - The plan was checked against the owner's own conversation turns; the
    owner-intent section of the plan lists what that check applied.
- **2026-12-12:** the owner kept game- and engine-specific logic out of XVPE,
  "since this can expand unboundedly". Ideally SR2, SR3, GTA IV, GTA SA, GTA V
  and later games each get their own repository, with shared repositories for
  Rockstar's games or one engine. XVPE holds what the platform uses and
  infrastructure the adapter repositories share. Applied as MM-D14 to MM-D17
  (XVPE program README) and MM-D18 (the plan).
- **2026-12-12:** the owner asked for adapters to be plugins, updated only for
  a major API change, with backward compatibility even then. Applied as MM-D19
  (versioned packages the host loads, data first, code only as a sandboxed
  module) and MM-D20 (minor releases only add; the previous major keeps
  loading). The composition root is withdrawn.
