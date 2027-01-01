//! Ticket #8: in linear history, clicking Apply in the Variables dialog and then Cancel must
//! restore the pre-Apply document and its discarded linear redo states without clobbering
//! interleaved snapshots, saves, journal entries, or edits.

use super::*;
use crate::{PhotocraftApp, Services};
use photocraft_doc::LayerId;
use photocraft_engine::Session;

fn linear_app_with_redo() -> (Box<PhotocraftApp>, LayerId) {
    let mut app = PhotocraftApp::new(Session::new(), Services::default());
    app.session.prefs.edit(|p| p.interface.language = "en".into());
    app.run("file.new", json!({"width": 8, "height": 8, "background": "white"})).unwrap();
    let badge = LayerId(app.run("layer.new.layer", json!({"name": "Badge"})).unwrap()["layer"].as_u64().unwrap());
    app.run(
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
    app.session
        .edit("First", |doc, _| {
            doc.layer_mut(badge).unwrap().opacity = 0.75;
            Ok(())
        })
        .unwrap();
    app.session
        .edit("Second", |doc, _| {
            doc.layer_mut(badge).unwrap().opacity = 0.25;
            Ok(())
        })
        .unwrap();
    assert!(app.session.undo());
    app.sync_views();
    let st = app.session.active().unwrap();
    assert!(!st.history.non_linear);
    assert!(st.history.can_redo());
    assert!(st.doc.layer(badge).unwrap().visible);
    assert_eq!(st.doc.layer(badge).unwrap().opacity, 0.75);
    (app, badge)
}

fn open_data_sets(app: &mut PhotocraftApp) -> DialogId {
    let ctx = app.ctx().clone();
    crate::menus::invoke(app, &ctx, "image.variables.dataSets", json!({})).unwrap();
    app.top_dialog().expect("the Variables dialog is open")
}

fn click_apply(app: &mut PhotocraftApp, index: usize) {
    let dialog = app.framework.dialogs.get_mut::<VariablesDialog>().expect("the Variables dialog is open");
    dialog.state.cur = index;
    dialog.apply = Some(index);
    let ctx = app.ctx().clone();
    take(app, &ctx);
}

#[test]
fn apply_then_cancel_restores_document_redo_states_and_drops_apply_journal() {
    let (mut app, badge) = linear_app_with_redo();
    let history_before = app.session.active().unwrap().history.entries();
    let past_before = app.session.active().unwrap().history.past_len();
    let journal_before: Vec<String> = app.session.journal.iter().map(|(id, _)| id.clone()).collect();

    let dialog = open_data_sets(&mut app);
    click_apply(&mut app, 0);
    assert!(!app.session.active().unwrap().doc.layer(badge).unwrap().visible);
    assert_eq!(app.session.active().unwrap().doc.variables.active, Some(0));
    assert!(!app.session.active().unwrap().history.can_redo(), "linear Apply discarded redo");

    crate::dialogs::testing::cancel(&mut app, dialog).unwrap();
    let st = app.session.active().unwrap();
    assert!(st.doc.layer(badge).unwrap().visible);
    assert_eq!(st.doc.layer(badge).unwrap().opacity, 0.75);
    assert_eq!(st.doc.variables.active, None);
    assert_eq!(st.history.entries(), history_before);
    assert_eq!(st.history.past_len(), past_before);
    assert!(st.history.can_redo());
    assert!(!app.session.variables_rollback_pending());
    let journal_after: Vec<String> = app.session.journal.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(journal_after, journal_before);

    assert!(app.session.redo());
    assert_eq!(app.session.active().unwrap().doc.layer(badge).unwrap().opacity, 0.25);
}

#[test]
fn edit_plus_multiple_apply_clicks_then_cancel_restores_pre_apply_state_and_redo() {
    let (mut app, badge) = linear_app_with_redo();
    let history_before = app.session.active().unwrap().history.entries();
    let vars_before = app.session.active().unwrap().doc.variables.clone();
    let journal_before: Vec<String> = app.session.journal.iter().map(|(id, _)| id.clone()).collect();

    let dialog = open_data_sets(&mut app);
    // Edit data sets inside the dialog so Apply records both "Edit Variables" and "Apply Data Set".
    app.framework
        .dialogs
        .get_mut::<VariablesDialog>()
        .unwrap()
        .state
        .data_sets
        .push(DataSetRow { name: "Third".into(), values: vec![SetValue { variable: "show".into(), kind: "visibility".into(), value: Cell::Flag(false) }] });
    click_apply(&mut app, 2);
    assert!(!app.session.active().unwrap().doc.layer(badge).unwrap().visible);
    assert_eq!(app.session.active().unwrap().doc.variables.data_sets.len(), 3);

    // Apply another data set before cancelling.
    click_apply(&mut app, 1);
    assert!(app.session.active().unwrap().doc.layer(badge).unwrap().visible);
    assert_eq!(app.session.active().unwrap().doc.variables.active, Some(1));

    crate::dialogs::testing::cancel(&mut app, dialog).unwrap();
    let st = app.session.active().unwrap();
    assert!(st.doc.layer(badge).unwrap().visible);
    assert_eq!(st.doc.variables, vars_before);
    assert_eq!(st.history.entries(), history_before);
    assert!(st.history.can_redo());
    let journal_after: Vec<String> = app.session.journal.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(journal_after, journal_before);
}

#[test]
fn apply_then_ok_keeps_applied_changes_and_clears_rollback() {
    let (mut app, badge) = linear_app_with_redo();
    let dialog = open_data_sets(&mut app);
    click_apply(&mut app, 0);
    assert!(!app.session.active().unwrap().doc.layer(badge).unwrap().visible);
    assert!(app.session.variables_rollback_pending());

    crate::dialogs::testing::confirm(&mut app, dialog).unwrap();
    assert!(!app.session.variables_rollback_pending());
    let st = app.session.active().unwrap();
    assert!(!st.doc.layer(badge).unwrap().visible);
    assert_eq!(st.doc.variables.active, Some(0));
}

#[test]
fn interleaved_snapshot_and_save_survive_apply_then_cancel() {
    let (mut app, badge) = linear_app_with_redo();
    app.session.saved_to("/tmp/before.pcraft".into());
    let journal_before: Vec<String> = app.session.journal.iter().map(|(id, _)| id.clone()).collect();

    let dialog = open_data_sets(&mut app);
    click_apply(&mut app, 0);
    assert!(!app.session.active().unwrap().doc.layer(badge).unwrap().visible);

    let snap = app.run("history.newSnapshot", json!({"name": "Between"})).unwrap();
    let snap_id = snap["snapshot"].as_u64().unwrap();
    app.session.saved_to("/tmp/after.pcraft".into());

    crate::dialogs::testing::cancel(&mut app, dialog).unwrap();
    let st = app.session.active().unwrap();
    assert!(st.doc.layer(badge).unwrap().visible);
    assert!(st.history.can_redo());
    assert!(st.snapshots().iter().any(|item| item.id == snap_id && item.name == "Between"));
    assert_eq!(st.path.as_deref(), Some("/tmp/after.pcraft"));
    assert_eq!(st.doc.name, "after.pcraft");
    assert!(st.is_dirty());

    let mut expected_journal = journal_before;
    expected_journal.push("history.newSnapshot".into());
    let journal_after: Vec<String> = app.session.journal.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(journal_after, expected_journal);
}

#[test]
fn interleaved_edit_before_apply_is_kept_and_edit_after_apply_blocks_rollback() {
    // 1. Interleaved edit before the first Apply is preserved on Apply -> Cancel.
    {
        let (mut app, badge) = linear_app_with_redo();
        let dialog = open_data_sets(&mut app);
        app.session
            .edit("Before Apply", |doc, _| {
                doc.layer_mut(badge).unwrap().opacity = 0.6;
                Ok(())
            })
            .unwrap();
        // Add one redo state after the interleaved edit so we verify that redo survives too.
        app.session
            .edit("Redo After Interleaved", |doc, _| {
                doc.layer_mut(badge).unwrap().opacity = 0.4;
                Ok(())
            })
            .unwrap();
        assert!(app.session.undo());

        click_apply(&mut app, 0);
        assert!(!app.session.active().unwrap().doc.layer(badge).unwrap().visible);

        crate::dialogs::testing::cancel(&mut app, dialog).unwrap();
        let st = app.session.active().unwrap();
        assert!(st.doc.layer(badge).unwrap().visible);
        assert_eq!(st.doc.layer(badge).unwrap().opacity, 0.6);
        assert!(st.history.can_redo());
        assert!(app.session.redo());
        assert_eq!(app.session.active().unwrap().doc.layer(badge).unwrap().opacity, 0.4);
    }

    // 2. Interleaved edit after Apply causes Cancel to refuse rollback and report a status message.
    {
        let (mut app, badge) = linear_app_with_redo();
        let dialog = open_data_sets(&mut app);
        click_apply(&mut app, 0);
        app.session
            .edit("After Apply", |doc, _| {
                doc.layer_mut(badge).unwrap().opacity = 0.1;
                Ok(())
            })
            .unwrap();
        let journal_before = app.session.journal.clone();
        let history_before = app.session.active().unwrap().history.entries();
        app.ui.status.clear();

        crate::dialogs::testing::cancel(&mut app, dialog).unwrap();
        let st = app.session.active().unwrap();
        assert_eq!(st.doc.layer(badge).unwrap().opacity, 0.1);
        assert!(!st.doc.layer(badge).unwrap().visible);
        assert_eq!(st.history.entries(), history_before);
        assert_eq!(app.session.journal, journal_before);
        assert!(!app.ui.status.is_empty(), "interleaved edit must report why Cancel did not roll back");
    }
}

#[test]
fn switching_or_closing_document_before_cancel_never_rolls_back_another_document() {
    let (mut app, badge) = linear_app_with_redo();
    let doc_a = app.session.active().unwrap().doc.id;
    let dialog = open_data_sets(&mut app);
    click_apply(&mut app, 0);
    assert!(!app.session.active().unwrap().doc.layer(badge).unwrap().visible);

    // Open Doc B and switch to it while VariablesDialog stays open, then Cancel.
    app.run("file.new", json!({"width": 4, "height": 4, "background": "black"})).unwrap();
    let doc_b = app.session.active().unwrap().doc.id;
    let doc_b_rev = app.session.active().unwrap().revision;
    assert_ne!(doc_a, doc_b);

    crate::dialogs::testing::cancel(&mut app, dialog).unwrap();
    assert_eq!(app.session.active().unwrap().doc.id, doc_b);
    assert_eq!(app.session.active().unwrap().revision, doc_b_rev);
    let st_a = app.session.tracked(doc_a).unwrap();
    assert!(st_a.doc.layer(badge).unwrap().visible);
    assert!(st_a.history.can_redo());
}
