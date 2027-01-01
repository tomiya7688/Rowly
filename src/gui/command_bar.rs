use eframe::egui;

use crate::gui_commands::{CoreCommand, LayoutCommand, core_command_text, core_key_hint};
use crate::project::SourceKind;

use super::{
    ALL_LANGUAGES, CalculationCommand, CsvDocument, HelpDocument, HelpTarget, Language, RowlyApp,
    WorkspaceMode,
};

impl RowlyApp {
    // {
    //   責務: [show_menu: file・edit・help menuを描画し、選択操作を実行する。]
    //   処理: [menu actionを記録してUI描画後に検索・置換・file系command・undo・redo・help遷移を呼ぶ。]
    //   引数: [self: 表示状態と操作対象document。 ctx: menu描画先。]
    //   戻り値: [(): menu表示と選択された操作を反映する。],
    //   補足: [Open・Save・Undo・Redo・Historyの右側にRegistry由来のshortcutを常に、Alt KeyTipsをAlt押下中とKeyTips mode中だけ淡色で表示する。]
    // }
    pub(super) fn show_menu(&mut self, ctx: &egui::Context) {
        // Alt押下中とKeyTips mode中だけAlt KeyTipsを表示する（入力イベントで再描画される）
        let alt_held = ctx.input(|i| i.modifiers.alt) || self.keytips.is_active();
        let mut file_command = None;
        let mut search_command = None;
        let mut layout_command = None;
        let mut calculation_apply_requested = false;
        let mut calculation_recalculate_requested = false;
        let mut calculation_remove_requested = false;
        let mut calculation_show_requested = false;
        let mut help_target = None;
        let mut help_home = None;
        let mut data_command = None;
        let mut language_requested: Option<Language> = None;
        egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Rowly").strong());
                ui.separator();
                ui.menu_button(self.t("menu.file"), |ui| {
                    let can_save = self.document.is_some() && !self.code_buffer_dirty;
                    for (command, key, enabled) in [
                        (CoreCommand::NewCsv, "menu.file.new_csv", true),
                        (CoreCommand::NewProject, "menu.file.new_project", true),
                        (CoreCommand::Open, "menu.file.open", true),
                        (CoreCommand::Save, "menu.file.save", can_save),
                        (CoreCommand::SaveAs, "menu.file.save_as", can_save),
                        (CoreCommand::SaveCopy, "menu.file.save_copy", can_save),
                    ] {
                        if ui
                            .add_enabled(
                                enabled,
                                egui::Button::new(self.t(key))
                                    .shortcut_text(core_key_hint(command, alt_held)),
                            )
                            .clicked()
                        {
                            file_command = Some(command);
                            ui.close_menu();
                        }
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
                    search_command = self.search_menu_items(ui, ctx, alt_held);
                    // データ整形（正本CSVを書き換える操作。表示の操作とは分ける）
                    let can_transform = self.document.is_some()
                        && !self.code_buffer_dirty
                        && self.mode == WorkspaceMode::TableEditor;
                    ui.menu_button(self.t("menu.edit.data"), |ui| {
                        for command in [
                            CoreCommand::ApplyViewOrder,
                            CoreCommand::TrimText,
                            CoreCommand::ChangeCase,
                            CoreCommand::SplitColumn,
                            CoreCommand::CombineColumns,
                            CoreCommand::RemoveDuplicates,
                        ] {
                            let name = core_command_text(self.language, command).name;
                            if ui
                                .add_enabled(
                                    can_transform,
                                    egui::Button::new(name)
                                        .shortcut_text(core_key_hint(command, alt_held)),
                                )
                                .clicked()
                            {
                                data_command = Some(command);
                                ui.close_menu();
                            }
                        }
                    });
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
                    // 全列の折り返し（Registryのview.wrap_allと同じ操作）
                    if ui
                        .add_enabled(
                            self.document.is_some(),
                            egui::Button::new(self.t("table.wrap.all"))
                                .selected(self.view.layout().wrap_all())
                                .shortcut_text(core_key_hint(CoreCommand::WrapAll, alt_held)),
                        )
                        .clicked()
                    {
                        self.view.layout_mut().toggle_all();
                        ui.close_menu();
                    }
                    // 列のレイアウト（Registryのview.*と同じ操作。Viewモードだけで使える）
                    ui.menu_button(self.t("view.layout.group"), |ui| {
                        let usable = self.mode == WorkspaceMode::Viewer && self.document.is_some();
                        if self.mode != WorkspaceMode::Viewer {
                            ui.label(self.t("view.layout.only_view"));
                        }
                        for command in LayoutCommand::ALL {
                            let core = CoreCommand::Layout(command);
                            let name = core_command_text(self.language, core).name;
                            if ui
                                .add_enabled(
                                    usable,
                                    egui::Button::new(name)
                                        .shortcut_text(core_key_hint(core, alt_held)),
                                )
                                .clicked()
                            {
                                layout_command = Some(core);
                                ui.close_menu();
                            }
                        }
                    });
                    // ビューアー表示への切り替え（上部の切り替えは表・テキストの2つだけにしたため、ここから開く）
                    if ui
                        .selectable_label(
                            self.mode == WorkspaceMode::Viewer,
                            self.t("toolbar.viewer"),
                        )
                        .clicked()
                    {
                        if self.mode != WorkspaceMode::Help {
                            self.mode = WorkspaceMode::Viewer;
                        }
                        ui.close_menu();
                    }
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
            });
        });
        if let Some(language) = language_requested {
            self.set_language(language);
        }
        if let Some(command) = search_command {
            self.run_command(ctx, command);
        }
        if let Some(command) = data_command {
            self.run_command(ctx, command);
        }
        if let Some(command) = layout_command {
            self.run_command(ctx, command);
        }
        if let Some(command) = file_command {
            self.run_file_command(ctx, command);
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
    //   責務: [show_toolbar: パス欄・開く・保存・元に戻す・やり直し・モード切り替えの1行だけを描画する。]
    //   処理: [document状態に応じた操作を有効化し、UI描画後に選択された操作を実行する。セル番地と行列の挿入削除は表ツールバーが受け持つ。]
    //   引数: [self: 入力値・workspace・documentを保持する画面状態。 ctx: toolbar描画先。]
    //   戻り値: [(): toolbar表示とユーザー操作を反映する。],
    //   補足: [ボタンにはショートカット文字を出さず、ツールタイプにだけRegistry由来のkey案内を出す。]
    // }
    pub(super) fn show_toolbar(&mut self, ctx: &egui::Context) {
        if self.mode == WorkspaceMode::Help {
            return;
        }
        let mut open_requested = false;
        let mut save_requested = false;
        let mut undo_requested = false;
        let mut redo_requested = false;
        let mut apply_code_requested = false;
        let mut project_source_changed = false;
        let previous_project_source = self.project_source_id.clone();
        let previous_mode = self.mode;
        // 借用の衝突を避けるため、編集中の入力欄に使う文字を先に作る
        let path_hint = self.t("toolbar.path_hint");
        let table_editor_label = self.t("toolbar.table_editor");
        let text_editor_label = self.t("toolbar.text_editor");
        // Alt押下中とKeyTips mode中だけAlt KeyTipsを表示する（入力イベントで再描画される）
        let alt_held = ctx.input(|i| i.modifiers.alt) || self.keytips.is_active();
        // パス欄以外の部品が使う幅の目安。残りをパス欄へ割り当てる
        let reserved_width = if self.mode == WorkspaceMode::TextEditor {
            700.0
        } else {
            580.0
        } + if self.project_session.is_some() {
            120.0
        } else {
            0.0
        };
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let path_width = (ui.available_width() - reserved_width).max(120.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.path_input)
                        .hint_text(path_hint.as_str())
                        .desired_width(path_width),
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
                    .button(self.t("toolbar.open"))
                    .on_hover_text(core_key_hint(CoreCommand::Open, alt_held))
                    .clicked()
                {
                    open_requested = true;
                }
                if ui
                    .add_enabled(
                        self.document.is_some() && !self.code_buffer_dirty,
                        egui::Button::new(self.t("toolbar.save")),
                    )
                    .on_hover_text(core_key_hint(CoreCommand::Save, alt_held))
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
                    .add_enabled(can_undo, egui::Button::new(self.t("toolbar.undo")))
                    .on_hover_text(core_key_hint(CoreCommand::Undo, alt_held))
                    .clicked()
                {
                    undo_requested = true;
                }
                if ui
                    .add_enabled(can_redo, egui::Button::new(self.t("toolbar.redo")))
                    .on_hover_text(core_key_hint(CoreCommand::Redo, alt_held))
                    .clicked()
                {
                    redo_requested = true;
                }
                ui.separator();
                // 表とテキストのどちらか一方を選ぶ分割ボタン（隙間なしで並べる）
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.selectable_value(
                        &mut self.mode,
                        WorkspaceMode::TableEditor,
                        table_editor_label,
                    );
                    ui.selectable_value(
                        &mut self.mode,
                        WorkspaceMode::TextEditor,
                        text_editor_label,
                    );
                });
            });
        });
        if open_requested {
            self.run_file_command(ctx, CoreCommand::Open);
        }
        if project_source_changed && self.project_source_id != previous_project_source {
            if let Some(source_id) = self.project_source_id.clone() {
                self.open_project_source(&source_id, previous_project_source.as_deref(), ctx);
            }
        }
        if save_requested {
            self.run_file_command(ctx, CoreCommand::Save);
        }
        if undo_requested {
            self.undo();
        }
        if redo_requested {
            self.redo();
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
