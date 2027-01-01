//! file系command（新規・新規Project・開く・保存・別名保存・コピー保存）のGUIアダプタ。
//! 可否の判定はTransition Guardに任せ、ここでは引数の収集と結果の表示だけを行う。

use std::path::PathBuf;

use eframe::egui;

use crate::gui_commands::{
    CommandContext, CommandFocus, CommandMode, CommandRegistry, CoreCommand,
    core_command_definitions,
};
use crate::process::calculation::CalculationEngine;
use crate::process::transition_guard::{
    self, BlockReason, PendingItem, SessionFlags, TransitionDecision, TransitionRequest,
};

use super::{CellRef, CsvDocument, CsvFileWatcher, RowlyApp, WorkspaceMode};

// {
//   "責務": { "DiscardNext": "破棄の確認後に続ける操作を表す" },
//   "フィールド": { "NewCsv": "新規作成画面を開く", "NewProject": "新規Project画面を開く", "Open": "path欄のfileを開く" }
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DiscardNext {
    NewCsv,
    NewProject,
    Open,
}

// {
//   "責務": { "FileDialog": "file系の確認・入力画面の状態を保持する" },
//   "フィールド": { "NewCsv": "初期の行数・列数・見出し行の有無", "Save": "保存先入力（copyはコピー保存、confirmは上書き確認待ちのpath）", "Discard": "破棄確認の対象項目と次の操作", "NewProject": "置き先・名前・現在のCSVを追加するか・破棄確認済みか・直前の作成error" }
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FileDialog {
    NewCsv {
        rows: usize,
        columns: usize,
        header: bool,
    },
    Save {
        copy: bool,
        path: String,
        confirm: Option<String>,
    },
    Discard {
        items: Vec<PendingItem>,
        next: DiscardNext,
    },
    NewProject {
        parent: String,
        name: String,
        add_current: bool,
        confirmed: bool,
        error: Option<String>,
    },
}

// {
//   "責務": { "block_key": "拒否理由を表示文のキーへ対応付ける" },
//   "処理": ["variantごとのキーを返す"],
//   "引数": { "reason": "Guardの拒否理由" },
//   "戻り値": { "key": "カタログのキー" }
// }
pub(super) fn block_key(reason: BlockReason) -> &'static str {
    match reason {
        BlockReason::Conflicts => "blocked.conflicts",
        BlockReason::UnappliedCode => "blocked.unapplied",
        BlockReason::EmptyPath => "blocked.empty_path",
        BlockReason::SameFileAsBacking => "blocked.same_file",
        BlockReason::NoDocument => "file.nothing_to_save",
    }
}

impl RowlyApp {
    // {
    //   "責務": { "session_flags": "Guardへ渡す作業状態を画面状態から集める" },
    //   "処理": ["未適用text・未保存の計算定義の有無を写す"],
    //   "引数": { "self": "画面状態" },
    //   "戻り値": { "flags": "作業状態" }
    // }
    pub(super) fn session_flags(&self) -> SessionFlags {
        SessionFlags {
            unapplied_code: self.code_buffer_dirty || self.editing,
            unsaved_calculations: self.calculation_bindings_dirty,
        }
    }

    // {
    //   "責務": { "discard_decision": "現在のsessionを捨ててよいかGuardへ問い合わせる" },
    //   "処理": ["Discard要求でtransition_guardを呼ぶ"],
    //   "引数": { "self": "画面状態" },
    //   "戻り値": { "decision": "判定結果" }
    // }
    pub(super) fn discard_decision(&self) -> TransitionDecision {
        transition_guard::transition_guard(
            self.document.as_ref(),
            self.session_flags(),
            TransitionRequest::Discard,
        )
    }

    // {
    //   "責務": { "command_context": "file系commandの実行直前の状態を作る" },
    //   "処理": ["画面modeとfocusと未適用textの状態を写す"],
    //   "引数": { "self": "画面状態", "ctx": "focusを調べるegui context" },
    //   "戻り値": { "context": "Registryへ渡す状態" }
    // }
    pub(super) fn command_context(&self, ctx: &egui::Context) -> CommandContext {
        CommandContext {
            mode: match self.mode {
                WorkspaceMode::TableEditor => CommandMode::TableEditor,
                WorkspaceMode::TextEditor => CommandMode::TextEditor,
                WorkspaceMode::Viewer => CommandMode::Viewer,
                WorkspaceMode::Help => CommandMode::Help,
            },
            focus: if self.file_dialog.is_some()
                || self.paste_format_dialog.is_some()
                || self.transform_panel.is_some()
                || self.view_layout.has_dialog()
            {
                CommandFocus::Modal
            } else if ctx.wants_keyboard_input() {
                CommandFocus::TextInput
            } else {
                CommandFocus::Workspace
            },
            has_document: self.document.is_some(),
            can_undo: self.document.as_ref().is_some_and(CsvDocument::can_undo),
            can_redo: self.document.as_ref().is_some_and(CsvDocument::can_redo),
            has_unapplied_csv_text: self.code_buffer_dirty,
        }
    }

    // {
    //   "責務": { "run_file_command": "menu・toolbar・shortcutのfile操作を同じRegistry経由で実行する" },
    //   "処理": ["Registryで有効性を検査する", "有効なら対応する操作を呼ぶ"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "command": "実行するfile command" },
    //   "戻り値": []
    // }
    pub(super) fn run_file_command(&mut self, ctx: &egui::Context, command: CoreCommand) {
        let registry = match CommandRegistry::new(core_command_definitions()) {
            Ok(registry) => registry,
            Err(error) => return self.set_status_raw(error.to_string()),
        };
        match registry.dispatch(command.id(), &self.command_context(ctx), |action| *action) {
            Ok(CoreCommand::NewCsv) => self.request_discard(ctx, DiscardNext::NewCsv),
            Ok(CoreCommand::Open) => self.request_discard(ctx, DiscardNext::Open),
            Ok(CoreCommand::NewProject) => self.request_discard(ctx, DiscardNext::NewProject),
            Ok(CoreCommand::Save) => {
                // 保存先が未定なら、最初の保存は保存先の入力から始める
                if self
                    .document
                    .as_ref()
                    .is_some_and(CsvDocument::is_unassigned)
                {
                    self.open_save_dialog(false);
                } else {
                    self.save_csv();
                }
            }
            Ok(CoreCommand::SaveAs) => self.open_save_dialog(false),
            Ok(CoreCommand::SaveCopy) => self.open_save_dialog(true),
            Ok(_) => {}
            Err(error) => self.set_status_raw(error.to_string()),
        }
    }

    // {
    //   "責務": { "handle_file_shortcuts": "file系のshortcutをRegistryの定義に従って実行する" },
    //   "処理": ["押下eventを完全一致で定義と照合し、file系だけを実行する"],
    //   "引数": { "self": "画面状態", "ctx": "入力元" },
    //   "戻り値": []
    // }
    pub(super) fn handle_file_shortcuts(&mut self, ctx: &egui::Context) {
        if self.file_dialog.is_some() || self.transform_panel.is_some() {
            return;
        }
        let pressed: Vec<egui::KeyboardShortcut> = ctx.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if modifiers.command => Some(egui::KeyboardShortcut::new(*modifiers, *key)),
                    _ => None,
                })
                .collect()
        });
        let Ok(registry) = CommandRegistry::new(core_command_definitions()) else {
            return;
        };
        for shortcut in pressed {
            let context = self.command_context(ctx);
            if let Some(Ok(
                command @ (CoreCommand::NewCsv
                | CoreCommand::NewProject
                | CoreCommand::Open
                | CoreCommand::Save
                | CoreCommand::SaveAs),
            )) = registry.dispatch_shortcut(shortcut, &context, |action| *action)
            {
                self.run_file_command(ctx, command);
            }
        }
    }

    // {
    //   "責務": { "request_discard": "sessionを捨てる操作の入口でGuardを1回だけ呼ぶ" },
    //   "処理": ["Cleanなら続け、確認が必要なら確認画面を開き、拒否なら理由を表示する"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "next": "続ける操作" },
    //   "戻り値": []
    // }
    fn request_discard(&mut self, ctx: &egui::Context, next: DiscardNext) {
        match self.discard_decision() {
            TransitionDecision::Clean => self.continue_after_discard(ctx, next, false),
            TransitionDecision::NeedsConfirmation(items) => {
                self.file_dialog = Some(FileDialog::Discard { items, next });
            }
            TransitionDecision::Blocked(reason) => self.set_status(block_key(reason), &[]),
        }
    }

    // {
    //   "責務": { "continue_after_discard": "破棄してよいと決まった後の操作を実行する" },
    //   "処理": ["新規作成画面か新規Project画面を開くか、path欄のfileを開く"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "next": "続ける操作", "confirmed": "破棄を利用者が確認したか" },
    //   "戻り値": []
    // }
    fn continue_after_discard(&mut self, ctx: &egui::Context, next: DiscardNext, confirmed: bool) {
        match next {
            DiscardNext::NewCsv => {
                self.file_dialog = Some(FileDialog::NewCsv {
                    rows: 10,
                    columns: 5,
                    header: false,
                });
            }
            DiscardNext::NewProject => self.open_new_project_dialog(confirmed),
            DiscardNext::Open => self.open_csv(ctx),
        }
    }

    // {
    //   "責務": { "open_save_dialog": "保存先の入力画面を開く" },
    //   "処理": ["現在の保存先を初期値にする"],
    //   "引数": { "self": "画面状態", "copy": "コピー保存ならtrue" },
    //   "戻り値": []
    // }
    fn open_save_dialog(&mut self, copy: bool) {
        let path = self
            .document
            .as_ref()
            .and_then(CsvDocument::backing_path)
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.file_dialog = Some(FileDialog::Save {
            copy,
            path,
            confirm: None,
        });
    }

    // {
    //   "責務": { "create_new_csv": "保存先未割当の有限な空CSVへsessionを置き換える" },
    //   "処理": ["new_blankで作る（見出しありは列名A・B…）", "監視と画面状態を初期化する"],
    //   "引数": { "self": "画面状態", "rows": "データ行数", "columns": "列数", "header": "見出し行を作るか" },
    //   "戻り値": [],
    //   "副作用": { "session": "diskにはfileを作らない。失敗時は現在のsessionを保つ" }
    // }
    fn create_new_csv(&mut self, rows: usize, columns: usize, header: bool) {
        if self
            .document
            .as_ref()
            .is_some_and(CsvDocument::has_unresolved_conflicts)
        {
            self.set_status("blocked.conflicts", &[]);
            return;
        }
        let headers = header.then(|| (0..columns).map(super::column_label).collect());
        let created = CsvDocument::new_blank(rows, columns, headers)
            .and_then(|document| document.csv_text().map(|text| (document, text)));
        let (document, code_buffer) = match created {
            Ok(created) => created,
            Err(error) => {
                return self.set_status("error.new_failed", &[("error", &error.to_string())]);
            }
        };
        self.path_input.clear();
        self.code_buffer = code_buffer;
        self.code_buffer_dirty = false;
        self.document = Some(document);
        self.view = super::view_order::ViewOrderState::default();
        self.view_layout = Default::default();
        self.calculation_engine = CalculationEngine::default();
        self.calculation_editor_target = None;
        self.project_session = None;
        self.project_source_id = None;
        self.calculation_bindings_dirty = false;
        self.file_watcher = None;
        self.selection = CellRef::new(0, 0);
        self.selection_anchor = self.selection;
        self.reference_input = self.selection.to_string();
        self.editing = false;
        self.validation_candidates_open = false;
        self.set_status("file.created", &[]);
    }

    // {
    //   "責務": { "submit_save": "入力された保存先へ別名保存かコピー保存を実行する" },
    //   "処理": ["Guard経由で実行する", "project sourceの別名保存はproject内なら参照も付け替え、project外ならコピー保存として扱う", "上書き確認が必要なら画面を開き直す", "別名保存の成功後は監視先を付け替える"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "copy": "コピー保存ならtrue", "path": "入力されたpath", "overwrite": "上書き確認済みか" },
    //   "戻り値": []
    // }
    fn submit_save(&mut self, ctx: &egui::Context, copy: bool, path: String, overwrite: bool) {
        let target = PathBuf::from(path.trim());
        let flags = self.session_flags();
        let Some(document) = self.document.as_mut() else {
            return self.set_status("file.nothing_to_save", &[]);
        };
        let project = self
            .project_session
            .as_mut()
            .zip(self.project_source_id.as_deref());
        let in_project = project.is_some();
        let result = match project {
            _ if copy => transition_guard::save_copy(document, flags, &target, overwrite)
                .map(|decision| (decision, true))
                .map_err(|error| error.to_string()),
            Some((session, source_id)) => transition_guard::save_as_project_source(
                session, source_id, document, flags, &target, overwrite,
            )
            .map_err(|error| error.to_string()),
            None => transition_guard::save_as(document, flags, &target, overwrite)
                .map(|decision| (decision, false))
                .map_err(|error| error.to_string()),
        };
        let shown = target.display().to_string();
        match result {
            Ok((TransitionDecision::Clean, true)) => {
                self.set_status("file.copy_saved", &[("path", &shown)]);
            }
            Ok((TransitionDecision::Clean, false)) => {
                let repaint_context = ctx.clone();
                let watcher = CsvFileWatcher::new(document.path(), move || {
                    repaint_context.request_repaint();
                });
                // projectを開いている間のpath欄はprojectのpathのままにする
                if !in_project {
                    self.path_input = document.path().display().to_string();
                }
                if self.project_session.is_some()
                    && self.calculation_bindings_dirty
                    && !self.save_project_calculations()
                {
                    return;
                }
                match watcher {
                    Ok(watcher) => {
                        self.file_watcher = Some(watcher);
                        self.set_status("file.saved", &[("path", &shown)]);
                    }
                    Err(error) => {
                        self.file_watcher = None;
                        self.set_status(
                            "file.saved_no_watch",
                            &[("path", &shown), ("error", &error.to_string())],
                        );
                    }
                }
            }
            Ok((TransitionDecision::NeedsConfirmation(_), _)) => {
                self.file_dialog = Some(FileDialog::Save {
                    copy,
                    confirm: Some(path.clone()),
                    path,
                });
            }
            Ok((TransitionDecision::Blocked(reason), _)) => self.set_status(block_key(reason), &[]),
            Err(error) => self.set_status("error.save_failed", &[("error", &error)]),
        }
    }

    // {
    //   "責務": { "show_file_dialog": "新規作成・新規Project・保存先入力・破棄確認の画面を描画する" },
    //   "処理": ["modalを描画し、確定なら対応する操作を実行する", "Escと取消では何も変えずに閉じる"],
    //   "引数": { "self": "画面状態", "ctx": "描画先" },
    //   "戻り値": []
    // }
    pub(super) fn show_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.file_dialog.take() else {
            return;
        };
        let mut accept = false;
        let response = egui::Modal::new(egui::Id::new("file_dialog")).show(ctx, |ui| {
            match &mut dialog {
                FileDialog::NewCsv {
                    rows,
                    columns,
                    header,
                } => {
                    ui.heading(self.t("file_dialog.new.title"));
                    ui.horizontal(|ui| {
                        ui.label(self.t("file_dialog.rows"));
                        ui.add(egui::DragValue::new(rows).range(1..=100_000));
                        ui.label(self.t("file_dialog.columns"));
                        ui.add(egui::DragValue::new(columns).range(1..=1_000));
                    });
                    ui.checkbox(header, self.t("file_dialog.header"));
                }
                FileDialog::Save {
                    copy,
                    path,
                    confirm,
                } => {
                    ui.heading(self.t(if *copy {
                        "file_dialog.save_copy.title"
                    } else {
                        "file_dialog.save_as.title"
                    }));
                    ui.label(self.t("file_dialog.path"));
                    let field = ui.add(egui::TextEdit::singleline(path).desired_width(360.0));
                    if ui.memory(|memory| memory.focused().is_none()) {
                        field.request_focus();
                    }
                    accept |=
                        field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    // pathを書き換えたら、上書き確認はやり直す
                    if confirm.as_ref().is_some_and(|confirmed| confirmed != path) {
                        *confirm = None;
                    }
                    if confirm.is_some() {
                        ui.label(self.t_args("file_dialog.overwrite_prompt", &[("path", path)]));
                    }
                }
                FileDialog::Discard { items, .. } => {
                    ui.heading(self.t("file_dialog.discard.title"));
                    ui.label(self.t("file_dialog.discard.prompt"));
                    for item in items {
                        ui.label(self.t(match item {
                            PendingItem::UnappliedCode => "pending.code",
                            PendingItem::UnsavedCalculations => "pending.calculations",
                            PendingItem::UnsavedCsv | PendingItem::ExistingDestination(_) => {
                                "pending.csv"
                            }
                        }));
                    }
                }
                FileDialog::NewProject {
                    parent,
                    name,
                    add_current,
                    error,
                    ..
                } => {
                    accept |=
                        self.new_project_fields(ui, parent, name, add_current, error.as_deref());
                }
            }
            let accept_key = match &dialog {
                FileDialog::NewCsv { .. } | FileDialog::NewProject { .. } => "file_dialog.create",
                FileDialog::Save {
                    confirm: Some(_), ..
                } => "file_dialog.overwrite",
                FileDialog::Save { .. } => "file_dialog.save",
                FileDialog::Discard { .. } => "file_dialog.discard.confirm",
            };
            let mut cancel = false;
            ui.horizontal(|ui| {
                accept |= ui.button(self.t(accept_key)).clicked();
                cancel = ui.button(self.t("file_dialog.cancel")).clicked();
            });
            cancel
        });
        if response.inner || response.should_close() {
            return;
        }
        if !accept {
            self.file_dialog = Some(dialog);
            return;
        }
        match dialog {
            FileDialog::NewCsv {
                rows,
                columns,
                header,
            } => self.create_new_csv(rows, columns, header),
            FileDialog::Save {
                copy,
                path,
                confirm,
            } => {
                let overwrite = confirm.as_deref() == Some(path.as_str());
                self.submit_save(ctx, copy, path, overwrite);
            }
            FileDialog::Discard { next, .. } => self.continue_after_discard(ctx, next, true),
            FileDialog::NewProject {
                parent,
                name,
                add_current,
                confirmed,
                ..
            } => self.submit_new_project(ctx, parent, name, add_current, confirmed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // {
    //   "責務": { "new_edit_first_save_and_discard_confirmation": "新規作成から初回保存、未保存時の破棄確認までを確認する" },
    //   "処理": ["新規作成し、file.saveで保存先入力が開くことを確認する", "編集後のNewで確認画面が開きsessionが保たれることを確認する", "保存先を指定して保存する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn new_edit_first_save_and_discard_confirmation() {
        let ctx = egui::Context::default();
        let mut app = RowlyApp::default();
        app.run_file_command(&ctx, CoreCommand::NewCsv);
        assert!(matches!(app.file_dialog, Some(FileDialog::NewCsv { .. })));
        app.file_dialog = None;
        app.create_new_csv(2, 2, true);
        assert!(
            app.document
                .as_ref()
                .is_some_and(CsvDocument::is_unassigned)
        );

        app.run_file_command(&ctx, CoreCommand::Save);
        assert!(matches!(
            app.file_dialog,
            Some(FileDialog::Save { copy: false, .. })
        ));
        app.file_dialog = None;

        if let Some(document) = app.document.as_mut() {
            document.set_cell(1, 0, "x".to_owned()).expect("edit");
        }
        app.run_file_command(&ctx, CoreCommand::NewCsv);
        assert!(matches!(app.file_dialog, Some(FileDialog::Discard { .. })));
        assert!(app.document.as_ref().is_some_and(CsvDocument::is_dirty));
        app.file_dialog = None;

        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("new.csv");
        app.submit_save(&ctx, false, path.display().to_string(), false);
        assert_eq!(
            app.document.as_ref().and_then(CsvDocument::backing_path),
            Some(path.as_path())
        );
    }
}
