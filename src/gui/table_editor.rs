use eframe::egui;

use super::table_style::{self, CellStyle};
use super::{
    GUTTER_WIDTH, ROW_HEIGHT, RowlyApp, WorkspaceMode, cell_range, column_label, theme,
    update_selection,
};
use crate::process::CellRef;

/// 列見出しの操作ラベルの左右の余白の合計
const CONTROL_PADDING: f32 = 12.0;
/// 列幅のドラッグ操作を受ける、列の右端の当たり判定の半幅
const RESIZE_HANDLE_HALF_WIDTH: f32 = 3.0;
/// セル番地の入力欄の幅
const ADDRESS_INPUT_WIDTH: f32 = 58.0;
/// 1行に収まらない言語で順に試す、ボタンの左右の余白と部品の間隔（ボタンの高さは変えない）
const COMPACT_SPACINGS: [(f32, f32); 3] = [(6.0, 6.0), (5.0, 5.0), (3.0, 4.0)];
/// ボタンの文字の左右の余白の合計（自動幅合わせで足す）
const CELL_TEXT_PADDING: f32 = 16.0;

// {
//   責務: [scroll_to_row: 指定した行が見えるように、内側の縦scroll areaへscrollを要求する。]
//   処理: [行の上端と高さから矩形を作り、scroll_to_rectへ渡す。]
//   引数: [ui: 縦scroll areaの内容領域。 top: 行の上端。 height: 行の高さ。]
//   戻り値: [(): 無し。]
// }
fn scroll_to_row(ui: &egui::Ui, top: f32, height: f32) {
    let rect = egui::Rect::from_min_size(
        egui::pos2(ui.clip_rect().left(), top),
        egui::vec2(0.0, height),
    );
    ui.scroll_to_rect(rect, None);
}

impl RowlyApp {
    /// ```text
    /// 責務: [
    /// show_table_toolbar: 表の直上の1行に、セル番地・移動、行列の挿入削除、計算の要約を描画する（幅が足りない場合は間隔を詰め、要約は次の行へ送らない）
    /// ]
    /// 処理: [
    /// 1: セル番地の入力欄と移動ボタンを並べる（Enterでも移動する）
    /// 2: 行・列の挿入と削除を続け、計算パネルが閉じていれば残りの幅に要約を置く（1行に収まらない時だけ間隔を詰める）
    /// 3: 描画後に押された操作を実行し、挿入削除では全体を再計算する
    /// ]
    /// 引数: [
    /// self: 入力欄・文書・計算エンジンを持つ画面状態
    /// ui: 表ツールバーを描画する領域
    /// ]
    /// 戻り値: [
    /// (): 操作を反映する
    /// ]
    /// 副作用: [
    /// 挿入削除は文書を変更する。処理は従来のツールバーと同じ関数を呼ぶ
    /// ]
    /// ```
    pub(super) fn show_table_toolbar(&mut self, ui: &mut egui::Ui) {
        let mut navigate_requested = false;
        let mut insert_row_requested = false;
        let mut delete_row_requested = false;
        let mut insert_column_requested = false;
        let mut delete_column_requested = false;
        ui.scope(|ui| {
            // ボタン内で文字を折り返さず、ツールバーは設計どおりの高さ（28px）の1行にする
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            self.fit_table_toolbar_spacing(ui);
            ui.horizontal_wrapped(|ui| {
                ui.label(self.t("toolbar.cell"));
                let address = ui.add(
                    egui::TextEdit::singleline(&mut self.reference_input)
                        .desired_width(ADDRESS_INPUT_WIDTH),
                );
                if address.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    navigate_requested = true;
                }
                if ui.button(self.t("toolbar.go")).clicked() {
                    navigate_requested = true;
                }
                ui.separator();
                if ui
                    .button(format!("\u{2795} {}", self.t("toolbar.insert_row")))
                    .clicked()
                {
                    insert_row_requested = true;
                }
                if ui
                    .button(format!("\u{2796} {}", self.t("toolbar.delete_row")))
                    .clicked()
                {
                    delete_row_requested = true;
                }
                if ui
                    .button(format!("\u{2795} {}", self.t("toolbar.insert_column")))
                    .clicked()
                {
                    insert_column_requested = true;
                }
                if ui
                    .button(format!("\u{2796} {}", self.t("toolbar.delete_column")))
                    .clicked()
                {
                    delete_column_requested = true;
                }
                if !self.calculation_panel_expanded {
                    ui.separator();
                    self.show_calculation_summary(ui);
                }
            });
        });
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
    }

    // {
    //   責務: [fit_table_toolbar_spacing: 表ツールバーが番地と開くボタンを含めて1行に収まる間隔を選ぶ。]
    //   処理: [既定の間隔で収まれば変更しない。収まらなければ余白と間隔を段階的に詰め、最初に収まる値を残す。最小の間隔でも収まらない言語は、文字を補助の大きさ（12px）にする。]
    //   引数: [self: GUI状態。 ui: ツールバーを描画する領域（styleを変更する）。]
    //   戻り値: [(): ボタンの高さは変えない。]
    // }
    fn fit_table_toolbar_spacing(&self, ui: &mut egui::Ui) {
        for (padding, spacing) in COMPACT_SPACINGS {
            if self.table_toolbar_width(ui) <= ui.available_width() {
                return;
            }
            let style = ui.style_mut();
            style.spacing.button_padding.x = padding;
            style.spacing.item_spacing.x = spacing;
        }
        if self.table_toolbar_width(ui) <= ui.available_width() {
            return;
        }
        let style = ui.style_mut();
        let caption = style.text_styles[&egui::TextStyle::Small].clone();
        for text_style in [egui::TextStyle::Body, egui::TextStyle::Button] {
            style.text_styles.insert(text_style, caption.clone());
        }
    }

    // {
    //   責務: [table_toolbar_width: 現在のstyleで表ツールバーを1行に並べるのに必要な幅を見積もる。]
    //   処理: [ラベル・入力欄・ボタン・区切りを足し、計算パネルが閉じていれば番地だけの要約と開くボタンも足す。]
    //   引数: [self: GUI状態。 ui: 文字幅とstyleを得る領域。]
    //   戻り値: [f32: 必要な幅。]
    // }
    fn table_toolbar_width(&self, ui: &egui::Ui) -> f32 {
        let spacing = ui.spacing();
        let text_width = |text: String, style: egui::TextStyle| {
            let font = style.resolve(ui.style());
            ui.painter()
                .layout_no_wrap(text, font, egui::Color32::PLACEHOLDER)
                .size()
                .x
        };
        let button_width = |text: String| {
            (text_width(text, egui::TextStyle::Button) + 2.0 * spacing.button_padding.x)
                .max(spacing.interact_size.x)
        };
        // 区切り線の既定の幅
        let separator = 6.0;
        let mut widths = vec![
            text_width(self.t("toolbar.cell"), egui::TextStyle::Body),
            ADDRESS_INPUT_WIDTH,
            button_width(self.t("toolbar.go")),
            separator,
        ];
        for (icon, key) in [
            ('\u{2795}', "toolbar.insert_row"),
            ('\u{2796}', "toolbar.delete_row"),
            ('\u{2795}', "toolbar.insert_column"),
            ('\u{2796}', "toolbar.delete_column"),
        ] {
            widths.push(button_width(format!("{icon} {}", self.t(key))));
        }
        if !self.calculation_panel_expanded {
            let address = self.selected_calculation_range().start().to_string();
            widths.push(separator);
            widths.push(text_width(address, egui::TextStyle::Body));
            widths.push(button_width(self.t("calc.expand")));
        }
        widths.iter().sum::<f32>() + spacing.item_spacing.x * (widths.len() - 1) as f32
    }

    /// ```text
    /// 責務: [
    /// show_filter_popup: 列の絞り込みポップアップ（値ごとのチェック・すべて選択・OK・解除）を描画する
    /// ]
    /// 処理: [
    /// 1: ポップアップが開いていなければ何もしない
    /// 2: 値ごとのチェックボックスと、すべて選択のトグルを表示する
    /// 3: OKで条件を適用、解除でその列の条件を消し、どちらも閉じる
    /// ]
    /// 引数: [
    /// view: 表示だけの状態
    /// ctx: egui文脈
    /// document: 読み取り専用の文書（絞り込み後の対応表を作り直すために使う）
    /// ]
    /// 戻り値: [
    /// (): 表示だけの状態を更新する。CSVは変更しない
    /// ]
    /// ```
    fn show_filter_popup(
        view: &mut super::view_order::ViewOrderState,
        ctx: &egui::Context,
        document: &crate::process::CsvDocument,
        language: super::Language,
    ) {
        let Some(popup) = view.popup_mut().as_mut() else {
            return;
        };
        let column = popup.column;
        let mut apply = false;
        let mut clear = false;
        let mut close = false;
        egui::Window::new(super::tr_args(
            language,
            "filter.title",
            &[("column", &(column + 1).to_string())],
        ))
        .id(egui::Id::new("view_filter_popup"))
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            let mut all_checked = popup.items.iter().all(|(_, checked)| *checked);
            if ui
                .checkbox(&mut all_checked, super::tr(language, "filter.select_all"))
                .changed()
            {
                for item in &mut popup.items {
                    item.1 = all_checked;
                }
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    for (value, checked) in &mut popup.items {
                        let text = if value.is_empty() {
                            super::tr(language, "filter.blank")
                        } else {
                            value.clone()
                        };
                        ui.checkbox(checked, text);
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                apply = ui.button(super::tr(language, "filter.ok")).clicked();
                clear = ui.button(super::tr(language, "filter.clear")).clicked();
                close = ui.button(super::tr(language, "filter.close")).clicked();
            });
        });
        if apply {
            view.apply_popup();
        } else if clear {
            view.clear_filter(column);
            *view.popup_mut() = None;
        } else if close {
            *view.popup_mut() = None;
        }
        view.refresh(document);
    }

    // {
    //   責務: [show_editor_grid: CSVのrow・column・cellをvirtualized table gridとして描画し編集操作を処理する。]
    //   処理: [visible row/columnを描画し、検索結果へ移動した直後は選択cellまでscrollし、selection・inline edit・allowed value候補・cell commitを更新する。]
    //   引数: [self: document・selection・editing state。 ui: gridを描画する領域。]
    //   戻り値: [(): table表示と入力操作を反映する。]
    //   副作用: [確定操作時にprocess経由でcellを変更する。]
    // }
    pub(super) fn show_editor_grid(&mut self, ui: &mut egui::Ui) {
        let document = self.document.as_ref().expect("document checked above");
        // 表示だけの並べ替え対応表を文書の現状に合わせる（文書は変更しない）
        self.view.refresh(document);
        let row_count = document.row_count();
        // 絞り込みで隠れた行を除いた表示行数
        let display_rows = self.view.display_row_count(row_count);
        let column_count = document.column_count();
        // 列ごとの幅と折り返し。この1フレームの間は写しを使い、変更は表示状態へ直接書く
        self.view.layout_mut().ensure(column_count);
        let layout = self.view.layout().clone();
        let total_width = GUTTER_WIDTH + layout.total(column_count);
        // 列幅の上限は画面の幅
        let max_column_width = ui.available_width();
        // 検索結果へ移動した直後は、選択cellが見える位置までscrollする
        let scroll_target = std::mem::take(&mut self.search.scroll_pending).then(|| {
            let display_row = self.view.display_position(self.selection.row());
            let column = self.selection.column().min(column_count.saturating_sub(1));
            (display_row, column)
        });
        // 折り返しボタンの説明文（翻訳済み）
        let wrap_column_tip = super::tr(self.language, "table.wrap.column");
        let sort_text = super::tr(self.language, "table.sort");
        let filter_text = super::tr(self.language, "table.filter");
        let wrap_text = super::tr(self.language, "table.wrap_short");
        let allowed_values = document
            .allowed_values_for_column(self.selection.column())
            .map(<[String]>::to_vec);
        let mut commit_value = None;
        let mut candidate_popup_anchor = None;
        if !self.editing {
            self.validation_candidates_open = false;
        }

        if row_count == 0 || column_count == 0 {
            ui.label(self.t("table.empty"));
        }
        if let Some(text) = self.view.status_text(self.selection.row(), self.language) {
            ui.label(text);
        }

        Self::show_filter_popup(&mut self.view, ui.ctx(), document, self.language);

        egui::ScrollArea::horizontal()
            .id_salt("table_grid_horizontal")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.set_min_width(total_width.max(viewport.width()));
                let first_column =
                    layout.column_at((viewport.min.x - GUTTER_WIDTH).max(0.0), column_count);
                let last_column = layout
                    .column_at((viewport.max.x - GUTTER_WIDTH).max(0.0), column_count)
                    .saturating_add(2)
                    .min(column_count);

                let palette = table_style::palette_of(ui);
                // 本文の行の間に隙間を作らず、区切りは細い線だけにする
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                let head = CellStyle {
                    fill: palette.header,
                    bold: true,
                    wrap: false,
                    color: palette.text,
                    size: theme::FONT_BODY,
                };
                // 見出しの操作ラベルの幅（文字の幅に合わせる）
                let sort_width =
                    table_style::text_width(ui, &sort_text, theme::FONT_CAPTION) + CONTROL_PADDING;
                let filter_width = table_style::text_width(ui, &filter_text, theme::FONT_CAPTION)
                    + CONTROL_PADDING;
                let wrap_width =
                    table_style::text_width(ui, &wrap_text, theme::FONT_CAPTION) + CONTROL_PADDING;
                let controls_width = sort_width + filter_width + wrap_width;
                ui.horizontal(|ui| {
                    // 角は行番号の列を示すだけにする（表全体の折り返しは表ツールバーにある）
                    table_style::flat_cell(ui, [GUTTER_WIDTH, ROW_HEIGHT].into(), "#", head);
                    ui.add_space(layout.offset(first_column));
                    for column in first_column..last_column {
                        let label = column_label(column);
                        let selected = self.selection.column() == column;
                        let filtered = self.view.filter_for(column).is_some();
                        let wrapped = layout.is_wrapped(column);
                        let column_width = layout.width(column);
                        let mut sort_clicked = false;
                        let mut filter_clicked = false;
                        let cell = ui.scope(|ui| {
                            let name_style = CellStyle {
                                fill: if selected {
                                    palette.emphasis
                                } else {
                                    palette.header
                                },
                                ..head
                            };
                            sort_clicked = table_style::flat_cell(
                                ui,
                                [(column_width - controls_width).max(0.0), ROW_HEIGHT].into(),
                                &label,
                                name_style,
                            )
                            .clicked();
                            let control = |active: bool| CellStyle {
                                fill: if active {
                                    palette.emphasis
                                } else {
                                    palette.header
                                },
                                bold: false,
                                wrap: false,
                                color: if active {
                                    palette.accent
                                } else {
                                    palette.subtext
                                },
                                size: theme::FONT_CAPTION,
                            };
                            sort_clicked |= table_style::flat_cell(
                                ui,
                                [sort_width, ROW_HEIGHT].into(),
                                &sort_text,
                                control(false),
                            )
                            .clicked();
                            // 絞り込み。押すとその列の値の一覧を開く（絞り込み中は強調）
                            filter_clicked = table_style::flat_cell(
                                ui,
                                [filter_width, ROW_HEIGHT].into(),
                                &filter_text,
                                control(filtered),
                            )
                            .clicked();
                            // 折り返し。その列の折り返しを切り替える
                            if table_style::flat_cell(
                                ui,
                                [wrap_width, ROW_HEIGHT].into(),
                                &wrap_text,
                                control(wrapped),
                            )
                            .on_hover_text(wrap_column_tip.as_str())
                            .clicked()
                            {
                                self.view.layout_mut().toggle_column(column);
                            }
                        });
                        // 列の右端のドラッグで幅を変え、ダブルクリックで中身に合わせる
                        let rect = cell.response.rect;
                        let handle = egui::Rect::from_x_y_ranges(
                            (rect.right() - RESIZE_HANDLE_HALF_WIDTH)
                                ..=(rect.right() + RESIZE_HANDLE_HALF_WIDTH),
                            rect.y_range(),
                        );
                        let handle_response = ui.interact(
                            handle,
                            ui.id().with(("column_resize", column)),
                            egui::Sense::click_and_drag(),
                        );
                        if handle_response.hovered() || handle_response.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        // 下限は見出しの文字が読める幅
                        let font = egui::FontId::proportional(theme::FONT_BODY);
                        let text_color = ui.visuals().text_color();
                        let header_width = ui
                            .painter()
                            .layout_no_wrap(label.clone(), font.clone(), text_color)
                            .size()
                            .x;
                        let min_width = header_width + CELL_TEXT_PADDING + controls_width;
                        if handle_response.double_clicked() {
                            let mut content = 0.0_f32;
                            for content_row in 0..row_count {
                                if let Some(text) = document.cell(content_row, column) {
                                    let width = ui
                                        .painter()
                                        .layout_no_wrap(text.to_owned(), font.clone(), text_color)
                                        .size()
                                        .x;
                                    content = content.max(width);
                                }
                            }
                            self.view.layout_mut().fit_width(
                                column,
                                content,
                                CELL_TEXT_PADDING,
                                min_width,
                                max_column_width,
                            );
                        } else if handle_response.dragged() {
                            self.view.layout_mut().set_width(
                                column,
                                column_width + handle_response.drag_delta().x,
                                min_width,
                                max_column_width,
                            );
                        }
                        if filter_clicked {
                            self.view.open_popup(document, column);
                        }
                        if sort_clicked {
                            // 列見出しのクリックで表示だけの並べ替えを切り替える
                            self.view.toggle(column);
                            self.view.refresh(document);
                            let row = self.selection.row();
                            update_selection(
                                &mut self.selection,
                                &mut self.selection_anchor,
                                &mut self.reference_input,
                                &mut self.editing,
                                CellRef::new(row, column),
                                false,
                                (row_count, column_count),
                            );
                        }
                    }
                });

                // 折り返し中だけ、表示行ごとの高さを先に求める（文書は読むだけ）
                let wrap_active = layout.any_wrapped(column_count);
                let heights: Vec<f32> = if wrap_active {
                    (0..display_rows)
                        .map(|display_row| {
                            let row = self.view.document_row(display_row);
                            layout.row_height(column_count, |column| document.cell(row, column))
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                // 1行ぶんの描画。row_h はその行の高さ（折り返しが無ければ ROW_HEIGHT）
                let mut render_row = |ui: &mut egui::Ui, display_row: usize, row_h: f32| {
                    // 表示行を文書の行番号へ戻す。以降の選択・編集・書込みは文書の行番号を使う
                    let row = self.view.document_row(display_row);
                    ui.horizontal(|ui| {
                        let row_header = table_style::flat_cell(
                            ui,
                            [GUTTER_WIDTH, row_h].into(),
                            &self.view.row_number_label(display_row).to_string(),
                            CellStyle {
                                fill: if self.selection.row() == row {
                                    palette.emphasis
                                } else {
                                    palette.header
                                },
                                ..head
                            },
                        );
                        if row_header.clicked() {
                            let column = self.selection.column();
                            update_selection(
                                &mut self.selection,
                                &mut self.selection_anchor,
                                &mut self.reference_input,
                                &mut self.editing,
                                CellRef::new(row, column),
                                false,
                                (row_count, column_count),
                            );
                        }
                        ui.add_space(layout.offset(first_column));

                        for column in first_column..last_column {
                            let reference = CellRef::new(row, column);
                            let value = document.cell(row, column);
                            let range = cell_range(self.selection_anchor, self.selection);
                            let selected = row >= range.0
                                && row <= range.1
                                && column >= range.2
                                && column <= range.3;

                            if self.editing && self.selection == reference && value.is_some() {
                                let candidates = if row > 0 {
                                    allowed_values.as_deref()
                                } else {
                                    None
                                };
                                let has_candidate_rule = candidates.is_some();
                                let mut open_clicked = false;
                                let editor_width = if has_candidate_rule {
                                    layout.width(column) - 24.0
                                } else {
                                    layout.width(column)
                                };
                                ui.horizontal(|ui| {
                                    let response = ui.add_sized(
                                        [editor_width, row_h],
                                        egui::TextEdit::singleline(&mut self.edit_value),
                                    );
                                    response.request_focus();
                                    candidate_popup_anchor = Some(response.rect);
                                    if has_candidate_rule
                                        && ui
                                            .add_sized([24.0, row_h], egui::Button::new("▾"))
                                            .clicked()
                                    {
                                        open_clicked = true;
                                    }
                                });

                                let (alt_down, down, up, enter, escape, tab) = ui.input(|input| {
                                    (
                                        input.modifiers.alt
                                            && input.key_pressed(egui::Key::ArrowDown),
                                        input.key_pressed(egui::Key::ArrowDown),
                                        input.key_pressed(egui::Key::ArrowUp),
                                        input.key_pressed(egui::Key::Enter),
                                        input.key_pressed(egui::Key::Escape),
                                        input.key_pressed(egui::Key::Tab),
                                    )
                                });
                                if open_clicked || has_candidate_rule && alt_down {
                                    self.validation_candidates_open = true;
                                } else if self.validation_candidates_open && has_candidate_rule {
                                    let candidates = candidates.unwrap_or_default();
                                    if down {
                                        self.validation_candidate_index = self
                                            .validation_candidate_index
                                            .saturating_add(1)
                                            .min(candidates.len().saturating_sub(1));
                                    } else if up {
                                        self.validation_candidate_index =
                                            self.validation_candidate_index.saturating_sub(1);
                                    }
                                    if enter {
                                        if let Some(candidate) =
                                            candidates.get(self.validation_candidate_index)
                                        {
                                            commit_value =
                                                Some((row, column, candidate.clone(), false));
                                            self.editing = false;
                                            self.validation_candidates_open = false;
                                        }
                                    } else if tab {
                                        let selected = candidates
                                            .get(self.validation_candidate_index)
                                            .cloned()
                                            .unwrap_or_else(|| self.edit_value.clone());
                                        commit_value = Some((row, column, selected, true));
                                        self.editing = false;
                                        self.validation_candidates_open = false;
                                    } else if escape {
                                        self.validation_candidates_open = false;
                                    }
                                } else if enter || tab {
                                    commit_value =
                                        Some((row, column, self.edit_value.clone(), tab));
                                    self.editing = false;
                                    self.validation_candidates_open = false;
                                } else if escape {
                                    self.editing = false;
                                    self.validation_candidates_open = false;
                                }
                            } else {
                                if let Some(value) = value {
                                    let response = table_style::flat_cell(
                                        ui,
                                        [layout.width(column), row_h].into(),
                                        value,
                                        CellStyle {
                                            fill: if selected {
                                                palette.emphasis
                                            } else {
                                                palette.work
                                            },
                                            bold: false,
                                            wrap: layout.is_wrapped(column),
                                            color: palette.text,
                                            size: theme::FONT_BODY,
                                        },
                                    );
                                    if response.clicked() {
                                        let extend = ui.input(|input| input.modifiers.shift);
                                        update_selection(
                                            &mut self.selection,
                                            &mut self.selection_anchor,
                                            &mut self.reference_input,
                                            &mut self.editing,
                                            reference,
                                            extend,
                                            (row_count, column_count),
                                        );
                                    }
                                    if response.double_clicked() {
                                        update_selection(
                                            &mut self.selection,
                                            &mut self.selection_anchor,
                                            &mut self.reference_input,
                                            &mut self.editing,
                                            reference,
                                            false,
                                            (row_count, column_count),
                                        );
                                        self.edit_value = value.to_owned();
                                        self.editing = true;
                                        self.validation_candidates_open = false;
                                        self.validation_candidate_index = document
                                            .allowed_values_for_column(column)
                                            .and_then(|values| {
                                                values
                                                    .iter()
                                                    .position(|candidate| candidate == value)
                                            })
                                            .unwrap_or(0);
                                    }
                                } else {
                                    table_style::flat_cell(
                                        ui,
                                        [layout.width(column), row_h].into(),
                                        "",
                                        CellStyle {
                                            fill: palette.work,
                                            bold: false,
                                            wrap: false,
                                            color: palette.text,
                                            size: theme::FONT_BODY,
                                        },
                                    );
                                }
                            }
                        }
                    });
                };
                if wrap_active {
                    // 折り返し中は行ごとに高さが違うため、見える範囲だけを自前で選んで描く
                    let spacing = ui.spacing().item_spacing.y;
                    egui::ScrollArea::vertical()
                        .id_salt("table_grid_vertical")
                        .auto_shrink([false, false])
                        .show_viewport(ui, |ui, viewport| {
                            let (first, last, top, bottom) = super::column_layout::visible_span(
                                &heights,
                                spacing,
                                viewport.min.y,
                                viewport.max.y,
                            );
                            if let Some((row, _)) = scroll_target {
                                let y = heights.iter().take(row).sum::<f32>();
                                let height = heights.get(row).copied().unwrap_or(ROW_HEIGHT);
                                scroll_to_row(ui, ui.max_rect().top() + y, height);
                            }
                            ui.add_space(top);
                            for (display_row, height) in
                                heights.iter().enumerate().take(last).skip(first)
                            {
                                render_row(ui, display_row, *height);
                            }
                            ui.add_space(bottom);
                        });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("table_grid_vertical")
                        .auto_shrink([false, false])
                        .show_rows(ui, ROW_HEIGHT, display_rows, |ui, visible_rows| {
                            if let Some((row, _)) = scroll_target {
                                // 描画していない行の位置は、先頭の可視行からの差で求める
                                let delta = row as f32 - visible_rows.start as f32;
                                scroll_to_row(
                                    ui,
                                    ui.max_rect().top() + delta * ROW_HEIGHT,
                                    ROW_HEIGHT,
                                );
                            }
                            for display_row in visible_rows {
                                render_row(ui, display_row, ROW_HEIGHT);
                            }
                        });
                }
                // 内側の縦scroll areaは横の要求も消費するため、横は縦の描画後に要求する
                if let Some((_, column)) = scroll_target {
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(
                            ui.max_rect().left() + GUTTER_WIDTH + layout.offset(column),
                            ui.clip_rect().center().y,
                        ),
                        egui::vec2(layout.width(column), 0.0),
                    );
                    ui.scroll_to_rect(rect, None);
                }
            });

        if self.editing && self.validation_candidates_open {
            if let (Some(anchor), Some(candidates)) = (candidate_popup_anchor, allowed_values) {
                let reference = self.selection;
                let language = self.language;
                let context = ui.ctx().clone();
                egui::Area::new(egui::Id::new((
                    "validation-candidates",
                    reference.row(),
                    reference.column(),
                )))
                .order(egui::Order::Foreground)
                .fixed_pos(anchor.left_bottom())
                .show(&context, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(anchor.width());
                        if candidates.is_empty() {
                            ui.weak(super::tr(language, "table.no_allowed_values"));
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt(("validation-candidate-list", reference))
                                .max_height(180.0)
                                .show(ui, |ui| {
                                    for (index, candidate) in candidates.iter().enumerate() {
                                        let selected = index == self.validation_candidate_index;
                                        if ui.selectable_label(selected, candidate).clicked() {
                                            commit_value = Some((
                                                reference.row(),
                                                reference.column(),
                                                candidate.clone(),
                                                false,
                                            ));
                                            self.validation_candidate_index = index;
                                            self.editing = false;
                                            self.validation_candidates_open = false;
                                        }
                                    }
                                });
                        }
                    });
                });
            }
        }

        if let Some((row, column, value, advance_after_tab)) = commit_value {
            if self.set_cell(row, column, value.clone()) {
                if advance_after_tab {
                    self.move_selection_after_tab();
                }
            } else {
                self.editing = true;
                self.edit_value = value;
            }
        }
    }

    // {
    //   責務: [handle_grid_keys: grid操作中のkeyboard shortcutをselection・edit・undo/redoへ適用する。]
    //   処理: [text inputへfocus中・grid外・inline edit中を除外し、navigationとcommand keyをdispatchする。]
    //   引数: [self: mode・selection・document・editing状態。 ctx: key inputとfocus状態を読むegui context。]
    //   戻り値: [(): keyboard inputに応じた画面操作を実行する。]
    // }
    pub(super) fn handle_grid_keys(&mut self, ctx: &egui::Context) {
        if self.mode != WorkspaceMode::TableEditor
            || ctx.wants_keyboard_input()
            || self.file_dialog.is_some()
            || self.transform_panel.is_some()
        {
            return;
        }
        if self.editing {
            return;
        }

        let (undo, redo, edit, cancel, direction, extend, copy, paste_text) = ctx.input(|input| {
            let command = input.modifiers.command;
            let direction = if input.key_pressed(egui::Key::ArrowUp) {
                Some((0isize, -1isize))
            } else if input.key_pressed(egui::Key::ArrowDown) {
                Some((0, 1))
            } else if input.key_pressed(egui::Key::ArrowLeft) {
                Some((-1, 0))
            } else if input.key_pressed(egui::Key::ArrowRight) {
                Some((1, 0))
            } else {
                None
            };
            (
                command && input.key_pressed(egui::Key::Z) && !input.modifiers.shift,
                command
                    && (input.key_pressed(egui::Key::Y)
                        || input.modifiers.shift && input.key_pressed(egui::Key::Z)),
                input.key_pressed(egui::Key::F2) || input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Escape),
                direction,
                input.modifiers.shift,
                command && input.key_pressed(egui::Key::C),
                input.events.iter().find_map(|event| match event {
                    egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                }),
            )
        });

        if copy {
            self.copy_selected_csv_values(ctx);
        } else if let Some(text) = paste_text {
            // Ctrl+Shift+Vは形式を選んで貼り付ける確認画面へ回す。
            self.route_paste_text(text, extend);
        } else if undo {
            self.undo();
        } else if redo {
            self.redo();
        } else if cancel {
            self.editing = false;
        } else if let Some((dx, dy)) = direction {
            // 上下は表示順の隣の行へ動かす（並べ替えなしでは文書順と同じ）
            let next = CellRef::new(
                self.view.neighbor_row(self.selection.row(), dy),
                self.selection.column().saturating_add_signed(dx),
            );
            self.set_selection(next, extend);
        } else if edit {
            let value = self
                .document
                .as_ref()
                .and_then(|document| document.cell(self.selection.row(), self.selection.column()))
                .map(str::to_owned);
            if let Some(value) = value {
                self.begin_edit(&value);
            } else {
                self.set_status(
                    "status.outside_row",
                    &[("cell", &self.selection.to_string())],
                );
            }
        }
    }
}
