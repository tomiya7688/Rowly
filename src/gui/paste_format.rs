use eframe::egui;

use crate::process::PasteFormat;

use super::RowlyApp;

// {
//   責務: [PasteFormatDialog: 形式を選んで貼り付ける確認画面の状態を保持する。],
//   フィールド: [text: 貼り付けるclipboardのTSV文字列。 format: 選択中の形式。]
// }
#[derive(Clone, Debug)]
pub(super) struct PasteFormatDialog {
    text: String,
    format: PasteFormat,
}

impl RowlyApp {
    // {
    //   責務: [request_paste_format: 「形式を選んで貼り付け」の開始を要求する。],
    //   処理: [clipboardの文字をOSへ要求し、次に届く貼り付けイベントを確認画面へ回す印を立てる。],
    //   引数: [self: 画面状態, ctx: 貼り付け要求の送信先。],
    //   戻り値: [(): なし。],
    //   副作用: [paste_format_waitingを真にし、viewportへ貼り付け要求を送る。]
    // }
    pub(super) fn request_paste_format(&mut self, ctx: &egui::Context) {
        if self.document.is_none() || self.code_buffer_dirty {
            return;
        }
        // ViewはCSVへ書き込まないため、形式を選ぶ貼り付けも拒否する
        if self.mode == super::WorkspaceMode::Viewer {
            self.set_status("view.layout.paste_refused", &[]);
            return;
        }
        self.paste_format_waiting = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }

    // {
    //   責務: [route_paste_text: 貼り付けイベントを、通常の貼り付けか形式選択の確認画面かへ振り分ける。],
    //   処理: [Shiftを押した貼り付け（Ctrl+Shift+V）か、メニューからの要求待ちなら確認画面を開く。それ以外は既定の生の値の貼り付けを行う。],
    //   引数: [self: 画面状態, text: clipboardのTSV文字列, shift: Shiftが押されているか。],
    //   戻り値: [(): なし。],
    //   副作用: [確認画面を開く、またはCSV値を貼り付ける。]
    // }
    pub(super) fn route_paste_text(&mut self, text: String, shift: bool) {
        if shift || self.paste_format_waiting {
            self.paste_format_waiting = false;
            if self.code_buffer_dirty {
                self.set_status("clipboard.apply_code_first", &[]);
                return;
            }
            self.paste_format_dialog = Some(PasteFormatDialog {
                text,
                format: PasteFormat::Raw,
            });
        } else {
            self.paste_csv_values(&text);
        }
    }

    // {
    //   責務: [show_paste_format_dialog: 形式の選択と書き込む件数を示す確認画面を描画し、確定で貼り付ける。],
    //   処理: [選択中の形式で書き込む件数を数えて表示し、貼り付けが押されたら1回の操作として貼り付ける。],
    //   引数: [self: 画面状態, ctx: 描画先。],
    //   戻り値: [(): 確定時にCSVを編集する。取り消しは1回のUndoで戻せる。],
    //   副作用: [確定・キャンセルで確認画面を閉じる。]
    // }
    pub(super) fn show_paste_format_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.paste_format_dialog.take() else {
            return;
        };
        let display = self.resolved_paste_display_for(dialog.format);
        let count = self.document.as_ref().and_then(|document| {
            document
                .count_paste_changes(
                    self.selection,
                    &dialog.text,
                    dialog.format,
                    display.as_ref(),
                )
                .ok()
        });
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(self.t("paste_format.title"))
            .id(egui::Id::new("paste_format_dialog"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.radio_value(
                    &mut dialog.format,
                    PasteFormat::Raw,
                    self.t("paste_format.raw"),
                );
                ui.radio_value(
                    &mut dialog.format,
                    PasteFormat::Displayed,
                    self.t("paste_format.displayed"),
                );
                ui.separator();
                let count_text = count.unwrap_or(0).to_string();
                ui.label(self.t_args("paste_format.count", &[("count", &count_text)]));
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            count.is_some_and(|count| count > 0),
                            egui::Button::new(self.t("paste_format.apply")),
                        )
                        .clicked()
                    {
                        apply = true;
                    }
                    if ui.button(self.t("paste_format.cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        if apply {
            self.paste_csv_values_as(&dialog.text, dialog.format);
        } else if !cancel {
            self.paste_format_dialog = Some(dialog);
        }
    }
}
