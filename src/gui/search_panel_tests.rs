use super::*;
use crate::gui::CsvDocument;

/* {
  "責務": {"app": "見出しと3データ行を持つ画面状態を作る"},
  "処理": ["保存先未定のdocumentを持たせる"],
  "引数": {},
  "戻り値": {"app": "画面状態"}
} */
fn app() -> RowlyApp {
    let rows = [
        ["old", "note"],
        ["old", "old old"],
        ["keep", "old"],
        ["x", ""],
    ]
    .iter()
    .map(|row| row.iter().map(|cell| cell.to_string()).collect())
    .collect();
    RowlyApp {
        document: Some(CsvDocument::new_unassigned(rows)),
        ..RowlyApp::default()
    }
}

/* {
  "責務": {"frame": "実際の処理順で1 frame分の入力と描画を行う"},
  "処理": ["KeyTips、検索key、grid key、パネル描画の順に実行する"],
  "引数": {"app": "画面状態", "ctx": "egui context", "events": "入力event", "modifiers": "修飾key"},
  "戻り値": []
} */
fn frame(
    app: &mut RowlyApp,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) {
    let input = egui::RawInput {
        events,
        modifiers,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        app.handle_keytips(ctx);
        app.handle_search_keys(ctx);
        app.handle_grid_keys(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            app.show_search_panel(ui);
            app.show_editor_grid(ui);
        });
    });
}

/* {
  "責務": {"press": "keyを1回押してから空のframeを描画する"},
  "処理": ["押下eventを渡す", "focus予約を反映する"],
  "引数": {"app": "画面状態", "ctx": "egui context", "key": "key", "modifiers": "修飾key"},
  "戻り値": []
} */
fn press(app: &mut RowlyApp, ctx: &egui::Context, key: egui::Key, modifiers: egui::Modifiers) {
    let event = egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    frame(app, ctx, vec![event], modifiers);
    frame(app, ctx, vec![], egui::Modifiers::NONE);
}

#[test]
fn shortcuts_and_enter_move_through_results_without_wrapping() {
    let (mut app, ctx) = (app(), egui::Context::default());
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::COMMAND);
    assert!(app.search.open && !app.search.replace_open);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::Text("old".into())],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.search.conditions.find, "old");
    press(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.selection, CellRef::new(1, 0));
    press(&mut app, &ctx, egui::Key::F3, egui::Modifiers::NONE);
    assert_eq!(app.selection, CellRef::new(1, 1));
    press(&mut app, &ctx, egui::Key::F3, egui::Modifiers::SHIFT);
    assert_eq!(app.selection, CellRef::new(1, 0));
    press(&mut app, &ctx, egui::Key::F3, egui::Modifiers::SHIFT);
    assert_eq!(app.selection, CellRef::new(1, 0));
    assert!(!app.document.as_ref().unwrap().can_undo());
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!app.search.open);
    assert_eq!(app.selection, CellRef::new(1, 0));
}

#[test]
fn next_without_text_opens_the_panel() {
    let (mut app, ctx) = (app(), egui::Context::default());
    press(&mut app, &ctx, egui::Key::F3, egui::Modifiers::NONE);
    assert!(app.search.open);
}

#[test]
fn replace_one_writes_the_current_cell_and_advances() {
    let (mut app, ctx) = (app(), egui::Context::default());
    app.run_command(&ctx, CoreCommand::ReplaceOne);
    assert!(app.search.open && app.search.replace_open);
    app.search.conditions.find = "old".into();
    app.search.conditions.replacement = "new".into();
    app.run_command(&ctx, CoreCommand::ReplaceOne);
    assert_eq!(app.document.as_ref().unwrap().cell(1, 0), Some("old"));
    app.run_command(&ctx, CoreCommand::ReplaceOne);
    let document = app.document.as_ref().unwrap();
    assert_eq!(document.cell(1, 0), Some("new"));
    assert_eq!(app.selection, CellRef::new(1, 1));
    app.run_command(&ctx, CoreCommand::ReplaceOne);
    assert_eq!(app.document.as_ref().unwrap().cell(1, 1), Some("new new"));
    assert_eq!(app.selection, CellRef::new(2, 1));
}

#[test]
fn replace_all_previews_replans_and_commits_as_one_undo() {
    let (mut app, ctx) = (app(), egui::Context::default());
    app.search.conditions.find = "old".into();
    app.search.conditions.replacement = "new".into();
    app.run_command(&ctx, CoreCommand::ReplaceAll);
    frame(&mut app, &ctx, vec![], egui::Modifiers::NONE);
    assert!(app.search.preview.is_some());
    assert_eq!(app.document.as_ref().unwrap().cell(1, 0), Some("old"));
    app.set_cell(3, 0, "old".into());
    app.confirm_replace_all();
    assert_eq!(app.document.as_ref().unwrap().cell(1, 0), Some("old"));
    assert!(app.search.preview.as_ref().unwrap().note.is_some());
    app.confirm_replace_all();
    assert!(app.search.preview.is_none());
    assert_eq!(app.document.as_ref().unwrap().cell(3, 0), Some("new"));
    assert_eq!(app.document.as_ref().unwrap().cell(0, 0), Some("old"));
    app.undo();
    assert_eq!(app.document.as_ref().unwrap().cell(1, 0), Some("old"));
    assert_eq!(app.document.as_ref().unwrap().cell(3, 0), Some("old"));
}

#[test]
fn escape_closes_preview_first_and_changed_conditions_drop_it() {
    let (mut app, ctx) = (app(), egui::Context::default());
    app.search.conditions.find = "old".into();
    app.run_command(&ctx, CoreCommand::ReplaceAll);
    frame(&mut app, &ctx, vec![], egui::Modifiers::NONE);
    frame(&mut app, &ctx, vec![], egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.search.preview.is_none() && app.search.open);
    app.run_command(&ctx, CoreCommand::ReplaceAll);
    app.search.conditions.replacement = "z".into();
    frame(&mut app, &ctx, vec![], egui::Modifiers::NONE);
    assert!(app.search.preview.is_none());
}

#[test]
fn ime_composition_keeps_the_panel_open() {
    let (mut app, ctx) = (app(), egui::Context::default());
    press(&mut app, &ctx, egui::Key::F, egui::Modifiers::COMMAND);
    let preedit = egui::Event::Ime(egui::ImeEvent::Preedit("あ".into()));
    frame(&mut app, &ctx, vec![preedit], egui::Modifiers::NONE);
    press(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.search.open);
}

#[test]
fn visible_rows_scope_skips_filtered_rows() {
    let (mut app, ctx) = (app(), egui::Context::default());
    app.view
        .set_filter(0, vec!["keep".into()], &["old".into(), "keep".into()]);
    app.search.conditions.find = "old".into();
    app.search.conditions.scope = ScopeChoice::Visible;
    app.search.open = true;
    app.run_command(&ctx, CoreCommand::SearchNext);
    assert_eq!(app.selection, CellRef::new(2, 1));
    assert_eq!(app.search.found.as_ref().unwrap().results.hits().len(), 1);
}

#[test]
fn replace_is_unavailable_while_csv_text_is_unapplied() {
    let (mut app, ctx) = (app(), egui::Context::default());
    app.code_buffer_dirty = true;
    app.run_command(&ctx, CoreCommand::ReplaceOpen);
    assert!(!app.search.open);
}

#[test]
fn alt_paths_open_search_and_replace() {
    let (mut app, ctx) = (app(), egui::Context::default());
    let alt = egui::Modifiers {
        alt: true,
        ..Default::default()
    };
    press(&mut app, &ctx, egui::Key::E, alt);
    press(&mut app, &ctx, egui::Key::C, alt);
    assert!(app.search.open && app.search.replace_open);
}

#[test]
fn navigating_to_a_far_result_scrolls_it_into_view() {
    let (mut app, ctx) = (app(), egui::Context::default());
    let mut rows = vec![vec!["a".to_owned(); 20]; 500];
    rows[400][15] = "needle".into();
    app.document = Some(CsvDocument::new_unassigned(rows));
    app.search.conditions.find = "needle".into();
    // scrollのアニメーションが終わるまで描画する
    let mut visible = false;
    for step in 0..120 {
        // 表を一度描画した後に移動する
        if step == 3 {
            app.run_command(&ctx, CoreCommand::SearchNext);
        }
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            time: Some(f64::from(step) * 0.1),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.show_editor_grid(ui));
        });
        visible = output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                text.galley.text() == "needle" && clipped.clip_rect.contains(text.pos)
            }
            _ => false,
        });
    }
    assert!(visible);
}
