use eframe::egui;

use super::RowlyApp;

impl RowlyApp {
    // {
    //   責務: [show_history_panel: 操作履歴を新しい順に並べた右側panelを描画し、選んだ時点へ戻す。]
    //   処理: [panelが開いている間だけundo_historyを一覧し、「ここへ戻す」が押された位置を描画後に復元する。]
    //   引数: [self: documentとpanel開閉状態を持つ画面状態。 ctx: panel描画先。]
    //   戻り値: [(): panelを描画し、復元操作があればdocumentへ反映する。]
    // }
    pub(super) fn show_history_panel(&mut self, ctx: &egui::Context) {
        if !self.history_panel_open {
            return;
        }
        let mut restore_position = None;
        let mut close_requested = false;
        egui::SidePanel::right("history_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("履歴");
                if ui.button("閉じる").clicked() {
                    close_requested = true;
                }
            });
            ui.separator();
            let entries = self
                .document
                .as_ref()
                .map(|document| document.undo_history())
                .unwrap_or_default();
            if entries.is_empty() {
                ui.label("操作履歴はありません。");
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for entry in &entries {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}（{}件）", entry.label, entry.changed_count));
                        // position 0は現在の状態なので、戻す操作は不要
                        if ui
                            .add_enabled(entry.position > 0, egui::Button::new("ここへ戻す"))
                            .clicked()
                        {
                            restore_position = Some(entry.position);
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
    }

    // {
    //   責務: [restore_history: 履歴の時点へ既存のundoを繰り返して戻し、selectionとstatusを更新する。]
    //   処理: [CsvDocument::restore_history_positionを呼び、変更があれば再計算してselectionをclampする。]
    //   引数: [self: document・selection・statusを持つ画面状態。 position: 戻すundo回数。]
    //   戻り値: [(): 復元結果をstatus・selection・editing stateへ反映する。]
    // }
    pub(super) fn restore_history(&mut self, position: usize) {
        match self
            .document
            .as_mut()
            .map(|document| document.restore_history_position(position))
        {
            Some(Ok(steps)) => {
                self.status = match self
                    .document
                    .as_ref()
                    .map(|document| self.calculation_engine.recalculate_all(document))
                {
                    Some(Err(error)) => error.to_string(),
                    _ => format!("{steps}段戻しました"),
                };
                self.clamp_selection();
            }
            Some(Err(error)) => self.status = error.to_string(),
            None => {}
        }
        self.editing = false;
    }
}
