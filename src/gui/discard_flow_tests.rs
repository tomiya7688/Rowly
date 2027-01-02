//! 破棄確認の共通の流れを、開く経路ごとに確かめる回帰テスト。

use std::path::{Path, PathBuf};

use super::*;
use crate::gui_commands::CoreCommand;

// {
//   "責務": { "project_fixture": "file source 2件を持つProjectを一時directoryへ作る" },
//   "処理": ["CSVを追加したProjectを作る", "2件目のsourceを足して保存する"],
//   "引数": { "directory": "作成先" },
//   "戻り値": { "manifest": "project.rwprjのpath" }
// }
fn project_fixture(directory: &Path) -> PathBuf {
    let ctx = egui::Context::default();
    let csv = directory.join("a.csv");
    std::fs::write(&csv, "x\n1\n").expect("write");
    let mut app = RowlyApp {
        document: Some(CsvDocument::open(&csv).expect("open")),
        ..RowlyApp::default()
    };
    let parent = directory.display().to_string();
    app.submit_new_project(&ctx, parent, "p".to_owned(), true, false);
    let session = app.project_session.as_mut().expect("session");
    let mut second = session.project().sources[0].clone();
    second.id = "second".to_owned();
    session.project_mut().sources.push(second);
    session.save().expect("save");
    directory.join("p/project.rwprj")
}

// {
//   "責務": { "open_app": "指定fileを開いた画面状態を作る" },
//   "処理": ["path欄へ入力して共通のOpen commandを実行する"],
//   "引数": { "path": "開くfile" },
//   "戻り値": { "app": "開いた後の画面状態" }
// }
fn open_app(path: &Path) -> RowlyApp {
    let ctx = egui::Context::default();
    let mut app = RowlyApp {
        path_input: path.display().to_string(),
        ..RowlyApp::default()
    };
    app.run_file_command(&ctx, CoreCommand::Open);
    assert!(app.document.is_some());
    app
}

// {
//   "責務": { "dirtied": "未保存の状態の種類を1つだけ作る" },
//   "処理": ["CSV・Code・cell編集・計算定義・Projectのいずれかを未保存にする"],
//   "引数": { "app": "画面状態", "kind": "作る未保存の種類" },
//   "戻り値": []
// }
fn dirtied(app: &mut RowlyApp, kind: &str) {
    match kind {
        "csv" => {
            let document = app.document.as_mut().expect("document");
            document.set_cell(1, 0, "9".to_owned()).expect("edit");
        }
        "code" => app.code_buffer_dirty = true,
        "inline" => app.editing = true,
        "calculation" => app.calculation_bindings_dirty = true,
        _ => {
            let session = app.project_session.as_mut().expect("session");
            session.mark_structure_or_config_dirty();
        }
    }
}

// {
//   "責務": { "open_paths_confirm_only_when_dirty": "CSV・Project・新規Project・新規CSVの入口で未保存時だけ確認することを確かめる" },
//   "処理": ["未保存なしでは確認画面を出さない", "未保存の種類ごとに確認画面が開き、sessionが保たれることを確認する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn open_paths_confirm_only_when_dirty() {
    let ctx = egui::Context::default();
    let directory = tempfile::tempdir().expect("tempdir");
    let manifest = project_fixture(directory.path());
    let csv = directory.path().join("a.csv");
    let other = directory.path().join("b.csv");
    std::fs::write(&other, "x\n2\n").expect("write");
    let entries = [
        (CoreCommand::Open, other),
        (CoreCommand::Open, manifest.clone()),
        (CoreCommand::NewProject, csv.clone()),
        (CoreCommand::NewCsv, csv.clone()),
    ];
    for (command, target) in &entries {
        let mut app = open_app(&csv);
        app.path_input = target.display().to_string();
        app.run_file_command(&ctx, *command);
        assert!(!matches!(app.file_dialog, Some(FileDialog::Discard { .. })));

        for kind in ["csv", "code", "inline", "calculation", "project"] {
            let source = if kind == "project" { &manifest } else { &csv };
            let mut app = open_app(source);
            dirtied(&mut app, kind);
            let before = app.path_input.clone();
            app.path_input = target.display().to_string();
            app.run_file_command(&ctx, *command);
            assert!(
                matches!(app.file_dialog, Some(FileDialog::Discard { .. })),
                "{command:?} {kind}"
            );
            assert_eq!(
                app.document.as_ref().and_then(CsvDocument::backing_path),
                open_app(Path::new(&before))
                    .document
                    .as_ref()
                    .and_then(CsvDocument::backing_path)
            );
        }
    }
}

// {
//   "責務": { "source_switch_uses_same_confirmation": "source切替が同じ破棄確認を通ることを確かめる" },
//   "処理": ["未保存なしでは切り替える", "未保存では確認を出して切替前を保ち、破棄を選ぶと切り替える"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn source_switch_uses_same_confirmation() {
    let ctx = egui::Context::default();
    let directory = tempfile::tempdir().expect("tempdir");
    let manifest = project_fixture(directory.path());
    let mut app = open_app(&manifest);
    let first = app.project_source_id.clone().expect("source");
    app.open_project_source("second", Some(&first), &ctx);
    assert!(app.file_dialog.is_none());
    assert_eq!(app.project_source_id.as_deref(), Some("second"));

    dirtied(&mut app, "csv");
    app.open_project_source(&first, Some("second"), &ctx);
    assert!(matches!(app.file_dialog, Some(FileDialog::Discard { .. })));
    assert_eq!(app.project_source_id.as_deref(), Some("second"));
    assert!(app.document.as_ref().is_some_and(CsvDocument::is_dirty));

    app.file_dialog = None;
    app.continue_after_discard(&ctx, DiscardNext::Source(first.clone()), true);
    assert_eq!(app.project_source_id, Some(first));
    assert!(!app.document.as_ref().is_some_and(CsvDocument::is_dirty));
}

// {
//   "責務": { "save_continues_only_on_success": "保存して続ける選択が保存成功時だけ切り替えることを確かめる" },
//   "処理": ["保存できる条件を確認する", "成功時は次のfileを開く", "保存失敗時はsessionを保つ"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn save_continues_only_on_success() {
    let ctx = egui::Context::default();
    let directory = tempfile::tempdir().expect("tempdir");
    let folder = directory.path().join("d");
    std::fs::create_dir(&folder).expect("folder");
    let csv = folder.join("a.csv");
    let other = directory.path().join("b.csv");
    std::fs::write(&csv, "x\n1\n").expect("write");
    std::fs::write(&other, "x\n2\n").expect("write");

    let mut app = open_app(&csv);
    dirtied(&mut app, "csv");
    assert!(app.can_save_before_discard(&[PendingItem::UnsavedCsv]));
    assert!(!app.can_save_before_discard(&[PendingItem::UnappliedCode]));
    assert!(!app.can_save_before_discard(&[PendingItem::UnsavedCalculations]));
    app.path_input = other.display().to_string();
    app.save_and_continue(&ctx, DiscardNext::Open);
    assert_eq!(std::fs::read_to_string(&csv).expect("read"), "x\n9\n");
    assert_eq!(
        app.document.as_ref().and_then(CsvDocument::backing_path),
        Some(other.as_path())
    );

    // 1件目の保存で"9"になった内容を戻し、編集で未保存になるようにする
    std::fs::write(&csv, "x\n1\n").expect("reset");
    let mut app = open_app(&csv);
    dirtied(&mut app, "csv");
    // 保存先を同名のdirectoryに置き換えて書き込みを失敗させる
    std::fs::remove_file(&csv).expect("remove");
    std::fs::create_dir(&csv).expect("block");
    app.path_input = other.display().to_string();
    app.save_and_continue(&ctx, DiscardNext::Open);
    assert_eq!(
        app.document.as_ref().and_then(CsvDocument::backing_path),
        Some(csv.as_path())
    );
    assert!(app.document.as_ref().is_some_and(CsvDocument::is_dirty));
}

// {
//   "責務": { "close_frame": "閉じる要求を含むframeを1回実行する" },
//   "処理": ["viewportのCloseイベントを入力してrequest_closeを呼ぶ", "送られたviewport命令を取り出す"],
//   "引数": { "ctx": "egui context", "app": "画面状態" },
//   "戻り値": { "commands": "frame内で送られた命令" }
// }
fn close_frame(ctx: &egui::Context, app: &mut RowlyApp) -> Vec<egui::ViewportCommand> {
    let mut input = egui::RawInput::default();
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let mut output = ctx.run(input, |ctx| app.request_close(ctx));
    output
        .viewport_output
        .remove(&egui::ViewportId::ROOT)
        .map(|viewport| viewport.commands)
        .unwrap_or_default()
}

// {
//   "責務": { "close_confirms_only_when_dirty": "閉じる要求が未保存時だけ取り消され、破棄を選ぶと閉じることを確かめる" },
//   "処理": ["未保存なしでは取り消さない", "未保存では取り消して確認画面を開く", "破棄を選ぶと閉じる命令を送り、次の要求を通す"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn close_confirms_only_when_dirty() {
    let directory = tempfile::tempdir().expect("tempdir");
    let csv = directory.path().join("a.csv");
    std::fs::write(&csv, "x\n1\n").expect("write");

    let ctx = egui::Context::default();
    let mut app = open_app(&csv);
    assert!(close_frame(&ctx, &mut app).is_empty());
    assert!(app.file_dialog.is_none());

    for kind in ["csv", "code", "inline", "calculation"] {
        let ctx = egui::Context::default();
        let mut app = open_app(&csv);
        dirtied(&mut app, kind);
        assert_eq!(
            close_frame(&ctx, &mut app),
            [egui::ViewportCommand::CancelClose],
            "{kind}"
        );
        assert!(
            matches!(
                app.file_dialog,
                Some(FileDialog::Discard {
                    next: DiscardNext::Quit,
                    ..
                })
            ),
            "{kind}"
        );
        assert!(!app.allow_close);

        app.file_dialog = None;
        let mut output = ctx.run(egui::RawInput::default(), |ctx| {
            app.continue_after_discard(ctx, DiscardNext::Quit, true);
        });
        let commands = output
            .viewport_output
            .remove(&egui::ViewportId::ROOT)
            .map(|viewport| viewport.commands);
        assert_eq!(commands, Some(vec![egui::ViewportCommand::Close]), "{kind}");
        assert!(close_frame(&ctx, &mut app).is_empty(), "{kind}");
        assert!(app.file_dialog.is_none(), "{kind}");
    }
}
