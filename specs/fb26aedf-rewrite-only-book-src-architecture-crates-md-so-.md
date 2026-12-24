# Rewrite only book/src/architecture/crates.md so its layer and application tables list the real members under crates/* and apps/* in Cargo.toml, at the classes given by the TABLE in xtask/src/layers.rs. Remove crates that have moved to craft-libs.

Run `fb26aedf-d707-4365-a7d5-8799beeedbdd` · workflow `adw_plan`

## Request

Fix the outdated crate list in book/src/architecture/crates.md to match Cargo.toml and xtask/src/layers.rs.

## Steps

1. In the layer table of book/src/architecture/crates.md, change the 'L0 standalone' row from `psd`, `codecs`, `affinity` to `ipp`, `raw`. Responsibility: a dependency-free IPP client for CUPS printing, and the camera-raw develop pipeline over craft-raw (descriptions from crates/ipp/Cargo.toml and crates/raw/Cargo.toml). State that PSD/PSB, image codecs and Affinity parsing are external craft-libs crates: `craft-psd`, `craft-image-codecs` (used under the name `photocraft-codecs`) and `craft-affinity`. Keep the L0 row as `geom`, `color`, `raster`, with its existing craft-cms note.
2. Change the L4 row to `io`, `plugins`. Add sandboxed WebAssembly filter plug-ins (a wasmi host) to the responsibility text, using crates/plugins/Cargo.toml.
3. Change the L5 row to `engine-core`, `engine-paint`, `engine-vector`, `engine`. Say that the engine is split into one chain per leaf crate, engine-core → engine-paint/engine-vector → engine, which matches INTRA_LAYER_ORDER in layers.rs.
4. Change the 'Test support' row to `testkit`, `oil-round-proof`. The second is the exhaustive rounding-proof test crate; both are Class::Testkit in layers.rs.
5. Leave the L1, L2, L3 and L6 rows unchanged; they already match TABLE and crates/*. Optionally add a sentence that geom → color → raster and compose → gpu are the only allowed dependencies inside one layer apart from the engine chain, per INTRA_LAYER_ORDER.
6. Add a row to the applications table: `PhotoCraft web boot`, path `apps/photocraft-web-boot`, purpose 'Starts PhotoCraft in the browser from compressed parts of its WebAssembly' (from its Cargo.toml).
7. Fix the closing paragraph. Replace the sentence about `psd` and `codecs` independence with one saying the standalone crates `ipp` and `raw` may depend on no workspace crate (STANDALONE_EXCEPTIONS is empty). Bring the UI rule in line with UI_CRATES and UI_FEATURES: below L6, no egui, eframe, winit, egui_kittest, craft-ui, rfd or bevy*, and no `craft` facade UI features (`ui`, `ui-*`, `screen-testing`, `keymap-egui`). Keep the note about registering new crates in xtask/src/layers.rs.
8. Change nothing in xtask/src/layers.rs or Cargo.toml. layers.rs also has entries with no crate directory: codecs, affinity, adobe-assets, tools, viewport, ml and platform. Leave them out of the book page because they are not workspace members. Cleaning them out of TABLE is a separate change, since tests such as standalone_crates_have_no_workspace_deps and ui_crates_below_l6_flagged use them.

## Files

- book/src/architecture/crates.md

## Acceptance

- Every directory under crates/ (algo, automation, color, compose, doc, engine, engine-core, engine-paint, engine-vector, format, geom, gpu, io, ipp, oil-round-proof, ops, paint, plugins, raster, raw, testkit, text, ui-egui, vector) appears exactly once in the layer table, at the class TABLE in xtask/src/layers.rs gives it.
- No crate is listed as a workspace member if it has no crates/<name> directory: no `psd`, `codecs`, `affinity`, `adobe-assets`, `tools`, `viewport`, `ml` or `platform`.
- The applications table lists all four apps/* members: photocraft, photocraft-cli, photocraft-web and photocraft-web-boot.
- The closing paragraph names `ipp` and `raw` as the standalone crates and no longer refers to `psd`/`codecs` crates in the workspace.
- Only book/src/architecture/crates.md changes, and the SUMMARY.md link and the overview.md link to crates.md still resolve.
- `just check` passes; the gate runs it after the build.
