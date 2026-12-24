# Crates and dependency layers

The layer numbers below describe allowed dependency direction, not runtime privilege. A crate may depend only on lower layers. Standalone crates remain independent of all other workspace crates.

| Layer | Crates | Responsibility |
|---|---|---|
| L0 | `geom`, `color`, `raster` | Geometry, color/blend math, pixel formats, and copy-on-write tiles (ICC processing is `craft-cms`, from craft-libs) |
| L0 standalone | `ipp`, `raw` | A dependency-free IPP client for CUPS printing, and the camera-raw develop pipeline over craft-raw. PSD/PSB, flat raster codecs, and Affinity parsing are external craft-libs crates: `craft-psd`, `craft-image-codecs` (used under the name `photocraft-codecs`), and `craft-affinity` |
| L1 | `doc` | Pure-data documents, layers, masks, effects, adjustments, text, vectors, and smart objects |
| L2 | `ops`, `paint`, `algo`, `text`, `vector` | History operations, painting, imaging algorithms, type, paths, and shapes |
| L3 | `compose`, `gpu`, `format` | CPU composition, wgpu composition, and `.pcraft` persistence |
| L4 | `io`, `plugins` | Import/export between the document model and external formats, and sandboxed WebAssembly filter plug-ins (a wasmi host) |
| L5 | `engine-core`, `engine-paint`, `engine-vector`, `engine` | The engine is one chain per leaf crate: `engine-core` → `engine-paint`/`engine-vector` → `engine`, ending in `Session`, command registry, validation, history integration, and inspection |
| L6 | `ui-egui`, `automation` | egui shell, headless automation, MCP, and the live bridge |
| Test support | `testkit`, `oil-round-proof` | Shared test helpers, and the exhaustive rounding-proof test crate |

Inside a layer, dependencies are allowed only along the chains `geom` → `color` → `raster`, `compose` → `gpu`, and the engine chain above.

Workspace applications are:

| Application | Path | Purpose |
|---|---|---|
| PhotoCraft desktop | `apps/photocraft` | eframe/wgpu application and loopback control server |
| PhotoCraft CLI | `apps/photocraft-cli` | Convert, inspect, run, batch, JSON-lines serve, and MCP |
| PhotoCraft web | `apps/photocraft-web` | The UI and engine compiled for WebAssembly |
| PhotoCraft web boot | `apps/photocraft-web-boot` | Starts PhotoCraft in the browser from compressed parts of its WebAssembly |

New crates must be registered in `xtask/src/layers.rs`. Below L6, no crate may depend on egui, eframe, winit, `egui_kittest`, `craft-ui`, rfd, or `bevy*`, or on the `craft` facade's UI features (`ui`, `ui-*`, `screen-testing`, `keymap-egui`). The standalone crates `ipp` and `raw` may depend on no workspace crate at all.
