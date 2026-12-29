# `photocraft-cli mcp` already stops with exit 2 when a root is missing, but its one message covers every case. The plan is to make the message say which root flag is missing (`--automation-read-root`, `--automation-write-root`, or both) while keeping the current wording that tests check for, then extend the existing test.

Run `b0e7b10b-23a8-4343-a16d-e2dc6b5175bc` · workflow `adw_plan`

## Request

Add a clear error message when MCP is invoked without --automation-read-root.

## Steps

1. In apps/photocraft-cli/src/args.rs, change `ServerOptionError::McpNeedsRoots` and `ServerOptionError::HeadlessNeedsRoots` so each carries a `missing: &'static str`. Start each `#[error]` message with the missing part, for example "`mcp` is missing --automation-read-root DIR: it needs folders to keep to: give both --automation-read-root DIR and --automation-write-root DIR, or --bridge PORT …" and "a headless session is missing --automation-read-root DIR: …". Keep the substring "give both --automation-read-root DIR and --automation-write-root DIR" in both messages. Keep "--bridge PORT" only in the `McpNeedsRoots` text. Update the `into_clap` match arms for the new variant shapes; both stay `ErrorKind::MissingRequiredArgument`.
2. In `check_roots` in the same file, take a constructor `fn(&'static str) -> ServerOptionError` instead of a ready-made error. Work out the missing text from `roots.automation_read_root.is_empty()` and `roots.automation_write_root.is_none()`: "--automation-read-root DIR", "--automation-write-root DIR", or "--automation-read-root DIR and --automation-write-root DIR". Update its two callers in `parse`: the headless branch passes `ServerOptionError::HeadlessNeedsRoots` and the no-bridge branch passes `ServerOptionError::McpNeedsRoots`. Leave the bridge paths unchanged: the `BridgeRoots` error and the read-root/bridge conflict when PHOTOCRAFT_CONTROL_PORT is set.
3. In apps/photocraft-cli/tests/it/cli.rs, extend `mcp_refuses_to_start_without_both_roots`. Pair each refused argument list with the flag it should name as missing, and check that stderr says "missing --automation-read-root" for `mcp --automation-write-root <root>` and `mcp --headless --automation-write-root <root>`. Check that it says "missing --automation-write-root" (and not "missing --automation-read-root") when only the read root is given. Check that it names both flags as missing for `mcp`, `mcp --headless` and `mcp --when-closed headless`. Keep the existing checks for exit 2, empty stdout, the "give both" text and "--bridge PORT".

## Files

- apps/photocraft-cli/src/args.rs
- apps/photocraft-cli/tests/it/cli.rs

## Acceptance

- `photocraft-cli mcp --automation-write-root <dir>` exits with status 2, writes nothing to stdout, and stderr says `--automation-read-root DIR` is missing, along with the "give both --automation-read-root DIR and --automation-write-root DIR" and "--bridge PORT" hints.
- `photocraft-cli mcp --headless --automation-write-root <dir>` exits with status 2, and stderr says `--automation-read-root DIR` is missing, with no "--bridge PORT" text.
- `mcp` with only `--automation-read-root` names only `--automation-write-root DIR` as missing. `mcp` with neither root, with or without `--headless`, names both flags as missing.
- `mcp`, and `mcp --headless`, with both roots still start and answer `command_list`. `mcp --bridge <port>` with root flags still gives the existing `BridgeRoots` conflict error.
- The `just check` gate passes, including the updated `mcp_refuses_to_start_without_both_roots`.
