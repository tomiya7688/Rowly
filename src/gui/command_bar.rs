use eframe::egui;

use crate::gui_commands::{CoreCommand, core_key_hint};
use crate::project::SourceKind;

use super::{
    ALL_LANGUAGES, CalculationCommand, CsvDocument, HelpDocument, HelpTarget, Language, RowlyApp,
    WorkspaceMode,
};

impl RowlyApp {
    // {
    //   責務: [show_menu: file・edit・help menuを描画し、選択操作を実行する。]
    //   処理: [menu actionを記録してUI描画後にopen・save・undo・redo・help遷移を呼ぶ。]
    //   引数: [self: 表示状態と操作対象document。 ctx: menu描画先。]
    //   戻り値: [(): menu表示と選択された操作を反映する。],
    //   補足: [Open・Save・Undo・Redo・Historyの右側にRegistry由来のshortcutを常に、Alt KeyTipsをAlt押下中だけ淡色で表示する。]
    // }
    pub(super) fn show_menu(&mut self, ctx: &egui::Context) {
        // Alt押下中だけAlt KeyTipsを表示する（Excelと同じ。入力イベントで再描画される）
        let alt_held = ctx.input(|i| i.modifiers.alt);
        let mut open_requested = false;
        let mut save_requested = false;
        let mut calculation_apply_requested = false;
        let mut calculation_recalculate_requested = false;
        let mut calculation_remove_requested = false;
        let mut calculation_show_requested = false;
        let mut help_target = None;
        let mut help_home = None;
        let mut language_requested: Option<Language> = None;
        egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button(self.t("menu.file"), |ui| {
                    if ui
                        .add(
                            egui::Button::new(self.t("menu.file.open"))
                                .shortcut_text(core_key_hint(CoreCommand::Open, alt_held)),
                        )
                        .clicked()
                    {
                        open_requested = true;
                        ui.close_menu();
                    }
                    if ui
                        .add(
                            egui::Button::new(self.t("menu.file.save"))
                                .shortcut_text(core_key_hint(CoreCommand::Save, alt_held)),
                        )
                        .clicked()
                    {
                        save_requested = true;
                        ui.close_menu();
                    }
                });
                ui.menu_button(self.t("menu.edit"), |ui| {
                    let can_undo = self.document.as_ref().is_some_and(CsvDocument::can_undo);
                    let can_redo = self.document.as_ref().is_some_and(CsvDocument::can_redo);
                    if ui
                        .add_enabled(
                            can_undo,
                            egui::Button::new(self.t("menu.edit.undo"))
                                .shortcut_text(core_key_hint(CoreCommand::Undo, alt_held)),
                        )
                        .clicked()
                    {
                        self.undo();
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            can_redo,
                            egui::Button::new(self.t("menu.edit.redo"))
                                .shortcut_text(core_key_hint(CoreCommand::Redo, alt_held)),
                        )
                        .clicked()
                    {
                        self.redo();
                        ui.close_menu();
                    }
                    // 操作履歴パネルの開閉（Registryのedit.historyと同じ操作）
                    if ui
                        .add_enabled(
                            self.document.is_some(),
                            egui::Button::new(self.t("menu.edit.history"))
                                .shortcut_text(core_key_hint(CoreCommand::History, alt_held)),
                        )
                        .clicked()
                    {
                        self.history_panel_open = !self.history_panel_open;
                        ui.close_menu();
                    }
                    // 形式を選んで貼り付け（Registryのedit.paste_formatと同じ操作）
                    if ui
                        .add_enabled(
                            self.document.is_some(),
                            egui::Button::new(self.t("menu.edit.paste_format"))
                                .shortcut_text(core_key_hint(CoreCommand::PasteFormat, alt_held)),
                        )
                        .clicked()
                    {
                        self.request_paste_format(ctx);
                        ui.close_menu();
                    }
                });
                ui.menu_button(self.t("menu.formulas"), |ui| {
                    let has_document = self.document.is_some();
                    if ui
                        .add_enabled(
                            has_document,
                            egui::Button::new(self.t("menu.formulas.show_editor")),
                        )
                        .clicked()
                    {
                        calculation_show_requested = true;
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            has_document,
                            egui::Button::new(self.t("menu.formulas.apply")),
                        )
                        .clicked()
                    {
                        calculation_apply_requested = true;
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            has_document,
                            egui::Button::new(self.t("menu.formulas.recalculate")),
                        )
                        .clicked()
                    {
                        calculation_recalculate_requested = true;
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            has_document,
                            egui::Button::new(self.t("menu.formulas.remove_binding")),
                        )
                        .clicked()
                    {
                        calculation_remove_requested = true;
                        ui.close_menu();
                    }
                });
                ui.menu_button(self.t("menu.view"), |ui| {
                    ui.label(self.t("menu.view.hint"));
                    // 言語の選択（各言語の母語表記で並べる）
                    ui.menu_button(self.t("menu.view.language"), |ui| {
                        for language in ALL_LANGUAGES {
                            if ui
                                .selectable_label(self.language == language, language.native_name())
                                .clicked()
                            {
                                language_requested = Some(language);
                                ui.close_menu();
                            }
                        }
                    });
                });
                ui.menu_button(self.t("menu.help"), |ui| {
                    if ui.button(self.t("help.doc.shortcuts")).clicked() {
                        help_home = Some(true);
                        ui.close_menu();
                    }
                    if ui.button(self.t("menu.help.home")).clicked() {
                        help_home = Some(false);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(self.t("menu.help.dsl_reference")).clicked() {
                        help_target = Some(HelpTarget::new(HelpDocument::Reference, "source"));
                        ui.close_menu();
                    }
                    if ui.button(self.t("menu.help.dsl_tutorial")).clicked() {
                        help_target = Some(HelpTarget::new(
                            HelpDocument::Tutorial,
                            "tutorial-getting-started",
                        ));
                        ui.close_menu();
                    }
                });
                ui.separator();
                ui.label("Rowly");
            });
        });
        if let Some(language) = language_requested {
            self.set_language(language);
        }
        if open_requested {
            self.open_csv(ctx);
        }
        if save_requested {
            self.save_csv();
        }
        if calculation_apply_requested {
            self.dispatch_calculation_command(CalculationCommand::Bind);
        }
        if calculation_recalculate_requested {
            self.dispatch_calculation_command(CalculationCommand::Recalculate);
        }
        if calculation_remove_requested {
            self.dispatch_calculation_command(CalculationCommand::Unbind);
        }
        if calculation_show_requested {
            self.dispatch_calculation_command(CalculationCommand::Show);
        }
        if let Some(target) = help_target {
            self.open_help_target(target);
        }
        if let Some(shortcuts) = help_home {
            self.open_help_home(shortcuts);
        }
    }

    // {
    //   責務: [show_toolbar: path・cell reference・編集操作・workspace切替用toolbarを描画する。]
    //   処理: [document状態に応じた操作を有効化し、UI描画後に選択された操作を実行する。]
    //   引数: [self: 入力値・workspace・documentを保持する画面状態。 ctx: toolbar描画先。]
    //   戻り値: [(): toolbar表示とユーザー操作を反映する。],
    //   補足: [Open・Save・Undo・Redoの右側にRegistry由来のkey案内を淡色で表示する。]
    // }
    pub(super) fn show_toolbar(&mut self, ctx: &egui::Context) {
        if self.mode == WorkspaceMode::Help {
            return;
        }
        let mut open_requested = false;
        let mut save_requested = false;
        let mut undo_requested = false;
        let mut redo_requested = false;
        let mut insert_row_requested = false;
        let mut delete_row_requested = false;
        let mut insert_column_requested = false;
        let mut delete_column_requested = false;
        let mut navigate_requested = false;
        let mut apply_code_requested = false;
        let mut project_source_changed = false;
        let previous_project_source = self.project_source_id.clone();
        let previous_mode = self.mode;
        // 借用の衝突を避けるため、編集中の入力欄に使う文字を先に作る
        let path_hint = self.t("toolbar.path_hint");
        let table_editor_label = self.t("toolbar.table_editor");
        let text_editor_label = self.t("toolbar.text_editor");
        let viewer_label = self.t("toolbar.viewer");
        // Alt押下中だけAlt KeyTipsを表示する（Excelと同じ。入力イベントで再描画される）
        let alt_held = ctx.input(|i| i.modifiers.alt);
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(self.t("toolbar.path_label"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.path_input)
                        .hint_text(path_hint.as_str())
                        .desired_width(360.0),
                );
                if let Some(session) = self.project_session.as_ref() {
                    egui::ComboBox::from_id_salt("project_source")
                        .selected_text(
                            self.project_source_id
                                .clone()
                                .unwrap_or_else(|| self.t("toolbar.source")),
                        )
                        .show_ui(ui, |ui| {
                            for source in session
                                .project()
                                .sources
                                .iter()
                                .filter(|source| source.kind == SourceKind::File)
                            {
                                let previous_id = self.project_source_id.clone();
                                ui.selectable_value(
                                    &mut self.project_source_id,
                                    Some(source.id.clone()),
                                    source.id.as_str(),
                                );
                                project_source_changed |= previous_id != self.project_source_id;
                            }
                        });
                }
                if ui
                    .add(
                        egui::Button::new(self.t("toolbar.open"))
                            .shortcut_text(core_key_hint(CoreCommand::Open, alt_held)),
                    )
                    .clicked()
                {
                    open_requested = true;
                }
                if ui
                    .add_enabled(
                        self.document.is_some()
                            && !(self.mode == WorkspaceMode::TextEditor && self.code_buffer_dirty),
                        egui::Button::new(self.t("toolbar.save"))
                            .shortcut_text(core_key_hint(CoreCommand::Save, alt_held)),
                    )
                    .clicked()
                {
                    save_requested = true;
                }
                if self.mode == WorkspaceMode::TextEditor
                    && ui
                        .add_enabled(
                            self.document.is_some(),
                            egui::Button::new(self.t("toolbar.apply_code")),
                        )
                        .clicked()
                {
                    apply_code_requested = true;
                }
                let can_undo = self.document.as_ref().is_some_and(CsvDocument::can_undo);
                let can_redo = self.document.as_ref().is_some_and(CsvDocument::can_redo);
                if ui
                    .add_enabled(
                        can_undo,
                        egui::Button::new(self.t("toolbar.undo"))
                            .shortcut_text(core_key_hint(CoreCommand::Undo, alt_held)),
                    )
                    .clicked()
                {
                    undo_requested = true;
                }
                if ui
                    .add_enabled(
                        can_redo,
                        egui::Button::new(self.t("toolbar.redo"))
                            .shortcut_text(core_key_hint(CoreCommand::Redo, alt_held)),
                    )
                    .clicked()
                {
                    redo_requested = true;
                }
                ui.separator();
                ui.label(self.t("toolbar.cell"));
                let address = ui
                    .add(egui::TextEdit::singleline(&mut self.reference_input).desired_width(58.0));
                if address.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    navigate_requested = true;
                }
                if ui.button(self.t("toolbar.go")).clicked() {
                    navigate_requested = true;
                }
                if self.mode == WorkspaceMode::TableEditor {
                    ui.separator();
                    if ui.button(self.t("toolbar.insert_row")).clicked() {
                        insert_row_requested = true;
                    }
                    if ui.button(self.t("toolbar.delete_row")).clicked() {
                        delete_row_requested = true;
                    }
                    if ui.button(self.t("toolbar.insert_column")).clicked() {
                        insert_column_requested = true;
                    }
                    if ui.button(self.t("toolbar.delete_column")).clicked() {
                        delete_column_requested = true;
                    }
                }
                ui.separator();
                ui.selectable_value(
                    &mut self.mode,
                    WorkspaceMode::TableEditor,
                    table_editor_label,
                );
                ui.selectable_value(&mut self.mode, WorkspaceMode::TextEditor, text_editor_label);
                ui.selectable_value(&mut self.mode, WorkspaceMode::Viewer, viewer_label);
            });
        });
        if open_requested {
            self.open_csv(ctx);
        }
        if project_source_changed && self.project_source_id != previous_project_source {
            if let Some(source_id) = self.project_source_id.clone() {
                self.open_project_source(&source_id, previous_project_source.as_deref(), ctx);
            }
        }
        if save_requested {
            self.save_csv();
        }
        if undo_requested {
            self.undo();
        }
        if redo_requested {
            self.redo();
        }
        if insert_row_requested {
            self.insert_row();
        }
        if delete_row_requested {
            self.delete_row();
        }
        if insert_column_requested {
            self.insert_column();
        }
        if delete_column_requested {
            self.delete_column();
        }
        if insert_row_requested
            || delete_row_requested
            || insert_column_requested
            || delete_column_requested
        {
            if let Some(document) = self.document.as_ref() {
                if let Err(error) = self.calculation_engine.recalculate_all(document) {
                    self.set_status_raw(error.to_string());
                }
            }
        }
        if navigate_requested {
            self.navigate_to_cell();
        }
        if previous_mode != WorkspaceMode::TextEditor
            && self.mode == WorkspaceMode::TextEditor
            && !self.code_buffer_dirty
        {
            self.refresh_code_buffer();
        }
        if apply_code_requested {
            self.apply_code_buffer();
        }
    }
}
