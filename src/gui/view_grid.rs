//! Viewの表の描画。レイアウトの表示列・幅・固定を適用する読み取り専用の画面(#263)。

use eframe::egui;

use crate::gui_commands::{CoreCommand, LayoutCommand, core_command_text};
use crate::process::calculation::CalculationStatus;

use super::{CELL_WIDTH, CellRef, GUTTER_WIDTH, ROW_HEIGHT, RowlyApp};

/// 見出しが読める列幅の下限。
const MIN_VIEW_WIDTH: f32 = 48.0;

// {
//   "責務": { "ViewAction": "描画中に選ばれた操作を描画後まで保持する" },
//   "フィールド": { "Command": "対象列に対するCommand", "FreezeTo": "この列まで固定" }
// }
enum ViewAction {
    Command(usize, LayoutCommand),
    FreezeTo(usize),
}

impl RowlyApp {
    // {
    //   "責務": { "show_view_table": "レイアウトを適用した読み取り専用の表を描画する" },
    //   "処理": [
    //     "休眠した指定の件数を表の上に出す",
    //     "見出し・固定行・固定列はscroll位置に貼り付けて描画する",
    //     "固定部分が画面より大きい軸は貼り付けずにscrollさせ、注記を出す",
    //     "現在の検索結果のセルを枠で示し、要求があれば固定部分に隠れない位置へscrollする",
    //     "列見出しの右クリックmenuから同じCommandを実行する"
    //   ],
    //   "引数": { "ui": "描画先" },
    //   "戻り値": []
    // }
    pub(super) fn show_view_table(&mut self, ui: &mut egui::Ui) {
        let resolved = self.resolved_view_layout();
        if !resolved.dormant.is_empty() {
            let count = resolved.dormant.len().to_string();
            ui.label(self.t_args("view.layout.dormant", &[("count", &count)]));
        }
        let target = self.view_target_column();
        let max_width = ui.available_width().max(MIN_VIEW_WIDTH);
        let widths: Vec<f32> = resolved
            .columns
            .iter()
            .map(|c| {
                c.width
                    .unwrap_or(CELL_WIDTH)
                    .clamp(MIN_VIEW_WIDTH, max_width)
            })
            .collect();
        let mut lefts = Vec::with_capacity(widths.len());
        let mut total_width = GUTTER_WIDTH;
        for width in &widths {
            lefts.push(total_width);
            total_width += width;
        }
        let row_count = self
            .document
            .as_ref()
            .map_or(0, |document| document.row_count());
        let total_height = row_count as f32 * ROW_HEIGHT;
        // 見出し行と固定データ行
        let sticky_rows = (resolved.frozen_rows + 1).min(row_count);
        let sticky_columns = resolved.frozen_columns;
        let frozen_width = GUTTER_WIDTH + widths[..sticky_columns].iter().sum::<f32>();
        let pin_columns = frozen_width < ui.available_width();
        let pin_rows = sticky_rows as f32 * ROW_HEIGHT < ui.available_height();
        if !pin_columns || !pin_rows {
            ui.label(self.t("view.layout.freeze_too_big"));
        }

        let found = self.search.current_cell();
        let scroll = std::mem::take(&mut self.search.scroll_pending);
        let mut action = None;
        let mut clicked = None;
        egui::ScrollArea::both()
            .id_salt("csv_preview")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.set_min_size(egui::vec2(total_width, total_height));
                let origin = ui.min_rect().min;
                let clip = ui.clip_rect();
                let first = (viewport.min.y / ROW_HEIGHT).floor().max(0.0) as usize;
                let last = ((viewport.max.y / ROW_HEIGHT).ceil() as usize).min(row_count);
                // 画面外の結果は描画されないので、座標を計算してscrollする
                let target_index = found.and_then(|cell| {
                    let index = resolved
                        .columns
                        .iter()
                        .position(|c| c.column == cell.column())?;
                    Some((cell.row(), index))
                });
                if let Some((row, index)) = target_index.filter(|_| scroll) {
                    // 固定済みの軸は常に見えるので動かさず、他は固定部分の分だけ広げる
                    let (x, width) = if index < sticky_columns {
                        (viewport.min.x, 0.0)
                    } else if pin_columns {
                        (lefts[index] - frozen_width, frozen_width + widths[index])
                    } else {
                        (lefts[index], widths[index])
                    };
                    let top = row as f32 * ROW_HEIGHT;
                    let pinned_height = sticky_rows as f32 * ROW_HEIGHT;
                    let (y, height) = if row < sticky_rows {
                        (viewport.min.y, 0.0)
                    } else if pin_rows {
                        (top - pinned_height, pinned_height + ROW_HEIGHT)
                    } else {
                        (top, ROW_HEIGHT)
                    };
                    let rect = egui::Rect::from_min_size(
                        origin + egui::vec2(x, y),
                        egui::vec2(width, height),
                    );
                    ui.scroll_to_rect(rect, None);
                }
                // 後に描くものが上に重なるので、固定でない部分から順に描く
                let scrolling_rows = first.max(sticky_rows)..last;
                let layers = [(false, false), (false, true), (true, false), (true, true)];
                for (frozen_row, frozen_column) in layers {
                    let rows = if frozen_row {
                        0..sticky_rows
                    } else {
                        scrolling_rows.clone()
                    };
                    for row in rows {
                        let mut y = row as f32 * ROW_HEIGHT;
                        if frozen_row && pin_rows {
                            y += viewport.min.y;
                        }
                        let pin_x = if pin_columns { viewport.min.x } else { 0.0 };
                        if frozen_column {
                            let rect = egui::Rect::from_min_size(
                                origin + egui::vec2(pin_x, y),
                                egui::vec2(GUTTER_WIDTH, ROW_HEIGHT),
                            );
                            let number = (row + 1).to_string();
                            paint_cell(ui, clip, rect, &number, None, false);
                        }
                        let columns = if frozen_column {
                            0..sticky_columns
                        } else {
                            sticky_columns..widths.len()
                        };
                        for index in columns {
                            let mut x = lefts[index];
                            if frozen_column {
                                x += pin_x;
                            }
                            let rect = egui::Rect::from_min_size(
                                origin + egui::vec2(x, y),
                                egui::vec2(widths[index], ROW_HEIGHT),
                            );
                            if !rect.intersects(clip) {
                                continue;
                            }
                            let column = resolved.columns[index].column;
                            let (text, color) = self.view_cell_text(row, column);
                            let selected =
                                target == Some(column) && (row == 0 || row == self.selection.row());
                            paint_cell(ui, clip, rect, &text, color, selected);
                            if found == Some(CellRef::new(row, column)) {
                                // 現在の検索結果を枠で示す
                                ui.painter().with_clip_rect(clip).rect_stroke(
                                    rect,
                                    0.0,
                                    ui.visuals().selection.stroke,
                                    egui::StrokeKind::Inside,
                                );
                            }
                            let response = ui.interact(
                                rect.intersect(clip),
                                ui.id().with(("view_cell", row, column)),
                                egui::Sense::click(),
                            );
                            if response.clicked() || response.secondary_clicked() {
                                clicked = Some(CellRef::new(row, column));
                            }
                            if row == 0 {
                                response.context_menu(|ui| {
                                    self.view_column_menu(ui, column, &mut action);
                                });
                            }
                        }
                    }
                }
            });
        if let Some(cell) = clicked {
            self.select_view_column(cell.row(), cell.column());
        }
        let ctx = ui.ctx().clone();
        match action {
            Some(ViewAction::Command(column, command)) => {
                self.select_view_column(self.selection.row(), column);
                self.run_command(&ctx, CoreCommand::Layout(command));
            }
            Some(ViewAction::FreezeTo(column)) => self.freeze_view_to(&ctx, column),
            None => {}
        }
    }

    // {
    //   "責務": { "view_column_menu": "列見出しの右クリックmenuを描画する" },
    //   "処理": ["Registryと同じ操作を並べ、選ばれた操作を記録する"],
    //   "引数": { "ui": "menu", "column": "右クリックした物理列", "action": "選ばれた操作の書き込み先" },
    //   "戻り値": []
    // }
    fn view_column_menu(&self, ui: &mut egui::Ui, column: usize, action: &mut Option<ViewAction>) {
        for command in [
            LayoutCommand::Hide,
            LayoutCommand::MoveLeft,
            LayoutCommand::MoveRight,
            LayoutCommand::Width,
        ] {
            let name = core_command_text(self.language, CoreCommand::Layout(command)).name;
            if ui.button(name).clicked() {
                *action = Some(ViewAction::Command(column, command));
                ui.close_menu();
            }
        }
        if ui.button(self.t("view.layout.freeze_here")).clicked() {
            *action = Some(ViewAction::FreezeTo(column));
            ui.close_menu();
        }
        ui.separator();
        for command in [LayoutCommand::Show, LayoutCommand::Reset] {
            let name = core_command_text(self.language, CoreCommand::Layout(command)).name;
            if ui.button(name).clicked() {
                *action = Some(ViewAction::Command(column, command));
                ui.close_menu();
            }
        }
    }

    // {
    //   "責務": { "view_cell_text": "Viewのセルに出す文字と色を返す" },
    //   "処理": ["binding対象は計算結果と状態を表示し、他はraw値を表示する"],
    //   "引数": { "row": "文書の行", "column": "物理列" },
    //   "戻り値": ["表示文字", "色。既定色はNone"]
    // }
    fn view_cell_text(&self, row: usize, column: usize) -> (String, Option<egui::Color32>) {
        let value = self
            .document
            .as_ref()
            .and_then(|document| document.cell(row, column))
            .unwrap_or("");
        let result = self
            .calculation_engine
            .bindings()
            .find(|binding| binding.target().single_cell() == Some(CellRef::new(row, column)))
            .and_then(|binding| self.calculation_engine.result(binding.id()));
        let Some(result) = result else {
            return (value.to_owned(), None);
        };
        let display = result.value.as_deref().unwrap_or(value);
        if row == 0 {
            return (display.to_owned(), None);
        }
        match &result.status {
            CalculationStatus::Evaluated => (display.to_owned(), Some(egui::Color32::LIGHT_BLUE)),
            CalculationStatus::Stale => (format!("{display} (stale)"), Some(egui::Color32::YELLOW)),
            CalculationStatus::Error(error) => {
                (format!("#ERROR: {error}"), Some(egui::Color32::LIGHT_RED))
            }
            CalculationStatus::Pending => (self.t("calc.status.pending"), None),
        }
    }
}

// {
//   "責務": { "paint_cell": "固定部分が下を隠せるよう背景付きでセルを描く" },
//   "処理": ["背景と枠を塗り、文字をセル内に切り取って描く"],
//   "引数": { "ui": "描画先", "clip": "表の表示範囲", "rect": "セル", "text": "表示文字", "color": "文字色", "selected": "対象の強調" },
//   "戻り値": []
// }
fn paint_cell(
    ui: &egui::Ui,
    clip: egui::Rect,
    rect: egui::Rect,
    text: &str,
    color: Option<egui::Color32>,
    selected: bool,
) {
    let visuals = ui.visuals();
    let fill = if selected {
        visuals.selection.bg_fill
    } else {
        visuals.panel_fill
    };
    let painter = ui.painter().with_clip_rect(rect.intersect(clip));
    painter.rect_filled(rect, 0.0, fill);
    let stroke = visuals.widgets.noninteractive.bg_stroke;
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
    painter.text(
        rect.left_center() + egui::vec2(4.0, 0.0),
        egui::Align2::LEFT_CENTER,
        text,
        egui::TextStyle::Body.resolve(ui.style()),
        color.unwrap_or_else(|| visuals.text_color()),
    );
}
