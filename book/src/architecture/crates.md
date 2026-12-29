# Crates and dependency layers

The layer numbers below describe allowed dependency direction, not runtime privilege. A crate may depend only on lower layers. Standalone crates remain independent of other workspace crates.

| Layer | Crates | Responsibility |
|---|---|---|
| L0 | `geom`, `color`, `raster` | Geometry, color/blend math, pixel formats, and copy-on-write tiles (ICC processing is `craft-cms`, from craft-libs) |
| L0 standalone | `ipp`, `raw` | IPP client for CUPS printing and the camera-raw develop pipeline; no workspace dependencies |
| L1 | `doc` | Pure-data documents, layers, masks, effects, adjustments, text, vectors, and smart objects |
| L2 | `ops`, `paint`, `algo`, `text`, `vector` | History operations, painting, imaging algorithms, type, paths, and shapes |
| L3 | `compose`, `gpu`, `format` | CPU composition, wgpu composition, and `.pcraft` persistence |
| L4 | `io`, `plugins` | Import/export between the document model and external formats; sandboxed WebAssembly filter plug-ins |
| L5 | `engine-core`, `engine-paint`, `engine-vector`, `engine` | Engine crates, one chain per leaf crate from `engine-core` to the top crate `engine`: `Session`, command registry, validation, history integration, and inspection |
| L6 | `ui-egui`, `automation` | egui shell, headless automation, MCP, and the live bridge |
| Test support | `testkit`, `oil-round-proof` | Shared test helpers |

Workspace applications are:

| Application | Path | Purpose |
|---|---|---|
| PhotoCraft desktop | `apps/photocraft` | eframe/wgpu application and loopback control server |
| PhotoCraft CLI | `apps/photocraft-cli` | Convert, inspect, run, batch, JSON-lines serve, and MCP |
| PhotoCraft web | `apps/photocraft-web` | The UI and engine compiled for WebAssembly |
| PhotoCraft web boot | `apps/photocraft-web-boot` | Starts PhotoCraft in the browser from compressed parts of its WebAssembly |

New crates must be registered in `xtask/src/layers.rs`. Nothing below `ui-egui` may depend on egui, eframe, winit, or rfd. The standalone crates have additional independence requirements documented in [`AGENTS.md`](https://github.com/storytold/photocraft/blob/main/AGENTS.md).
