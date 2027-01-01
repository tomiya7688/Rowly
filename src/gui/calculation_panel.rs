use eframe::egui;

use crate::{
    gui::{CalculationCommand, RowlyApp, WorkspaceMode, tr, tr_args},
    process::{
        CellRange, CellRef,
        calculation::{
            CalculationBindingId, CalculationStatus, CalculationTarget, CalculationTrigger,
        },
    },
    rowly_dsl::Statement,
};

/// 要約に式まで表示するために必要な最小の幅（これ未満はセル番地だけ）
const SUMMARY_MIN_WIDTH: f32 = 60.0;

impl RowlyApp {
    // {
    //   責務: [show_calculation_panel: 選択cell/rangeのcalculation式、trigger、依存、結果操作を表示する。]
    //   引数: [self: GUI・CalculationEngine状態。 ui: panel描画先。]
    //   戻り値: [(): 設定操作と状態表示を描画する。]
    // }
    pub(super) fn show_calculation_panel(&mut self, ui: &mut egui::Ui) {
        let expression_target = self.sync_calculation_editor_target();
        if !self.calculation_panel_expanded {
            return;
        }
        let selected_range = self.selected_calculation_range();
        let language = self.language;
        let mut apply_requested = false;
        let mut recalculate_requested = false;
        let mut remove_requested = false;
        let mut show_raw_csv_requested = false;
        let raw_csv_value = self
            .document
            .as_ref()
            .and_then(|document| document.cell_ref(expression_target))
            .unwrap_or("");
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(tr_args(
                    language,
                    "calc.title",
                    &[("range", &selected_range.to_string())],
                ));
                if ui.button(tr(language, "calc.collapse")).clicked() {
                    self.calculation_panel_expanded = false;
                }
            });
            ui.label(tr_args(
                language,
                "calc.raw_value",
                &[
                    ("cell", &expression_target.to_string()),
                    ("value", raw_csv_value),
                ],
            ));
            if ui.button(tr(language, "calc.open_raw")).clicked() {
                show_raw_csv_requested = true;
            }
            ui.horizontal(|ui| {
                ui.label(tr(language, "calc.expression"));
                let expression_response = ui.add(
                    egui::TextEdit::singleline(&mut self.calculation_expression)
                        .hint_text("CellValue(\"A1\") * Integer(2)")
                        .desired_width(300.0),
                );
                let (apply_shortcut, recalculate_shortcut, remove_shortcut) = ui.input(|input| {
                    let command = input.modifiers.command;
                    (
                        command && input.key_pressed(egui::Key::Enter),
                        input.key_pressed(egui::Key::F9),
                        command && input.modifiers.shift && input.key_pressed(egui::Key::K),
                    )
                });
                if expression_response.has_focus() && apply_shortcut {
                    apply_requested = true;
                }
                if expression_response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                {
                    apply_requested = true;
                }
                if expression_response.has_focus() && recalculate_shortcut {
                    recalculate_requested = true;
                }
                if expression_response.has_focus() && remove_shortcut {
                    remove_requested = true;
                }
                egui::ComboBox::from_id_salt("calculation_trigger")
                    .selected_text(match self.calculation_trigger {
                        CalculationTrigger::DependencyChange => tr(language, "calc.trigger_auto"),
                        CalculationTrigger::Manual => tr(language, "calc.trigger_manual"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.calculation_trigger,
                            CalculationTrigger::DependencyChange,
                            tr(language, "calc.trigger_auto"),
                        );
                        ui.selectable_value(
                            &mut self.calculation_trigger,
                            CalculationTrigger::Manual,
                            tr(language, "calc.trigger_manual"),
                        );
                    });
                if ui.button(tr(language, "calc.apply")).clicked() {
                    apply_requested = true;
                }
                if ui.button(tr(language, "calc.recalculate")).clicked() {
                    recalculate_requested = true;
                }
                if ui.button(tr(language, "calc.remove")).clicked() {
                    remove_requested = true;
                }
            });
            let binding_id = CalculationBindingId::new(format!("dsl:{expression_target}")).ok();
            if let Some(result) = binding_id
                .as_ref()
                .and_then(|binding_id| self.calculation_engine.result(binding_id))
            {
                ui.label(match &result.status {
                    CalculationStatus::Evaluated => tr_args(
                        language,
                        "calc.result",
                        &[("value", result.value.as_deref().unwrap_or(""))],
                    ),
                    CalculationStatus::Pending => tr(language, "calc.result_pending"),
                    CalculationStatus::Stale => tr_args(
                        language,
                        "calc.result_stale",
                        &[("value", result.value.as_deref().unwrap_or(""))],
                    ),
                    CalculationStatus::Error(error) => {
                        tr_args(language, "calc.error", &[("error", &error.to_string())])
                    }
                });
            }
            let dependencies = binding_id
                .as_ref()
                .and_then(|id| self.calculation_engine.binding(id))
                .map(|binding| {
                    binding
                        .dependencies()
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                });
            if let Some(dependencies) = dependencies {
                ui.label(tr_args(
                    language,
                    "calc.dependencies",
                    &[("dependencies", &dependencies)],
                ));
            }
            if self.project_session.is_none() {
                ui.weak(tr(language, "calc.csv_only_note"));
            }
        });
        if apply_requested {
            self.dispatch_calculation_command(CalculationCommand::Bind);
        }
        if recalculate_requested {
            self.dispatch_calculation_command(CalculationCommand::Recalculate);
        }
        if remove_requested {
            self.dispatch_calculation_command(CalculationCommand::Unbind);
        }
        if show_raw_csv_requested {
            if !self.code_buffer_dirty {
                self.refresh_code_buffer();
            }
            self.mode = WorkspaceMode::TextEditor;
            self.set_status(
                "calc.status.raw_shown",
                &[("cell", &expression_target.to_string())],
            );
        }
    }

    // {
    //   責務: [sync_calculation_editor_target: 選択セルが変わったら、入力中の式とtriggerを読み直す。]
    //   処理: [選択rangeの先頭セルのBindingを探し、有れば式とtriggerを、無ければ空と既定値を設定する。]
    //   引数: [self: GUI・CalculationEngine状態。]
    //   戻り値: [CellRef: 式の対象となるセル。]
    // }
    fn sync_calculation_editor_target(&mut self) -> CellRef {
        let expression_target = self.selected_calculation_range().start();
        if self.calculation_editor_target != Some(expression_target) {
            self.calculation_editor_target = Some(expression_target);
            let binding_id = CalculationBindingId::new(format!("dsl:{expression_target}")).ok();
            if let Some(binding) = binding_id
                .as_ref()
                .and_then(|binding_id| self.calculation_engine.binding(binding_id))
            {
                self.calculation_expression = binding.expression().to_dsl_source();
                self.calculation_trigger = binding.trigger();
            } else {
                self.calculation_expression.clear();
                self.calculation_trigger = CalculationTrigger::DependencyChange;
            }
        }
        expression_target
    }

    // {
    //   責務: [show_calculation_summary: 計算パネルが閉じている間、選択セルと式の要約を表ツールバーの行に描く。]
    //   処理: [展開中は何もしない。開くボタンは右詰め。要約は残りの幅で省略表示し、幅がわずかならセル番地だけを表示する（全文はhover）。要約か開くボタンを押すと展開する。]
    //   引数: [self: GUI状態。 ui: ツールバーの行。]
    //   戻り値: [(): 要約とボタンを描画する。]
    // }
    pub(super) fn show_calculation_summary(&mut self, ui: &mut egui::Ui) {
        if self.calculation_panel_expanded {
            return;
        }
        let target = self.sync_calculation_editor_target();
        let language = self.language;
        let expression = if self.calculation_expression.is_empty() {
            tr(language, "calc.none")
        } else {
            self.calculation_expression.clone()
        };
        let full = format!("{target}: {expression}");
        // 開くボタンを右端に固定し、要約は残りの幅で切り詰めて欠けを防ぐ
        let clicked = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let open = ui.button(tr(language, "calc.expand"));
                let summary = ui
                    .with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // 行が埋まっている場合は番地だけにし、次の行へ送らない
                        let shown = if ui.available_width() < SUMMARY_MIN_WIDTH {
                            target.to_string()
                        } else {
                            full.clone()
                        };
                        ui.add(
                            egui::Label::new(shown)
                                .truncate()
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text(full.as_str())
                    })
                    .inner;
                open.clicked() || summary.clicked()
            })
            .inner;
        if clicked {
            self.calculation_panel_expanded = true;
        }
    }

    // {
    //   責務: [dispatch_calculation_command: 登録済みCalculation commandをGUI操作へ対応付ける。]
    //   引数: [command: 登録一覧から選択したCalculation command。]
    //   戻り値: [(): 指定commandを実行する。]
    // }
    pub(super) fn dispatch_calculation_command(&mut self, command: CalculationCommand) {
        match command {
            CalculationCommand::Bind => {
                if self.apply_calculation_expression() {
                    self.calculation_bindings_dirty = true;
                }
            }
            CalculationCommand::Unbind => self.remove_calculation_binding(),
            CalculationCommand::Recalculate => self.recalculate_calculations(),
            CalculationCommand::Show => {
                self.mode = WorkspaceMode::TableEditor;
                self.set_status("calc.status.editor_shown", &[]);
            }
        }
    }

    // {
    //   責務: [dispatch_calculation_command_id: stable IDから登録済みCalculation commandを解決して実行する。]
    //   引数: [command_id: 登録済みCalculation command ID。]
    //   戻り値: [(): 指定commandを実行し、未知IDはstatusへ表示する。]
    // }
    pub fn dispatch_calculation_command_id(&mut self, command_id: &str) {
        if let Some(command) = CalculationCommand::from_id(command_id) {
            self.dispatch_calculation_command(command);
        } else {
            self.set_status("calc.status.unknown_command", &[("command", command_id)]);
        }
    }

    // {
    //   責務: [handle_calculation_shortcuts: Table Editor用のcalculation keyboard shortcutを処理する。]
    //   引数: [self: GUI操作対象。 ctx: shortcutとkeyboard focusの参照元。]
    //   戻り値: [(): shortcutに対応するstable commandをdispatchする。]
    // }
    pub(super) fn handle_calculation_shortcuts(&mut self, ctx: &egui::Context) {
        if self.mode != WorkspaceMode::TableEditor
            || ctx.wants_keyboard_input()
            || self.transform_panel.is_some()
        {
            return;
        }
        let (bind, unbind, recalculate, show) = ctx.input(|input| {
            let command = input.modifiers.command;
            (
                command && input.key_pressed(egui::Key::Enter),
                command && input.modifiers.shift && input.key_pressed(egui::Key::K),
                input.key_pressed(egui::Key::F9),
                command && input.modifiers.shift && input.key_pressed(egui::Key::F),
            )
        });
        if bind {
            self.dispatch_calculation_command(CalculationCommand::Bind);
        } else if unbind {
            self.dispatch_calculation_command(CalculationCommand::Unbind);
        } else if recalculate {
            self.dispatch_calculation_command(CalculationCommand::Recalculate);
        } else if show {
            self.dispatch_calculation_command(CalculationCommand::Show);
        }
    }

    // {
    //   責務: [recalculate_calculations: 開いているdocumentの全Bindingを再評価する。]
    //   戻り値: [(): 結果またはerrorをstatusへ表示する。]
    // }
    fn recalculate_calculations(&mut self) {
        if let Some(document) = self.document.as_ref() {
            match self.calculation_engine.recalculate_all(document) {
                Ok(_) => self.set_status("calc.status.recalculated", &[]),
                Err(error) => self.set_status_raw(error.to_string()),
            }
        }
    }

    // {
    //   責務: [remove_calculation_binding: 選択cell/rangeに属するBindingを解除する。]
    //   戻り値: [(): 削除結果をstatusとproject config dirty stateへ反映する。]
    // }
    fn remove_calculation_binding(&mut self) {
        let selected_range = self.selected_calculation_range();
        let target = if self.selection == self.selection_anchor {
            CalculationTarget::Cell(self.selection)
        } else {
            CalculationTarget::Range(selected_range)
        };
        if self.guard_user_defined_calculation_target(target) {
            return;
        }
        let mut staged_engine = self.calculation_engine.clone();
        let result = selected_range
            .iter()
            .try_fold(false, |removed_any, target| {
                let binding_id = CalculationBindingId::new(format!("dsl:{target}"))
                    .map_err(|error| error.to_string())?;
                staged_engine
                    .remove_binding(&binding_id)
                    .map(|removed| removed_any || removed)
                    .map_err(|error| error.to_string())
            });
        match result {
            Ok(true) => {
                self.calculation_engine = staged_engine;
                self.calculation_bindings_dirty = true;
                self.set_status(
                    "calc.status.removed",
                    &[("range", &selected_range.to_string())],
                );
            }
            Ok(false) => {
                self.set_status(
                    "calc.status.none",
                    &[("range", &selected_range.to_string())],
                );
            }
            Err(error) => self.set_status_raw(error),
        }
    }

    // {
    //   責務: [apply_calculation_expression: 入力式を選択cell/rangeへ安全なDSL経由で適用する。]
    //   戻り値: [bool: Bindingの登録と再計算に成功した場合はtrue。]
    // }
    fn apply_calculation_expression(&mut self) -> bool {
        let trigger = match self.calculation_trigger {
            CalculationTrigger::DependencyChange => "DependencyChange",
            CalculationTrigger::Manual => "Manual",
        };
        let selected_range = self.selected_calculation_range();
        let target_kind = if self.selection == self.selection_anchor {
            "Cell"
        } else {
            "Range"
        };
        let calculation_target = if self.selection == self.selection_anchor {
            CalculationTarget::Cell(self.selection)
        } else {
            CalculationTarget::Range(selected_range)
        };
        if self.guard_user_defined_calculation_target(calculation_target) {
            return false;
        }
        let target_address = if target_kind == "Cell" {
            self.selection.to_string()
        } else {
            selected_range.to_string()
        };
        let source = format!(
            "SET This.Worksheet.Editor.{target_kind}(\"{target_address}\").Calculation.Expression = {}\nSET This.Worksheet.Editor.{target_kind}(\"{target_address}\").Calculation.Trigger = {}",
            self.calculation_expression, trigger
        );
        let program = match crate::rowly_dsl::parse(&source) {
            Ok(program) => program,
            Err(error) => {
                self.set_status_raw(error.to_string());
                return false;
            }
        };
        let has_only_expected_binding_statements = matches!(
            program.statements(),
            [
                Statement::SetCalculationExpression {
                    target: expression_target,
                    ..
                },
                Statement::SetCalculationTrigger {
                    target: trigger_target,
                    trigger: parsed_trigger,
                },
            ] if expression_target == &calculation_target
                && trigger_target == &calculation_target
                && *parsed_trigger == self.calculation_trigger
        );
        if !program.classes().is_empty()
            || !program.functions().is_empty()
            || !has_only_expected_binding_statements
        {
            self.set_status("calc.status.single_binding", &[]);
            return false;
        }
        let Some(document) = self.document.as_mut() else {
            return false;
        };
        let mut staged_engine = self.calculation_engine.clone();
        match crate::rowly_dsl::execute_with_calculation_engine(
            &program,
            document,
            &mut staged_engine,
        ) {
            Ok(_) => {
                self.calculation_engine = staged_engine;
                self.calculation_bindings_dirty = true;
                match self.calculation_engine.recalculate_all(document) {
                    Ok(_) => {
                        self.set_status(
                            "calc.status.applied",
                            &[("range", &selected_range.to_string())],
                        );
                    }
                    Err(error) => self.set_status_raw(error.to_string()),
                }
                true
            }
            Err(error) => {
                self.set_status_raw(error.to_string());
                false
            }
        }
    }

    // {
    //   責務: [selected_calculation_range: anchorとselectionを含む矩形rangeを返す。]
    //   戻り値: [CellRange: selectionの向きに依存しない正規化range。]
    // }
    pub(super) fn selected_calculation_range(&self) -> CellRange {
        CellRange::new(self.selection_anchor, self.selection)
    }

    fn guard_user_defined_calculation_target(&mut self, target: CalculationTarget) -> bool {
        let result = match (&self.project_session, self.project_source_id.as_deref()) {
            (Some(session), Some(source_id)) => {
                session.user_defines_calculation_binding(source_id, target)
            }
            _ => return false,
        };
        match result {
            Ok(false) => false,
            Ok(true) => {
                self.set_status("calc.status.managed_by_user_rly", &[]);
                true
            }
            Err(error) => {
                self.set_status_raw(error.to_string());
                true
            }
        }
    }
}
