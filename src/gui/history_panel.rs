use eframe::egui;

use super::{RowlyApp, StatusMessage};

impl RowlyApp {
    // {
    //   責務: [show_history_panel: 操作履歴を新しい順に並べた右上の浮かぶwindowを描画し、選んだ時点へ戻す・進む。]
    //   処理: [windowが開いている間だけundo_historyとredo_historyを一覧し、「ここへ戻す」「ここへ進む」が押された位置を描画後に復元する。表の幅は変えない。]
    //   引数: [self: documentとwindow開閉状態を持つ画面状態。 ctx: window描画先。]
    //   戻り値: [(): windowを描画し、復元操作があればdocumentへ反映する。]
    // }
    pub(super) fn show_history_panel(&mut self, ctx: &egui::Context) {
        if !self.history_panel_open {
            return;
        }
        let mut restore_position = None;
        let mut advance_position = None;
        let mut close_requested = false;
        egui::Window::new(self.t("history.title"))
            .id(egui::Id::new("history_panel"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-8.0, 40.0))
            .title_bar(false)
            .resizable(true)
            .default_width(260.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(self.t("history.title"));
                    if ui.button(self.t("history.close")).clicked() {
                        close_requested = true;
                    }
                });
                ui.separator();
                let entries = self
                    .document
                    .as_ref()
                    .map(|document| document.undo_history())
                    .unwrap_or_default();
                let redo_entries = self
                    .document
                    .as_ref()
                    .map(|document| document.redo_history())
                    .unwrap_or_default();
                if entries.is_empty() && redo_entries.is_empty() {
                    ui.label(self.t("history.empty"));
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for entry in &entries {
                        ui.horizontal(|ui| {
                            ui.label(self.t_args(
                                "history.entry",
                                &[
                                    ("label", entry.label),
                                    ("count", &entry.changed_count.to_string()),
                                ],
                            ));
                            // position 0は現在の状態なので、戻す操作は不要
                            if ui
                                .add_enabled(
                                    entry.position > 0,
                                    egui::Button::new(self.t("history.restore")),
                                )
                                .clicked()
                            {
                                restore_position = Some(entry.position);
                            }
                        });
                    }
                    // 戻り先より新しい操作（Redo側）を薄く表示する
                    for entry in &redo_entries {
                        ui.horizontal(|ui| {
                            ui.add_enabled(
                                false,
                                egui::Label::new(self.t_args(
                                    "history.entry",
                                    &[
                                        ("label", entry.label),
                                        ("count", &entry.changed_count.to_string()),
                                    ],
                                )),
                            );
                            if ui.button(self.t("history.advance")).clicked() {
                                advance_position = Some(entry.position);
                            }
                        });
                    }
                });
            });
        if close_requested {
            self.history_panel_open = false;
        }
        if let Some(position) = restore_position {
            self.restore_history(position);
        }
        if let Some(position) = advance_position {
            self.advance_history(position);
        }
    }

    // {
    //   責務: [advance_history: 履歴の時点へ既存のredoを繰り返して進み、selectionとstatusを更新する。]
    //   処理: [CsvDocument::advance_history_position_with_calculationを呼び、変更があれば再計算してselectionをclampする。]
    //   引数: [self: document・selection・statusを持つ画面状態。 position: 進めるredo回数。]
    //   戻り値: [(): 結果をstatus・selection・editing stateへ反映する。]
    // }
    pub(super) fn advance_history(&mut self, position: usize) {
        let before = self.calculation_engine.clone();
        let result = self.document.as_mut().map(|document| {
            document
                .advance_history_position_with_calculation(position, &mut self.calculation_engine)
        });
        match result {
            Some(Ok(steps)) => {
                self.status = match self.refresh_calculation(&before) {
                    Err(message) => StatusMessage::raw(message),
                    Ok(()) => {
                        StatusMessage::new("history.advanced", &[("steps", &steps.to_string())])
                    }
                };
                self.clamp_selection();
            }
            Some(Err(error)) => self.set_status_raw(error.to_string()),
            None => {}
        }
        self.editing = false;
    }

    // {
    //   責務: [restore_history: 履歴の時点へ既存のundoを繰り返して戻し、selectionとstatusを更新する。]
    //   処理: [CsvDocument::restore_history_position_with_calculationを呼び、変更があれば再計算してselectionをclampする。]
    //   引数: [self: document・selection・statusを持つ画面状態。 position: 戻すundo回数。]
    //   戻り値: [(): 復元結果をstatus・selection・editing stateへ反映する。]
    // }
    pub(super) fn restore_history(&mut self, position: usize) {
        let before = self.calculation_engine.clone();
        let result = self.document.as_mut().map(|document| {
            document
                .restore_history_position_with_calculation(position, &mut self.calculation_engine)
        });
        match result {
            Some(Ok(steps)) => {
                self.status = match self.refresh_calculation(&before) {
                    Err(message) => StatusMessage::raw(message),
                    Ok(()) => {
                        StatusMessage::new("history.restored", &[("steps", &steps.to_string())])
                    }
                };
                self.clamp_selection();
            }
            Some(Err(error)) => self.set_status_raw(error.to_string()),
            None => {}
        }
        self.editing = false;
    }
}
