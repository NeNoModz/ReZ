# ReZ development checkpoint

Restored from pinned source after the previous unpushed workspace was lost. This reconstructed commit supersedes the unavailable f14279c checkpoint; it is not claimed to have the same Git hash or byte-for-byte contents.

Bogdy remains primary. Preserve its decoder, decoded-data cache, optional RT dispatch guard, streaming, shaders, XeSS and pacing defaults. Selected donor change: bounded cache temporary-file collision retry, retaining exact-content concurrent publication validation. Other Kelvaroq scheduling/queue policies are deferred pending measurement.

JavaScript syntax, TOML parsing, branding-normalized core source comparison and whitespace checks are local source checks only. No Windows toolchain/gameplay verification or FPS gain is claimed. Launcher provider/update routing, feature-version gates, local package installation, F10 parity, compilation and package generation require validation before release.

## Windows package preparation

The initial CI stopped at checkout because the reported commit identifier could not be resolved by the runner; no Rust tests ran. Checkout is now explicitly by main. Owned engine executable/package names are normalized to rez. The launcher now uses a violet/blue accent palette while preserving layout. A Windows package workflow is being added; compilation and runtime validation remain pending.

The branch-name checkout retry exposed the actual CI blocker: Git object-format mismatch (runner SHA-1 versus repository SHA-256). Jobs now initialize the repository with SHA-256 before checkout. No compilation or runtime test has run yet. Aurora's edition toggle was found to assert add-on ownership rather than detect it and was not imported.

## Owned-content declaration

REZ_OWNED_ADDONS=1 declares Aurora's two Ultimate Edition durable products owned; 0 disables that declaration. Existing REZ_OWNED explicit IDs remain supported. The launcher persists this choice, defaults Off, and passes it to Prepare and Play. This is a user declaration, not account/purchase verification. The baseline manifest now records this one intentional store-module change; 537 other protected files remain unchanged after branding normalization. Rust regression tests are added, pending execution.

## Windows CI linking repair

Windows source baseline and focused cache tests passed after the explicit UTF-8 correction. Workspace tests then failed at native linkage: Rust expected rez-prefixed D3D12 allocator/SEH symbols but owned shim exports retained bogdy prefixes. Both owned native shim files now match Rust declarations; allocator logic and third-party source remain unchanged. Launcher CI reported 263 passed, three failed and nine ignored; those contracts are being repaired before package verification. No runnable ZIP has been produced yet.

Startup audit also found launcher transport variables sharing the engine cleanup prefix after rebranding. ENV_AMD now preserves validated-later launcher transport inputs; engine-switches includes REZ_OWNED_ADDONS. A temporary-directory PowerShell regression checks frame-generator transport, F10 options, dependency policy and owned-content On/Off before packaging. The three launcher failures are corrected without dropping their negative validations.

## English-only interface

Launcher, F9/F10 and core messages now select English, including legacy es/automatic saved choices. Launcher language selectors and the F10 language row are removed. Package entry points are PLAY.cmd and PREPARE.cmd; package instructions, prompts and PREPARE errors are English. Original third-party notices and dormant compatibility translation data remain unchanged. JavaScript syntax and HTML translation-key coverage passed; Rust/Windows build verification is pending. The precompiled user-data experiment remains on its separate branch and is not included here.

## Launcher startup repair

The portable PowerShell and NVIDIA runtime archive URLs incorrectly inherited the ReZ repository during rebranding, resulting in prerequisite 404s. They now retain pinned upstream archive origins, sizes and hashes. Added origin regression tests. Automatic bundled local-release discovery and installed-version listing are being repaired so direct launcher starts do not depend on a wrapper environment variable. A launcher-only Windows test/build job supplies a replacement executable without rebuilding the engine. Local upstream HEAD verification returned HTTP 403; a fresh live download has not been validated here.

## CPU bookkeeping experiment bundle

Separate experiment/cpu-bundle branch; all four changes default Off and can be isolated through overrides. Includes exact resource membership for large FrameSets, bounded full-key TLS refresh membership, owner-aware overlap index at the existing atomic snapshot publication boundary, and already-ordered helper-flight filtering. No user-data projection port, shader modifications, streaming scheduler changes, frame-generation changes or frame-pacing policy changes.

Five Sol reviewers implemented/cross-reviewed the candidates. Source and differential tests are added; Rust/Windows execution and native-FPS/visual/p99 validation remain pending. The local environment has no Rust toolchain. See CPU_EXPERIMENT.md.
