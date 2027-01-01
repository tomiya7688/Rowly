//! Viewモードの列レイアウト(#263)の状態と操作。CSVは読むだけで変更しない。

use eframe::egui;

use crate::gui_commands::{
    CommandRegistry, CoreCommand, LayoutCommand, core_command_definitions, core_command_text,
};
use crate::process::view_layout::{DormantColumnReason, ResolvedLayout, ViewLayout};

use super::{CellRef, RowlyApp, WorkspaceMode, column_label};

// {
//   "責務": { "ViewLayoutState": "session内のViewレイアウト、undo履歴、開いているdialogを保持する" },
//   "フィールド": { "layout": "現在のレイアウト", "history": "操作前のレイアウト(新しいものが末尾)", "dialog": "開いているdialog" }
// }
#[derive(Default)]
pub(super) struct ViewLayoutState {
    pub(super) layout: ViewLayout,
    history: Vec<ViewLayout>,
    dialog: Option<LayoutDialog>,
}

// {
//   "責務": { "LayoutDialog": "レイアウトのdialogの種類と入力値を保持する" },
//   "フィールド": { "Show": "非表示と休眠の列の一覧", "Number": "幅・固定数の数値入力" }
// }
enum LayoutDialog {
    Show,
    Number {
        target: NumberTarget,
        text: String,
        focused: bool,
    },
}

// {
//   "責務": { "NumberTarget": "数値dialogが設定する対象を表す" },
//   "フィールド": { "Width": "指定した見出しの列幅", "FreezeRows": "固定行数", "FreezeColumns": "固定列数" }
// }
#[derive(Clone)]
enum NumberTarget {
    Width(String),
    FreezeRows,
    FreezeColumns,
}

impl ViewLayoutState {
    // {
    //   "責務": { "has_dialog": "レイアウトのdialogが開いているかを返す" },
    //   "処理": ["dialogの有無を調べる"],
    //   "引数": {},
    //   "戻り値": { "open": "開いていればtrue" }
    // }
    pub(super) fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }

    // {
    //   "責務": { "change": "レイアウトを1操作分だけ変更し、元に戻せるようにする" },
    //   "処理": ["複製を変更する", "差があれば変更前を履歴へ積んで置き換える"],
    //   "引数": { "apply": "複製への変更" },
    //   "戻り値": []
    // }
    fn change(&mut self, apply: impl FnOnce(&mut ViewLayout)) {
        let mut next = self.layout.clone();
        apply(&mut next);
        if next != self.layout {
            self.history.push(std::mem::replace(&mut self.layout, next));
        }
    }

    // {
    //   "責務": { "undo": "直前のレイアウト操作を取り消す" },
    //   "処理": ["履歴の末尾を現在のレイアウトへ戻す"],
    //   "引数": {},
    //   "戻り値": { "undone": "戻せたらtrue" }
    // }
    fn undo(&mut self) -> bool {
        match self.history.pop() {
            Some(previous) => {
                self.layout = previous;
                true
            }
            None => false,
        }
    }
}

// {
//   "責務": { "nearest_visible": "対象列が非表示なら近い表示列を返す" },
//   "処理": ["表示中ならそのまま返す", "物理上の表示順で右隣、無ければ左隣を選ぶ"],
//   "引数": { "full": "非表示を含む表示順の物理列", "visible": "表示中の物理列", "column": "対象の物理列" },
//   "戻り値": { "column": "表示中の列。表示列が無ければNone" }
// }
fn nearest_visible(full: &[usize], visible: &[usize], column: usize) -> Option<usize> {
    if visible.contains(&column) {
        return Some(column);
    }
    let Some(position) = full.iter().position(|&c| c == column) else {
        return visible.first().copied();
    };
    full[position..]
        .iter()
        .chain(full[..position].iter().rev())
        .copied()
        .find(|c| visible.contains(c))
}

impl RowlyApp {
    // {
    //   "責務": { "view_headers": "Viewの列の見出しを列数ぶん返す" },
    //   "処理": ["1行目を見出しにし、足りない列は空文字で補う"],
    //   "引数": {},
    //   "戻り値": { "headers": "物理順の見出し" }
    // }
    pub(super) fn view_headers(&self) -> Vec<String> {
        let Some(document) = self.document.as_ref() else {
            return Vec::new();
        };
        let mut headers = document.rows().next().unwrap_or_default().to_vec();
        headers.resize(document.column_count(), String::new());
        headers
    }

    // {
    //   "責務": { "resolved_view_layout": "現在のCSVへ解決したレイアウトを返す" },
    //   "処理": ["見出しとデータ行数でresolveする"],
    //   "引数": {},
    //   "戻り値": { "resolved": "表示列、固定数、休眠した指定" }
    // }
    pub(super) fn resolved_view_layout(&self) -> ResolvedLayout {
        let rows = self
            .document
            .as_ref()
            .map_or(0, |document| document.row_count().saturating_sub(1));
        self.view_layout.layout.resolve(&self.view_headers(), rows)
    }

    // {
    //   "責務": { "full_view_order": "非表示の列も含めた表示順の物理列を返す" },
    //   "処理": ["列順の指定だけを持つレイアウトで解決する"],
    //   "引数": { "headers": "物理順の見出し" },
    //   "戻り値": { "columns": "表示順の物理列" }
    // }
    fn full_view_order(&self, headers: &[String]) -> Vec<usize> {
        let mut order_only = ViewLayout::default();
        // 指定は登録時に重複検査済みなので失敗しない
        let _ = order_only.set_column_order(self.view_layout.layout.column_order().to_vec());
        order_only
            .resolve(headers, 0)
            .columns
            .iter()
            .map(|column| column.column)
            .collect()
    }

    // {
    //   "責務": { "view_target_column": "レイアウト操作の対象になる表示列を返す" },
    //   "処理": ["選択中の列を使い、非表示なら近い表示列を選ぶ"],
    //   "引数": {},
    //   "戻り値": { "column": "物理列。表示列が無ければNone" }
    // }
    pub(super) fn view_target_column(&self) -> Option<usize> {
        let visible: Vec<usize> = self
            .resolved_view_layout()
            .columns
            .iter()
            .map(|column| column.column)
            .collect();
        let full = self.full_view_order(&self.view_headers());
        nearest_visible(&full, &visible, self.selection.column())
    }

    // {
    //   "責務": { "select_view_column": "Viewの対象列を選び、範囲選択を解除する" },
    //   "処理": ["行を保って列を移し、anchorと番地入力を合わせる"],
    //   "引数": { "row": "文書の行", "column": "物理列" },
    //   "戻り値": []
    // }
    pub(super) fn select_view_column(&mut self, row: usize, column: usize) {
        self.selection = CellRef::new(row, column);
        self.selection_anchor = self.selection;
        self.reference_input = self.selection.to_string();
    }

    // {
    //   "責務": { "handle_view_keys": "Viewの左右移動と貼り付けの拒否を処理する" },
    //   "処理": ["Viewer以外、入力欄やdialogの操作中は何もしない", "貼り付けは理由を示して拒否する", "左右キーは表示順の隣の列へ移る"],
    //   "引数": { "ctx": "入力元" },
    //   "戻り値": []
    // }
    pub(super) fn handle_view_keys(&mut self, ctx: &egui::Context) {
        if self.mode != WorkspaceMode::Viewer
            || ctx.wants_keyboard_input()
            || self.file_dialog.is_some()
            || self.view_layout.has_dialog()
        {
            return;
        }
        let (paste, step) = ctx.input(|input| {
            let paste = input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Paste(_)));
            let step = if input.key_pressed(egui::Key::ArrowLeft) {
                Some(-1isize)
            } else if input.key_pressed(egui::Key::ArrowRight) {
                Some(1)
            } else {
                None
            };
            (paste, step)
        });
        if paste {
            self.set_status("view.layout.paste_refused", &[]);
        }
        let (Some(step), Some(column)) = (step, self.view_target_column()) else {
            return;
        };
        let columns = self.resolved_view_layout().columns;
        let Some(position) = columns.iter().position(|c| c.column == column) else {
            return;
        };
        let next = position.saturating_add_signed(step).min(columns.len() - 1);
        self.select_view_column(self.selection.row(), columns[next].column);
    }

    // {
    //   "責務": { "run_layout_command": "Registryの検査を通ったレイアウト操作を実行する" },
    //   "処理": ["対象列が要る操作は選択中の表示列へ適用する", "数値や一覧が要る操作はdialogを開く"],
    //   "引数": { "command": "実行する操作" },
    //   "戻り値": []
    // }
    pub(super) fn run_layout_command(&mut self, command: LayoutCommand) {
        match command {
            LayoutCommand::Hide => self.hide_view_column(),
            LayoutCommand::Show => self.view_layout.dialog = Some(LayoutDialog::Show),
            LayoutCommand::ShowAll => {
                let headers = self.view_headers();
                self.view_layout.change(|layout| {
                    for header in &headers {
                        layout.show_column(header);
                    }
                });
            }
            LayoutCommand::MoveLeft => self.move_view_column(-1),
            LayoutCommand::MoveRight => self.move_view_column(1),
            LayoutCommand::Width => self.open_width_dialog(),
            LayoutCommand::FreezeRows => {
                let rows = self.view_layout.layout.freeze().0;
                self.open_number_dialog(NumberTarget::FreezeRows, rows.to_string());
            }
            LayoutCommand::FreezeColumns => {
                let columns = self.view_layout.layout.freeze().1;
                self.open_number_dialog(NumberTarget::FreezeColumns, columns.to_string());
            }
            LayoutCommand::Reset => {
                let removed = self.resolved_view_layout().dormant.len();
                self.view_layout
                    .change(|layout| *layout = ViewLayout::default());
                self.set_status("view.layout.reset_done", &[("count", &removed.to_string())]);
            }
            LayoutCommand::Undo => {
                let key = if self.view_layout.undo() {
                    "view.layout.undone"
                } else {
                    "view.layout.nothing_undo"
                };
                self.set_status(key, &[]);
            }
        }
    }

    // {
    //   "責務": { "freeze_view_to": "指定した列までを固定する" },
    //   "処理": ["view.freeze.columns.setの可否をRegistryで検査する", "表示順の位置から固定列数を決める"],
    //   "引数": { "ctx": "egui context", "column": "固定の右端にする物理列" },
    //   "戻り値": []
    // }
    pub(super) fn freeze_view_to(&mut self, ctx: &egui::Context, column: usize) {
        let Ok(registry) = CommandRegistry::new(core_command_definitions()) else {
            return;
        };
        let id = LayoutCommand::FreezeColumns.id();
        if let Err(error) = registry.dispatch(id, &self.command_context(ctx), |_| ()) {
            return self.set_status_raw(error.to_string());
        }
        let resolved = self.resolved_view_layout();
        if let Some(position) = resolved.columns.iter().position(|c| c.column == column) {
            let rows = self.view_layout.layout.freeze().0;
            self.view_layout
                .change(|layout| layout.set_freeze(rows, position + 1));
        }
    }

    // {
    //   "責務": { "unique_view_header": "対象列を一意に指定できる見出しを返す" },
    //   "処理": ["対象列の見出しが重複していれば理由を表示する"],
    //   "引数": {},
    //   "戻り値": { "target": "物理列と見出し。指定できなければNone" }
    // }
    fn unique_view_header(&mut self) -> Option<(usize, String)> {
        let column = self.view_target_column()?;
        let headers = self.view_headers();
        let header = headers[column].clone();
        if headers.iter().filter(|h| **h == header).count() > 1 {
            self.set_status("view.layout.ambiguous", &[]);
            return None;
        }
        Some((column, header))
    }

    // {
    //   "責務": { "hide_view_column": "対象列を非表示にし、右隣(無ければ左隣)を選ぶ" },
    //   "処理": ["最後の表示列は拒否する", "非表示にして選択を移す"],
    //   "引数": {},
    //   "戻り値": []
    // }
    fn hide_view_column(&mut self) {
        if self.resolved_view_layout().columns.len() <= 1 {
            return self.set_status("view.layout.cannot_hide_last", &[]);
        }
        let Some((column, header)) = self.unique_view_header() else {
            return;
        };
        self.select_view_column(self.selection.row(), column);
        self.view_layout.change(|layout| layout.hide_column(header));
        if let Some(next) = self.view_target_column() {
            self.select_view_column(self.selection.row(), next);
        }
    }

    // {
    //   "責務": { "move_view_column": "対象列を隣の表示列と入れ替える" },
    //   "処理": ["非表示の列を飛ばして入れ替え先を決める", "列順を作り直し、休眠した列順の指定は元の位置へ残す"],
    //   "引数": { "step": "-1で左、1で右" },
    //   "戻り値": []
    // }
    fn move_view_column(&mut self, step: isize) {
        let Some((column, _)) = self.unique_view_header() else {
            return;
        };
        self.select_view_column(self.selection.row(), column);
        let visible = self.resolved_view_layout().columns;
        let Some(position) = visible.iter().position(|c| c.column == column) else {
            return;
        };
        let Some(other) = position
            .checked_add_signed(step)
            .and_then(|index| visible.get(index))
        else {
            return;
        };
        let headers = self.view_headers();
        let mut full = self.full_view_order(&headers);
        let first = full.iter().position(|&c| c == column);
        let second = full.iter().position(|&c| c == other.column);
        let (Some(first), Some(second)) = (first, second) else {
            return;
        };
        full.swap(first, second);
        let unique = |header: &String| headers.iter().filter(|h| *h == header).count() == 1;
        let mut order: Vec<String> = full
            .iter()
            .map(|&c| headers[c].clone())
            .filter(unique)
            .collect();
        for (index, header) in self.view_layout.layout.column_order().iter().enumerate() {
            if !unique(header) {
                order.insert(index.min(order.len()), header.clone());
            }
        }
        // 重複する見出しは除いたか、指定済みの1件だけなので失敗しない
        self.view_layout.change(|layout| {
            let _ = layout.set_column_order(order);
        });
    }

    // {
    //   "責務": { "open_width_dialog": "対象列の幅の数値dialogを開く" },
    //   "処理": ["現在の指定幅(無ければ既定幅)を初期値にする"],
    //   "引数": {},
    //   "戻り値": []
    // }
    fn open_width_dialog(&mut self) {
        let Some((column, header)) = self.unique_view_header() else {
            return;
        };
        self.select_view_column(self.selection.row(), column);
        let width = self
            .resolved_view_layout()
            .columns
            .iter()
            .find(|c| c.column == column)
            .and_then(|c| c.width)
            .unwrap_or(super::CELL_WIDTH);
        self.open_number_dialog(NumberTarget::Width(header), width.to_string());
    }

    // {
    //   "責務": { "open_number_dialog": "数値dialogを開く" },
    //   "処理": ["対象と初期値を保持する"],
    //   "引数": { "target": "設定対象", "text": "初期値" },
    //   "戻り値": []
    // }
    fn open_number_dialog(&mut self, target: NumberTarget, text: String) {
        self.view_layout.dialog = Some(LayoutDialog::Number {
            target,
            text,
            focused: false,
        });
    }

    // {
    //   "責務": { "apply_layout_number": "dialogの入力値をレイアウトへ反映する" },
    //   "処理": ["幅は範囲を検査し、固定数は0以上の整数を読む", "不正な値は理由を表示して反映しない"],
    //   "引数": { "target": "設定対象", "text": "入力値" },
    //   "戻り値": []
    // }
    fn apply_layout_number(&mut self, target: NumberTarget, text: &str) {
        let (rows, columns) = self.view_layout.layout.freeze();
        match target {
            NumberTarget::Width(header) => {
                let mut result = Err(());
                if let Ok(width) = text.trim().parse::<f32>() {
                    self.view_layout.change(|layout| {
                        result = layout.set_column_width(header, width).map_err(|_| ());
                    });
                }
                if result.is_err() {
                    self.set_status("view.layout.invalid_width", &[]);
                }
            }
            NumberTarget::FreezeRows | NumberTarget::FreezeColumns => {
                let Ok(count) = text.trim().parse::<usize>() else {
                    return self.set_status("view.layout.invalid_number", &[]);
                };
                let freeze = if matches!(target, NumberTarget::FreezeRows) {
                    (count, columns)
                } else {
                    (rows, count)
                };
                self.view_layout
                    .change(|layout| layout.set_freeze(freeze.0, freeze.1));
            }
        }
    }

    // {
    //   "責務": { "show_layout_dialog": "列の表示の一覧と数値入力のdialogを描画する" },
    //   "処理": ["Viewer以外では閉じる", "Enterで確定し、Escで取り消す"],
    //   "引数": { "ctx": "描画先" },
    //   "戻り値": []
    // }
    pub(super) fn show_layout_dialog(&mut self, ctx: &egui::Context) {
        if self.mode != WorkspaceMode::Viewer {
            self.view_layout.dialog = None;
        }
        let Some(mut dialog) = self.view_layout.dialog.take() else {
            return;
        };
        let (enter, escape) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Escape),
            )
        });
        let mut close = escape;
        let mut show = None;
        let mut confirmed = None;
        let command = match &dialog {
            LayoutDialog::Show => LayoutCommand::Show,
            LayoutDialog::Number { target, .. } => match target {
                NumberTarget::Width(_) => LayoutCommand::Width,
                NumberTarget::FreezeRows => LayoutCommand::FreezeRows,
                NumberTarget::FreezeColumns => LayoutCommand::FreezeColumns,
            },
        };
        let title = core_command_text(self.language, CoreCommand::Layout(command)).name;
        egui::Window::new(title)
            .id(egui::Id::new("view_layout_dialog"))
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| match &mut dialog {
                LayoutDialog::Show => {
                    let headers = self.view_headers();
                    let resolved = self.resolved_view_layout();
                    let hidden: Vec<usize> = (0..headers.len())
                        .filter(|column| resolved.columns.iter().all(|c| c.column != *column))
                        .collect();
                    if hidden.is_empty() && resolved.dormant.is_empty() {
                        ui.label(self.t("view.layout.none_hidden"));
                    }
                    for column in hidden {
                        ui.horizontal(|ui| {
                            ui.label(format!("{} {}", column_label(column), headers[column]));
                            if ui.button(self.t("view.layout.show")).clicked() {
                                show = Some(headers[column].clone());
                            }
                        });
                    }
                    for (header, reason) in &resolved.dormant {
                        let key = match reason {
                            DormantColumnReason::Missing => "view.layout.missing",
                            DormantColumnReason::Ambiguous => "view.layout.duplicated",
                        };
                        ui.weak(format!("{header}  {}", self.t(key)));
                    }
                    if ui.button(self.t("view.layout.close")).clicked() {
                        close = true;
                    }
                }
                LayoutDialog::Number {
                    target,
                    text,
                    focused,
                } => {
                    let field = ui.text_edit_singleline(text);
                    if !*focused {
                        field.request_focus();
                        *focused = true;
                    }
                    ui.horizontal(|ui| {
                        if ui.button(self.t("view.layout.apply")).clicked() || enter {
                            confirmed = Some((target.clone(), text.clone()));
                        }
                        if ui.button(self.t("view.layout.cancel")).clicked() {
                            close = true;
                        }
                    });
                }
            });
        if let Some(header) = show {
            self.view_layout
                .change(|layout| layout.show_column(&header));
        }
        if let Some((target, text)) = confirmed {
            self.apply_layout_number(target, &text);
        } else if !close {
            self.view_layout.dialog = Some(dialog);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::CsvDocument;

    // {
    //   "責務": { "app": "Viewerで3列3データ行を開いた画面状態を作る" },
    //   "処理": ["未保存の文書を設定する"],
    //   "引数": {},
    //   "戻り値": { "app": "test用の画面状態" }
    // }
    fn app() -> RowlyApp {
        let rows = [
            ["a", "b", "c"],
            ["1", "2", "3"],
            ["4", "5", "6"],
            ["7", "8", "9"],
        ]
        .iter()
        .map(|row| row.iter().map(|cell| cell.to_string()).collect())
        .collect();
        RowlyApp {
            document: Some(CsvDocument::new_unassigned(rows)),
            mode: WorkspaceMode::Viewer,
            ..RowlyApp::default()
        }
    }

    // {
    //   "責務": { "visible": "表示中の物理列を返す" },
    //   "処理": ["解決結果から列番号を集める"],
    //   "引数": { "app": "画面状態" },
    //   "戻り値": { "columns": "表示順の物理列" }
    // }
    fn visible(app: &RowlyApp) -> Vec<usize> {
        app.resolved_view_layout()
            .columns
            .iter()
            .map(|c| c.column)
            .collect()
    }

    // {
    //   "責務": { "hide_move_and_undo_keep_csv": "非表示・移動・undo・resetがCSVを変えず選択を保つことを確認する" },
    //   "処理": ["操作ごとに表示列と選択列を調べ、最後にCSVを比べる"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn hide_move_and_undo_keep_csv() {
        let mut app = app();
        let before = app.document.as_ref().expect("document").csv_text().ok();
        app.select_view_column(1, 1);
        app.run_layout_command(LayoutCommand::Hide);
        assert_eq!(visible(&app), [0, 2]);
        assert_eq!(app.selection.column(), 2);
        app.run_layout_command(LayoutCommand::MoveLeft);
        assert_eq!(visible(&app), [2, 0]);
        assert_eq!(app.selection.column(), 2);
        app.run_layout_command(LayoutCommand::Hide);
        app.run_layout_command(LayoutCommand::Hide);
        assert_eq!(visible(&app), [0], "最後の列は非表示にしない");
        app.run_layout_command(LayoutCommand::Undo);
        assert_eq!(visible(&app), [2, 0]);
        app.run_layout_command(LayoutCommand::Reset);
        assert_eq!(visible(&app), [0, 1, 2]);
        assert_eq!(
            app.document.as_ref().expect("document").csv_text().ok(),
            before
        );
    }

    // {
    //   "責務": { "numbers_are_validated_and_dormant_survives_move": "数値の検査と、休眠した指定が移動で消えないことを確認する" },
    //   "処理": ["不正な幅と固定数を拒否し、見つからない列順を残したまま移動する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn numbers_are_validated_and_dormant_survives_move() {
        let mut app = app();
        app.apply_layout_number(NumberTarget::Width("a".into()), "-1");
        app.apply_layout_number(NumberTarget::FreezeRows, "x");
        assert_eq!(app.view_layout.layout, ViewLayout::default());
        app.apply_layout_number(NumberTarget::FreezeColumns, "9");
        app.apply_layout_number(NumberTarget::FreezeRows, "2");
        assert_eq!(app.view_layout.layout.freeze(), (2, 9));
        app.view_layout
            .layout
            .set_column_order(vec!["gone".into(), "a".into()])
            .expect("order");
        app.select_view_column(0, 0);
        app.run_layout_command(LayoutCommand::MoveRight);
        assert_eq!(visible(&app), [1, 0, 2]);
        assert!(
            app.view_layout
                .layout
                .column_order()
                .contains(&"gone".to_owned())
        );
    }

    // {
    //   "責務": { "paste_into_view_is_refused": "Viewへの貼り付けがCSVを変えないことを確認する" },
    //   "処理": ["貼り付けeventを与えて1 frame処理する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn paste_into_view_is_refused() {
        let mut app = app();
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            events: vec![egui::Event::Paste("x".into())],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            app.handle_grid_keys(ctx);
            app.handle_view_keys(ctx);
        });
        assert!(!app.document.as_ref().expect("document").is_dirty());
        assert_eq!(
            app.status,
            super::super::StatusMessage::new("view.layout.paste_refused", &[])
        );
    }

    // {
    //   "責務": { "viewer_draws_with_layout_and_freeze": "固定・非表示があるViewと各dialogが描画できることを確認する" },
    //   "処理": ["レイアウトを設定して数frame描画する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn viewer_draws_with_layout_and_freeze() {
        let mut app = app();
        app.apply_layout_number(NumberTarget::FreezeColumns, "1");
        app.apply_layout_number(NumberTarget::FreezeRows, "1");
        app.run_layout_command(LayoutCommand::Hide);
        let ctx = egui::Context::default();
        for command in [LayoutCommand::Show, LayoutCommand::Width] {
            app.run_layout_command(command);
            for _ in 0..2 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    app.show_layout_dialog(ctx);
                    egui::CentralPanel::default().show(ctx, |ui| app.show_view_table(ui));
                });
            }
            assert!(app.view_layout.has_dialog());
        }
    }
}
