use eframe::egui;

use crate::process::{CellRange, PasteFormat, display_settings::ResolvedDisplay};

use super::RowlyApp;

impl RowlyApp {
    // {
    //   責務: [copy_selected_csv_values: 選択範囲のCSV値をclipboardへコピーする。],
    //   処理: [process層で範囲をTSVへ変換し、eguiのclipboard出力へ渡す。],
    //   引数: [self: documentと選択範囲を持つ画面状態, ctx: clipboard出力先。],
    //   戻り値: [(): コピー失敗時は理由をstatusへ表示する。]
    // }
    pub(super) fn copy_selected_csv_values(&mut self, ctx: &egui::Context) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let selected_range = CellRange::new(self.selection_anchor, self.selection);
        match document.copy_range_tsv(selected_range) {
            Ok(text) => ctx.copy_text(text),
            Err(error) => {
                self.set_status("clipboard.copy_failed", &[("error", &error.to_string())]);
            }
        }
    }

    // {
    //   責務: [paste_csv_values: clipboardのCSV値を貼り付け、依存する計算結果を更新する。],
    //   処理: [process層で一括適用し、変更cellの再計算とCode表示の同期を行う。],
    //   引数: [self: documentと現在cellを持つ画面状態, text: clipboardのTSV文字列。],
    //   戻り値: [(): 貼り付けまたは再計算の結果をstatusへ表示する。],
    //   副作用: [成功時にCSV値を編集する。未適用のCode編集がある場合は貼り付けを拒否する。]
    // }
    pub(super) fn paste_csv_values(&mut self, text: &str) {
        self.paste_csv_values_as(text, PasteFormat::Raw);
    }

    // {
    //   責務: [paste_csv_values_as: 形式を選んでclipboardのCSV値を貼り付け、依存する計算結果を更新する。],
    //   処理: [Displayedでは貼り付け先の列の表示設定を解決してprocess層へ渡し、一括適用後に変更cellを再計算する。],
    //   引数: [self: documentと現在cellを持つ画面状態, text: clipboardのTSV文字列, format: 書き込む値の形式。],
    //   戻り値: [(): 貼り付けまたは再計算の結果をstatusへ表示する。],
    //   副作用: [成功時にCSV値を編集し、全変更を1回のUndo単位にする。未適用のCode編集がある場合は拒否する。]
    // }
    pub(super) fn paste_csv_values_as(&mut self, text: &str, format: PasteFormat) {
        if self.code_buffer_dirty {
            self.set_status("clipboard.apply_code_first", &[]);
            return;
        }
        let display = self.resolved_paste_display_for(format);
        let Some(document) = self.document.as_mut() else {
            return;
        };
        let changed_cells =
            match document.paste_tsv_formatted(self.selection, text, format, display.as_ref()) {
                Ok(cells) if !cells.is_empty() => cells,
                Ok(_) => {
                    self.set_status("clipboard.no_change", &[]);
                    return;
                }
                Err(error) => {
                    self.set_status("error.paste_failed", &[("error", &error.to_string())]);
                    return;
                }
            };

        // Bindingの定義は変更せず、CSV値に依存する結果だけを再評価する。
        match self
            .calculation_engine
            .recalculate_for_changes(document, changed_cells)
        {
            Ok(_) => self.set_status("clipboard.pasted", &[]),
            Err(error) => self.set_status("error.paste_failed", &[("error", &error.to_string())]),
        }
        self.refresh_code_buffer();
    }

    // {
    //   責務: [resolved_paste_display: 表示どおりの貼り付けに使う、現在のCSVへ解決した表示設定を返す。],
    //   処理: [Displayedでprojectのsource設定がある時だけ、1行目を見出しとして表示設定を解決する。],
    //   引数: [self: documentとproject sessionを持つ画面状態, format: 貼り付けの形式。],
    //   戻り値: [Option<ResolvedDisplay>: Rawや設定なしではNone（その場合は値をそのまま書く）。]
    // }
    pub(super) fn resolved_paste_display_for(
        &self,
        format: PasteFormat,
    ) -> Option<ResolvedDisplay> {
        if format != PasteFormat::Displayed {
            return None;
        }
        let document = self.document.as_ref()?;
        let session = self.project_session.as_ref()?;
        let source_id = self.project_source_id.as_deref()?;
        let settings = session.display_settings(source_id).ok()?;
        let headers = document.rows().next()?.to_vec();
        Some(settings.resolve(&headers))
    }
}
