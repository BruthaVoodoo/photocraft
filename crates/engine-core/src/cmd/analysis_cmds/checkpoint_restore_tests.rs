use super::*;

/// A linear-history document with a visibility variable, two data sets, two recorded edits, and
/// one Undo so one redo state ("Second") remains.
fn linear_session_with_redo() -> (Session, LayerId) {
    let mut s = crate::session();
    s.execute("file.new", json!({"width": 8, "height": 8, "background": "white"})).unwrap();
    let badge = LayerId(s.execute("layer.new.layer", json!({"name": "Badge"})).unwrap()["layer"].as_u64().unwrap());
    s.execute(
        "image.variables.define",
        json!({
            "defs": [{"name": "show", "layer": badge.0, "type": "visibility"}],
            "dataSets": [
                {"name": "Hidden", "values": [{"variable": "show", "kind": "visibility", "value": false}]},
                {"name": "Shown", "values": [{"variable": "show", "kind": "visibility", "value": true}]},
            ],
        }),
    )
    .unwrap();
    s.edit("First", |doc, _| {
        doc.layer_mut(badge).unwrap().opacity = 0.75;
        Ok(())
    })
    .unwrap();
    s.edit("Second", |doc, _| {
        doc.layer_mut(badge).unwrap().opacity = 0.25;
        Ok(())
    })
    .unwrap();
    assert!(s.undo());
    let st = s.active().unwrap();
    assert!(!st.history.non_linear);
    assert!(st.history.can_redo());
    assert_eq!(st.doc.layer(badge).unwrap().opacity, 0.75);
    (s, badge)
}

fn apply_set(s: &mut Session, index: usize) -> Vec<(usize, String)> {
    let start = s.journal.len();
    s.execute("image.applyDataSet", json!({"index": index})).unwrap();
    s.journal[start..].iter().enumerate().map(|(offset, (id, _))| (start + offset, id.clone())).collect()
}

#[test]
fn restore_if_unchanged_restores_linear_redo_states() {
    let (mut s, badge) = linear_session_with_redo();
    let before_entries = s.active().unwrap().history.entries();
    let before_past = s.active().unwrap().history.past_len();
    let checkpoint = Checkpoint::of(&s).unwrap();

    let journal_entries = apply_set(&mut s, 0);
    let st = s.active().unwrap();
    assert!(!st.doc.layer(badge).unwrap().visible);
    assert!(!st.history.can_redo(), "linear record discarded redo");
    let (history_gen, rev) = (st.history.generation(), st.revision);

    assert!(checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
    let st = s.active().unwrap();
    assert!(st.doc.layer(badge).unwrap().visible);
    assert_eq!(st.doc.variables.active, None);
    assert_eq!(st.history.entries(), before_entries);
    assert_eq!(st.history.past_len(), before_past);
    assert!(st.history.can_redo());

    assert!(s.redo());
    assert_eq!(s.active().unwrap().doc.layer(badge).unwrap().opacity, 0.25);
}

#[test]
fn restore_if_unchanged_preserves_interleaved_snapshots_and_journal_entries() {
    let (mut s, badge) = linear_session_with_redo();
    let checkpoint = Checkpoint::of(&s).unwrap();
    let journal_before: Vec<String> = s.journal.iter().map(|(id, _)| id.clone()).collect();

    let journal_entries = apply_set(&mut s, 0);
    let (history_gen, rev) = {
        let st = s.active().unwrap();
        (st.history.generation(), st.revision)
    };
    let snap = s.execute("history.newSnapshot", json!({"name": "Mid-Apply"})).unwrap();
    let snap_id = snap["snapshot"].as_u64().unwrap();

    assert!(checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
    let st = s.active().unwrap();
    assert!(st.doc.layer(badge).unwrap().visible);
    assert!(st.history.can_redo());
    assert!(st.snapshots().iter().any(|item| item.id == snap_id && item.name == "Mid-Apply"));

    let mut expected_journal = journal_before;
    expected_journal.push("history.newSnapshot".into());
    let journal_after: Vec<String> = s.journal.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(journal_after, expected_journal);
}

#[test]
fn restore_if_unchanged_preserves_interleaved_save_identity_and_marks_dirty() {
    let (mut s, badge) = linear_session_with_redo();
    s.saved_to("/tmp/original.pcraft".into());
    assert!(!s.active().unwrap().is_dirty());
    let checkpoint = Checkpoint::of(&s).unwrap();

    let journal_entries = apply_set(&mut s, 0);
    let (history_gen, rev) = {
        let st = s.active().unwrap();
        (st.history.generation(), st.revision)
    };
    // Simulate a save that writes the applied document to a new path and clears source_images.
    Arc::make_mut(s.active_mut().unwrap().doc_mut()).file_encoding.source_images = Some(3);
    s.saved_to("/tmp/renamed.pcraft".into());
    assert!(!s.active().unwrap().is_dirty());
    assert_eq!(s.active().unwrap().doc.file_encoding.source_images, None);

    assert!(checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
    let st = s.active().unwrap();
    assert!(st.doc.layer(badge).unwrap().visible);
    assert!(st.history.can_redo());
    assert_eq!(st.path.as_deref(), Some("/tmp/renamed.pcraft"));
    assert_eq!(st.doc.name, "renamed.pcraft");
    assert_eq!(st.doc.file_encoding.source_images, None);
    assert!(st.is_dirty(), "restoring pre-Apply state after saving Applied state must mark document dirty");
}

#[test]
fn restore_if_unchanged_shifts_action_recording_marks_for_interleaved_steps() {
    let (mut s, _) = linear_session_with_redo();
    s.execute("actions.record", json!({"name": "Keep Interleaved"})).unwrap();
    let checkpoint = Checkpoint::of(&s).unwrap();

    let journal_entries = apply_set(&mut s, 0);
    let (history_gen, rev) = {
        let st = s.active().unwrap();
        (st.history.generation(), st.revision)
    };
    s.execute("history.newSnapshot", json!({"name": "Kept"})).unwrap();

    assert!(checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
    s.execute("actions.stop", json!({})).unwrap();

    let action = s.execute("actions.get", json!({"action": "Keep Interleaved"})).unwrap();
    let ids: Vec<&str> = action["steps"].as_array().unwrap().iter().map(|step| step[0].as_str().unwrap()).collect();
    assert_eq!(ids, ["history.newSnapshot"]);
}

#[test]
fn restore_if_unchanged_preserves_live_history_options_and_trims() {
    let (mut s, _) = linear_session_with_redo();
    let checkpoint = Checkpoint::of(&s).unwrap();

    let journal_entries = apply_set(&mut s, 0);
    let (history_gen, rev) = {
        let st = s.active_mut().unwrap();
        st.history.max_states = 2;
        st.history.max_bytes = 1;
        st.history.non_linear = true;
        (st.history.generation(), st.revision)
    };

    assert!(checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
    let st = s.active().unwrap();
    assert_eq!(st.history.max_states, 2);
    assert_eq!(st.history.max_bytes, 1);
    assert!(st.history.non_linear);
    assert!(st.history.can_redo());
}

#[test]
fn restore_if_unchanged_targets_original_document_when_another_is_active_or_closed() {
    let (mut s, badge) = linear_session_with_redo();
    let doc_a = s.active().unwrap().doc.id;
    let checkpoint = Checkpoint::of(&s).unwrap();

    let journal_entries = apply_set(&mut s, 0);
    let (history_gen, rev) = {
        let st = s.active().unwrap();
        (st.history.generation(), st.revision)
    };

    // Open a second document and make it active; Doc A must still be restored without touching Doc B.
    s.execute("file.new", json!({"width": 4, "height": 4, "background": "black"})).unwrap();
    let doc_b = s.active().unwrap().doc.id;
    let doc_b_rev = s.active().unwrap().revision;
    assert_ne!(doc_a, doc_b);

    assert!(checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
    assert_eq!(s.active().unwrap().doc.id, doc_b);
    assert_eq!(s.active().unwrap().revision, doc_b_rev);
    let st_a = s.tracked(doc_a).unwrap();
    assert!(st_a.doc.layer(badge).unwrap().visible);
    assert!(st_a.history.can_redo());

    // Closing the target document makes restore_if_unchanged refuse without mutating Doc B.
    s.set_active(0);
    let checkpoint2 = Checkpoint::of(&s).unwrap();
    let journal_entries2 = apply_set(&mut s, 0);
    let (gen2, rev2) = {
        let st = s.active().unwrap();
        (st.history.generation(), st.revision)
    };
    s.execute("file.close", json!({"force": true})).unwrap();
    assert_eq!(s.active().unwrap().doc.id, doc_b);
    let rev_before = s.active().unwrap().revision;
    assert!(!checkpoint2.restore_if_unchanged(&mut s, gen2, rev2, &journal_entries2).unwrap());
    assert_eq!(s.active().unwrap().revision, rev_before);
}

#[test]
fn restore_if_unchanged_refuses_when_interleaved_edit_undo_redo_or_visibility_occurs() {
    // 1. Interleaved edit
    {
        let (mut s, badge) = linear_session_with_redo();
        let checkpoint = Checkpoint::of(&s).unwrap();
        let journal_entries = apply_set(&mut s, 0);
        let (history_gen, rev) = (s.active().unwrap().history.generation(), s.active().unwrap().revision);
        s.edit("Interleaved", |doc, _| {
            doc.layer_mut(badge).unwrap().opacity = 0.5;
            Ok(())
        })
        .unwrap();
        let journal_before = s.journal.clone();
        let entries_before = s.active().unwrap().history.entries();
        assert!(!checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
        assert_eq!(s.active().unwrap().doc.layer(badge).unwrap().opacity, 0.5);
        assert_eq!(s.active().unwrap().history.entries(), entries_before);
        assert_eq!(s.journal, journal_before);
    }

    // 2. Interleaved Undo
    {
        let (mut s, badge) = linear_session_with_redo();
        let checkpoint = Checkpoint::of(&s).unwrap();
        let journal_entries = apply_set(&mut s, 0);
        let (history_gen, rev) = (s.active().unwrap().history.generation(), s.active().unwrap().revision);
        assert!(s.undo());
        let journal_before = s.journal.clone();
        assert!(!checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
        assert!(s.active().unwrap().doc.layer(badge).unwrap().visible);
        assert_eq!(s.journal, journal_before);
    }

    // 3. Interleaved Undo + Redo
    {
        let (mut s, _) = linear_session_with_redo();
        let checkpoint = Checkpoint::of(&s).unwrap();
        let journal_entries = apply_set(&mut s, 0);
        let (history_gen, rev) = (s.active().unwrap().history.generation(), s.active().unwrap().revision);
        assert!(s.undo());
        assert!(s.redo());
        assert!(!checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
    }

    // 4. Interleaved unrecorded visibility change (visibility not undoable still bumps revision)
    {
        let (mut s, badge) = linear_session_with_redo();
        s.execute("history.options", json!({"makeLayerVisibilityChangesUndoable": false})).unwrap();
        let checkpoint = Checkpoint::of(&s).unwrap();
        let journal_entries = apply_set(&mut s, 0);
        let (history_gen, rev) = (s.active().unwrap().history.generation(), s.active().unwrap().revision);
        s.execute("layer.setProps", json!({"layer": badge.0, "visible": true})).unwrap();
        let journal_before = s.journal.clone();
        assert!(!checkpoint.restore_if_unchanged(&mut s, history_gen, rev, &journal_entries).unwrap());
        assert!(s.active().unwrap().doc.layer(badge).unwrap().visible);
        assert_eq!(s.journal, journal_before);
    }
}
