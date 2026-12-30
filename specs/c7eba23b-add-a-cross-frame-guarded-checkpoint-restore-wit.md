# Add a cross-frame guarded Checkpoint restore with selective journal cleanup in engine-core, roll back Variables dialog Apply steps on Cancel in ui-egui so linear redo states survive without clobbering interleaved changes, and update the existing Cancel integration test.

Run `c7eba23b-ab6d-40d4-bc4b-2976193c5da4` · workflow `adw_plan_build_test_2x`

## Request

Ticket #8: Variables dialog: Apply then Cancel loses redo states in linear history

With linear history enabled, clicking Apply in the Variables dialog discards any redo states, and Cancel cannot restore them.

Steps to reproduce:
1. Make two edits, then Undo once so one redo state remains.
2. Open Image > Variables > Data Sets..., select a set, click Apply.
3. Click Cancel.

Expected:
- Cancel leaves the document and its history exactly as they were when the dialog opened, including the redo states.

Verified on this checkout:
- `History::record` (`crates/ops/src/lib.rs:371`) discards redo states when recording in linear history.
- `Session::rollback` (`crates/engine-core/src/session/history.rs:295`) takes back the recorded state, but has nothing to restore discarded redo states from.
- Variables UI lives at `crates/ui-egui/src/panels/variables_ui.rs`. (Note: upstream PR #34794 is NOT merged here, so verify whether Cancel rolls back Apply on this checkout as part of the plan.)

Important design constraint:
- `crates/ui-egui/src/dialogs/rasterize_prompt.rs` uses `photocraft_engine::analysis_cmds::Checkpoint` inside a single command.
- In the Variables dialog, state is held across frames while automation can run other commands — so restoring redo states MUST NOT discard snapshots, saves, or journal entries created in between.
- Leave `crates/ui-egui/src/dialogs/find_replace_ui.rs` out of scope (note it only if relevant).

Include focused unit tests proving redo states survive Apply → Cancel without clobbering interleaved changes.

## Steps

1. Extend Checkpoint in crates/engine-core/src/cmd/analysis_cmds.rs (lines 190-263) to record doc: photocraft_doc::DocId, opening: crate::Opening, saved_revision: u64, and saved_path: Option<String> in Checkpoint::of while leaving single-command Checkpoint::restore unchanged.
2. Add Checkpoint::matches_state(&self, s: &Session, expected_history_gen: u64, expected_revision: u64) -> bool and Checkpoint::restore_if_unchanged(self, s: &mut Session, expected_history_gen: u64, expected_revision: u64, journal_entries: &[(usize, String)]) -> Result<bool> in crates/engine-core/src/cmd/analysis_cmds.rs: return Ok(false) without mutating anything if s.job_locks(self.doc), if the target document/opening is gone, or if st.history.generation() != expected_history_gen || st.revision != expected_revision. When unchanged: restore self.before through st.keep_file_identity(&mut restored); copy live History settings (max_states, max_bytes, non_linear) onto saved history, call reserve_ids_from(&st.history) and keep_watch_from(&st.history), restore SavedHistory, and call st.trim_history() if max_states/max_bytes changed; restore layer target/anchor/channel_view/coalesce/samplers/symmetry/provisional_names; bump revision (and view_revision/pixel_revision per step_damage); restore saved_revision = st.revision only when !saved_since && self.was_clean (where saved_since = st.saved_revision != self.saved_revision || st.path != self.saved_path); sync active-layer/mask-overlay/tool-mask state when self.doc is active; leave st.snapshots and save metadata (path, saved_channels, file_in_question, before.saved, save_snapshot) untouched; and remove only the supplied journal_entries from s.journal in descending index order (verifying s.journal.get(at) matches the recorded command id) while calling s.journal_entry_removed(at) (crates/engine-core/src/jobs.rs:1912) for each removed entry so interleaved journal entries stay intact and action-recording marks shift cleanly.
3. Add pub(crate) variables_rollback: Option<panels::variables_ui::AppliedRollback> to PhotocraftApp in crates/ui-egui/src/lib.rs (around line 496, beside data_set_preview) and initialize it to None in crates/ui-egui/src/app.rs (around line 103), because DialogStack drops VariablesDialog on Cancel and returns DialogResult::Cancel with no payload.
4. In crates/ui-egui/src/panels/variables_ui.rs (lines 547-609): define pub(crate) struct AppliedRollback { checkpoint, history_generation, revision, journal_entries: Vec<(usize, String)> }; clear app.variables_rollback when menu() opens a new VariablesDialog; in take(), before running save(app, &state, Some(index)), capture journal_start = app.session.journal.len(), capture Checkpoint::of(&app.session) when app.variables_rollback is None or check contiguity via matches_state when already present, and after save() (on both Ok and Err, since failed image.applyDataSet on locked text or missing file still records a history step and image.variables.define may have succeeded) collect the newly appended (index, command_id) pairs in journal_start..app.session.journal.len() and record or advance (history_generation, revision, journal_entries) only when contiguous and history/revision moved; handle app.framework.dialogs.take::<VariablesDialog>() by clearing app.variables_rollback on DialogResult::Ok, restoring via restore_if_unchanged(&mut app.session, applied.history_generation, applied.revision, &applied.journal_entries) on DialogResult::Cancel (and any non-Ok close) with a status message via tl!(...) when Ok(false) indicates interleaved edits blocked rollback, and clearing stale app.variables_rollback whenever no VariablesDialog is open. Leave History::rollback, Session::rollback, and crates/ui-egui/src/dialogs/find_replace_ui.rs unchanged (find_replace_ui.rs is out of scope, and Variables Apply can record two commands or repeated Apply steps across frames).
5. Update failed_apply_can_be_corrected_without_retries_or_cancel_rollback in crates/ui-egui/tests/it/variables_data_sets.rs (lines 208-234), which currently asserts the pre-fix behavior where Cancel keeps the applied blue pixel until Undo: verify that after correcting the missing-file path and clicking Apply the pixel becomes blue while the dialog stays open, and that Cancel then rolls back both the failed and corrected Apply steps so the pixel returns to white and history matches the pre-Apply state without requiring Undo (updating the test name/doc comment to match).
6. Add headless engine-core unit tests in crates/engine-core/src/cmd/analysis_cmds/checkpoint_restore_tests.rs (registered in crates/engine-core/src/cmd/analysis_cmds.rs around line 2096) proving restore_if_unchanged: restores linear redo states; preserves interleaved history.newSnapshot entries; preserves interleaved Session::saved_to file identity/path/dirty state; removes only the cancelled Apply's own journal entries via journal_entry_removed while keeping interleaved journal entries intact; records an action (actions.record -> Apply -> interleaved history.newSnapshot -> Cancel -> actions.stop) and proves only the interleaved step remains in the recorded action; preserves live History options; targets the original DocId/Opening when another document is active; and refuses without clobbering history or journal when an interleaved edit/undo/redo/visibility change occurs.
7. Add UI dialog unit tests in crates/ui-egui/src/panels/variables_ui/cancel_redo_tests.rs (registered in crates/ui-egui/src/panels/variables_ui.rs around line 612) covering: (1) linear history two edits -> Undo -> open Variables Data Sets -> Apply -> Cancel restores document and redo states and drops Apply's own journal entry; (2) edit + Apply and multiple Apply clicks -> Cancel restores pre-Apply document and redo states; (3) Apply -> OK keeps applied changes and clears rollback; (4) interleaved history.newSnapshot, Session::saved_to, and journal entries between Apply and Cancel survive while redo states are restored and cancelled Apply journal entries are removed; (5) interleaved document edit before Apply is kept on Cancel, and interleaved edit after Apply prevents clobbering on Cancel.
8. Preserve all photocraft invariants: keep #![forbid(unsafe_code)] with zero unsafe code, leave craft-libs pins and licenses untouched, keep file access inside automation read/write roots via existing image.variables.define and image.applyDataSet commands, keep Checkpoint::restore_if_unchanged headless in engine-core, and verify with cargo test -p photocraft-engine-core, cargo test -p photocraft-ui-egui, cargo clippy -p photocraft-engine-core -p photocraft-ui-egui --all-targets -- -D warnings, cargo xtask layers, cargo xtask panel-commands, and cargo xtask wasm.

## Files

- crates/engine-core/src/cmd/analysis_cmds.rs
- crates/engine-core/src/cmd/analysis_cmds/checkpoint_restore_tests.rs
- crates/ui-egui/src/lib.rs
- crates/ui-egui/src/app.rs
- crates/ui-egui/src/panels/variables_ui.rs
- crates/ui-egui/src/panels/variables_ui/cancel_redo_tests.rs
- crates/ui-egui/tests/it/variables_data_sets.rs

## Acceptance

- Verified checkout baseline: variables_ui::take currently ignores DialogResult::Cancel (upstream PR #34794 is absent); after this change, with linear history enabled, two edits -> Undo -> open Image > Variables > Data Sets... -> Apply -> Cancel leaves the document, layer visibility/text/pixels, variables.active, history entries, and redo states identical to before Apply, and Redo restores the undone edit.
- Editing definitions/data sets and clicking Apply (recording Edit Variables + Apply Data Set) or clicking Apply multiple times (including after a failed missing-file Apply) and then clicking Cancel restores the pre-Apply document and linear redo states; clicking Apply then OK keeps the applied data set and clears the pending rollback.
- Interleaved history.newSnapshot calls between Apply and Cancel keep the new snapshot in DocState::snapshots and its entry in Session::journal while Cancel removes only the cancelled Apply's own image.variables.define/image.applyDataSet journal entries via Session::journal_entry_removed; recording an action across Apply -> interleaved command -> Cancel -> actions.stop leaves only the interleaved step in the recorded action.
- Interleaved saves (Session::saved_to / file.saveAs) between Apply and Cancel preserve the saved path, renamed doc.name, cleared file_encoding.source_images, and save journal entry, and leave the restored pre-Apply document marked dirty relative to the saved file while still restoring redo states.
- Interleaved document edits before the first Apply are preserved when Apply -> Cancel runs; interleaved document edits or history mutations after Apply cause Cancel to leave the interleaved edits and journal untouched and report a status message instead of clobbering them.
- Switching active documents or closing the target document while VariablesDialog is open never rolls back another document.
- The updated integration test in crates/ui-egui/tests/it/variables_data_sets.rs verifies that correcting a failed Apply applies blue pixels and that Cancel rolls back to white; existing Checkpoint::restore callers, History::rollback/Session::rollback tests, and out-of-scope find_replace_ui.rs remain unchanged; cargo test -p photocraft-engine-core, cargo test -p photocraft-ui-egui, clippy, cargo xtask layers, cargo xtask panel-commands, and cargo xtask wasm pass with unsafe forbidden and headless parity preserved.
