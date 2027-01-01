//! 編集 → データ整形のpreviewパネル。件数とsampleはTransformPlanの内容だけを表示する。

use eframe::egui;

use crate::gui_commands::{CoreCommand, core_command_text};
use crate::process::remove_duplicates::KeepPolicy;
use crate::process::sort_rows::{SortDirection, SortKey, SortKind};
use crate::process::text_transform::{CaseMode, TextTransform, TransformTarget, TrimMode};
use crate::process::transform_plan::{TransformOperation, TransformPlan, TransformSample};
use crate::process::{CellRange, CellRef};

use super::view_order::ViewSortDirection;
use super::{CsvDocument, Language, RowlyApp, StatusMessage, column_label, tr, tr_args};

// {
//   "責務": { "TransformPanel": "データ整形の入力値と計画を保持する" },
//   "フィールド": { "command": "実行中の操作", "column": "開いた時の選択列（Trim・大文字小文字の対象列とSplitの列）", "range": "開いた時の選択範囲", "use_range": "対象が選択範囲ならtrue", "trim": "空白を除く位置", "case": "大文字小文字の方向", "delimiter": "Splitの区切り", "headers": "Splitの新header", "keep_source": "元列を残すか", "combine": "結合する列（結合順）", "add_column": "結合へ追加する列の選択", "separator": "Combineのseparator", "header": "Combineの新header", "keys": "重複判定のkey列の選択状態", "policy": "残す行", "sort": "開いた時の表示の並べ替え", "plan": "プレビューで作った計画", "error": "計画または確定の拒否理由" }
// }
pub(super) struct TransformPanel {
    command: CoreCommand,
    column: usize,
    range: CellRange,
    use_range: bool,
    trim: TrimMode,
    case: CaseMode,
    delimiter: String,
    headers: Vec<String>,
    keep_source: bool,
    combine: Vec<usize>,
    add_column: usize,
    separator: String,
    header: String,
    keys: Vec<bool>,
    policy: KeepPolicy,
    sort: Option<(usize, ViewSortDirection)>,
    plan: Option<TransformPlan>,
    error: Option<String>,
}

impl TransformPanel {
    // {
    //   "責務": { "operation": "現在の入力値からplan_transformの入力を作る" },
    //   "処理": ["操作ごとに入力値を写す", "View順の反映は表示の並べ替えと同じ列・方向・Raw比較にする"],
    //   "引数": { "self": "入力状態" },
    //   "戻り値": { "operation": "並べ替えが無いViewのView順の反映だけNone" }
    // }
    fn operation(&self) -> Option<TransformOperation> {
        let target = if self.use_range {
            TransformTarget::Range(self.range)
        } else {
            TransformTarget::Column(self.column)
        };
        Some(match self.command {
            CoreCommand::ApplyViewOrder => {
                let (column, direction) = self.sort?;
                TransformOperation::Sort(vec![SortKey {
                    column,
                    direction: match direction {
                        ViewSortDirection::Ascending => SortDirection::Ascending,
                        ViewSortDirection::Descending => SortDirection::Descending,
                    },
                    kind: SortKind::Raw,
                }])
            }
            CoreCommand::TrimText => {
                TransformOperation::Text(target, TextTransform::Trim(self.trim))
            }
            CoreCommand::ChangeCase => {
                TransformOperation::Text(target, TextTransform::Case(self.case))
            }
            CoreCommand::SplitColumn => TransformOperation::Split {
                column: self.column,
                delimiter: self.delimiter.clone(),
                headers: self.headers.clone(),
                keep_source: self.keep_source,
            },
            CoreCommand::CombineColumns => TransformOperation::Combine {
                columns: self.combine.clone(),
                separator: self.separator.clone(),
                header: self.header.clone(),
                keep_sources: self.keep_source,
            },
            CoreCommand::RemoveDuplicates => TransformOperation::RemoveDuplicates(
                self.keys
                    .iter()
                    .enumerate()
                    .filter_map(|(column, checked)| checked.then_some(column))
                    .collect(),
                self.policy,
            ),
            _ => return None,
        })
    }

    // {
    //   "責務": { "preview": "現在の入力で計画を1回だけ作る" },
    //   "処理": ["plan_transformを呼び、成功なら計画、失敗なら理由を保持する"],
    //   "引数": { "self": "入力状態", "document": "読むだけの文書" },
    //   "戻り値": []
    // }
    fn preview(&mut self, document: &CsvDocument) {
        self.plan = None;
        self.error = None;
        let Some(operation) = self.operation() else {
            return;
        };
        match document.plan_transform(operation) {
            Ok(plan) => self.plan = Some(plan),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    // {
    //   "責務": { "blocked_reason": "確定できない理由のカタログキーを返す" },
    //   "処理": ["並べ替えの有無、計画の有無、stale、validation、変更の有無の順に調べる"],
    //   "引数": { "self": "入力状態", "document": "現在の文書" },
    //   "戻り値": { "reason": "確定できる場合はNone" }
    // }
    fn blocked_reason(&self, document: &CsvDocument) -> Option<&'static str> {
        if self.command == CoreCommand::ApplyViewOrder && self.sort.is_none() {
            return Some("transform.no_sort");
        }
        let Some(plan) = self.plan.as_ref() else {
            return Some("transform.reason.no_preview");
        };
        if plan.stamp() != document.transform_stamp() {
            return Some("transform.stale");
        }
        if !plan.validation().is_valid() {
            return Some("transform.reason.invalid");
        }
        let preview = plan.preview();
        let changes = preview.changed_cells
            + preview.moved_rows
            + preview.removed_rows
            + preview.added_columns
            + preview.removed_columns;
        (changes == 0).then_some("transform.reason.no_changes")
    }
}

// {
//   "責務": { "count_items": "0でない件数のカタログキーと値を並べる" },
//   "処理": ["変更cell・移動行・削除行・追加列・削除列の順に0を除く"],
//   "引数": { "plan": "計画" },
//   "戻り値": { "items": "キーと件数の組" }
// }
fn count_items(plan: &TransformPlan) -> Vec<(&'static str, usize)> {
    let preview = plan.preview();
    [
        ("transform.count.changed", preview.changed_cells),
        ("transform.count.moved", preview.moved_rows),
        ("transform.count.removed_rows", preview.removed_rows),
        ("transform.count.added_columns", preview.added_columns),
        ("transform.count.removed_columns", preview.removed_columns),
    ]
    .into_iter()
    .filter(|(_, count)| *count > 0)
    .collect()
}

// {
//   "責務": { "column_name": "列の記号とheaderを組み合わせた表示名を作る" },
//   "処理": ["列記号の後ろに空でないheaderを添える"],
//   "引数": { "document": "文書", "column": "列番号" },
//   "戻り値": { "name": "例としてA: name" }
// }
fn column_name(document: &CsvDocument, column: usize) -> String {
    match document.cell(0, column) {
        Some(header) if !header.is_empty() => format!("{}: {header}", column_label(column)),
        _ => column_label(column),
    }
}

// {
//   "責務": { "quoted": "値の一覧を引用符付きで連結し、空白の違いを見えるようにする" },
//   "処理": ["各値を引用符で囲み、区切り記号でつなぐ"],
//   "引数": { "values": "値の一覧" },
//   "戻り値": { "text": "表示用の文字列" }
// }
fn quoted(values: &[String]) -> String {
    values
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(" | ")
}

// {
//   "責務": { "sample_cells": "sample1件を操作ごとの列の並びへ変換する" },
//   "処理": ["行番号は画面と同じ1始まりにする", "操作ごとの見出しの順に値を並べる"],
//   "引数": { "command": "操作", "sample": "計画のsample" },
//   "戻り値": { "cells": "表の1行" }
// }
fn sample_cells(command: CoreCommand, sample: &TransformSample) -> Vec<String> {
    let number = |row: Option<usize>| row.map(|row| (row + 1).to_string()).unwrap_or_default();
    let row = number(Some(sample.row));
    match command {
        CoreCommand::ApplyViewOrder => {
            vec![row, number(sample.new_row), quoted(&sample.before)]
        }
        CoreCommand::TrimText | CoreCommand::ChangeCase => vec![
            CellRef::new(sample.row, sample.column.unwrap_or_default()).to_string(),
            quoted(&sample.before),
            quoted(&sample.after),
        ],
        CoreCommand::RemoveDuplicates => {
            vec![row, number(sample.kept_row), quoted(&sample.before)]
        }
        _ => vec![row, quoted(&sample.before), quoted(&sample.after)],
    }
}

// {
//   "責務": { "sample_headings": "操作ごとのsample表の見出しキーを返す" },
//   "処理": ["操作に対応する3列の見出しを選ぶ"],
//   "引数": { "command": "操作" },
//   "戻り値": { "keys": "見出しのカタログキー" }
// }
fn sample_headings(command: CoreCommand) -> [&'static str; 3] {
    match command {
        CoreCommand::ApplyViewOrder => [
            "transform.sample.row",
            "transform.sample.new_row",
            "transform.sample.sort_values",
        ],
        CoreCommand::TrimText | CoreCommand::ChangeCase => [
            "transform.sample.cell",
            "transform.sample.before",
            "transform.sample.after",
        ],
        CoreCommand::RemoveDuplicates => [
            "transform.sample.removed_row",
            "transform.sample.kept_row",
            "transform.sample.removed_values",
        ],
        _ => [
            "transform.sample.row",
            "transform.sample.before",
            "transform.sample.after",
        ],
    }
}

// {
//   "責務": { "show_inputs": "操作別の入力欄を描画する" },
//   "処理": ["操作ごとの入力欄を描画して入力値を更新する"],
//   "引数": { "ui": "描画先", "language": "表示言語", "document": "列名に使う文書", "panel": "入力状態" },
//   "戻り値": []
// }
fn show_inputs(
    ui: &mut egui::Ui,
    language: Language,
    document: &CsvDocument,
    panel: &mut TransformPanel,
) {
    let t = |key: &str| tr(language, key);
    match panel.command {
        CoreCommand::ApplyViewOrder => {
            match panel.sort {
                Some((column, direction)) => {
                    let direction = t(match direction {
                        ViewSortDirection::Ascending => "view.sort_ascending",
                        ViewSortDirection::Descending => "view.sort_descending",
                    });
                    ui.label(tr_args(
                        language,
                        "transform.sort_info",
                        &[
                            ("column", &column_name(document, column)),
                            ("direction", &direction),
                        ],
                    ));
                }
                None => {
                    ui.label(t("transform.no_sort"));
                }
            }
            ui.label(t("transform.hidden_rows"));
        }
        CoreCommand::TrimText | CoreCommand::ChangeCase => {
            ui.horizontal(|ui| {
                ui.label(t("transform.target"));
                ui.radio_value(
                    &mut panel.use_range,
                    false,
                    tr_args(
                        language,
                        "transform.target.column",
                        &[("column", &column_name(document, panel.column))],
                    ),
                );
                ui.radio_value(
                    &mut panel.use_range,
                    true,
                    tr_args(
                        language,
                        "transform.target.range",
                        &[("range", &panel.range.to_string())],
                    ),
                );
            });
            ui.horizontal(|ui| {
                if panel.command == CoreCommand::TrimText {
                    ui.label(t("transform.position"));
                    for (mode, key) in [
                        (TrimMode::Both, "transform.position.both"),
                        (TrimMode::Leading, "transform.position.leading"),
                        (TrimMode::Trailing, "transform.position.trailing"),
                    ] {
                        ui.radio_value(&mut panel.trim, mode, t(key));
                    }
                } else {
                    ui.label(t("transform.direction"));
                    ui.radio_value(&mut panel.case, CaseMode::Upper, t("transform.case.upper"));
                    ui.radio_value(&mut panel.case, CaseMode::Lower, t("transform.case.lower"));
                }
            });
        }
        CoreCommand::SplitColumn => {
            ui.horizontal(|ui| {
                ui.label(t("transform.column"));
                egui::ComboBox::from_id_salt("transform_split_column")
                    .selected_text(column_name(document, panel.column))
                    .show_ui(ui, |ui| {
                        for column in 0..document.column_count() {
                            ui.selectable_value(
                                &mut panel.column,
                                column,
                                column_name(document, column),
                            );
                        }
                    });
                ui.label(t("transform.delimiter"));
                ui.add(egui::TextEdit::singleline(&mut panel.delimiter).desired_width(80.0));
            });
            ui.label(t("transform.new_headers"));
            let mut remove = None;
            for (index, header) in panel.headers.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(header).desired_width(200.0));
                    if ui.button(t("transform.remove")).clicked() {
                        remove = Some(index);
                    }
                });
            }
            if let Some(index) = remove {
                panel.headers.remove(index);
            }
            if ui.button(t("transform.add")).clicked() {
                panel.headers.push(String::new());
            }
            ui.checkbox(&mut panel.keep_source, t("transform.keep_source"));
        }
        CoreCommand::CombineColumns => {
            ui.label(t("transform.combine_columns"));
            let mut swap = None;
            let mut remove = None;
            for (index, &column) in panel.combine.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {}", index + 1, column_name(document, column)));
                    if ui
                        .add_enabled(index > 0, egui::Button::new(t("transform.up")))
                        .clicked()
                    {
                        swap = Some((index - 1, index));
                    }
                    let last = index + 1 == panel.combine.len();
                    if ui
                        .add_enabled(!last, egui::Button::new(t("transform.down")))
                        .clicked()
                    {
                        swap = Some((index, index + 1));
                    }
                    if ui.button(t("transform.remove")).clicked() {
                        remove = Some(index);
                    }
                });
            }
            if let Some((first, second)) = swap {
                panel.combine.swap(first, second);
            }
            if let Some(index) = remove {
                panel.combine.remove(index);
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("transform_add_column")
                    .selected_text(column_name(document, panel.add_column))
                    .show_ui(ui, |ui| {
                        for column in 0..document.column_count() {
                            ui.selectable_value(
                                &mut panel.add_column,
                                column,
                                column_name(document, column),
                            );
                        }
                    });
                let listed = panel.combine.contains(&panel.add_column);
                if ui
                    .add_enabled(!listed, egui::Button::new(t("transform.add")))
                    .clicked()
                {
                    panel.combine.push(panel.add_column);
                }
            });
            ui.horizontal(|ui| {
                ui.label(t("transform.separator"));
                ui.add(egui::TextEdit::singleline(&mut panel.separator).desired_width(80.0));
                ui.label(t("transform.new_header"));
                ui.add(egui::TextEdit::singleline(&mut panel.header).desired_width(200.0));
            });
            ui.checkbox(&mut panel.keep_source, t("transform.keep_source"));
        }
        CoreCommand::RemoveDuplicates => {
            ui.label(t("transform.key_columns"));
            egui::ScrollArea::vertical()
                .id_salt("transform_keys")
                .max_height(120.0)
                .show(ui, |ui| {
                    for (column, checked) in panel.keys.iter_mut().enumerate() {
                        ui.checkbox(checked, column_name(document, column));
                    }
                });
            ui.horizontal(|ui| {
                ui.label(t("transform.keep_row"));
                ui.radio_value(
                    &mut panel.policy,
                    KeepPolicy::First,
                    t("transform.keep.first"),
                );
                ui.radio_value(
                    &mut panel.policy,
                    KeepPolicy::Last,
                    t("transform.keep.last"),
                );
            });
        }
        _ => {}
    }
}

// {
//   "責務": { "show_plan": "計画の件数・sample・違反を描画する" },
//   "処理": ["0でない件数を表示する", "sampleを表にして残り件数を示す", "違反cellと拒否理由を表示する"],
//   "引数": { "ui": "描画先", "language": "表示言語", "command": "操作", "plan": "計画" },
//   "戻り値": []
// }
fn show_plan(ui: &mut egui::Ui, language: Language, command: CoreCommand, plan: &TransformPlan) {
    for (key, count) in count_items(plan) {
        ui.label(tr_args(language, key, &[("count", &count.to_string())]));
    }
    let preview = plan.preview();
    if !preview.samples.is_empty() {
        egui::Grid::new("transform_samples")
            .striped(true)
            .show(ui, |ui| {
                for key in sample_headings(command) {
                    ui.strong(tr(language, key));
                }
                ui.end_row();
                for sample in &preview.samples {
                    for cell in sample_cells(command, sample) {
                        ui.label(cell);
                    }
                    ui.end_row();
                }
            });
        let rest = preview.sample_total.saturating_sub(preview.samples.len());
        if rest > 0 {
            ui.label(tr_args(
                language,
                "transform.more",
                &[("count", &rest.to_string())],
            ));
        }
    }
    let validation = plan.validation();
    if !validation.violations.is_empty() {
        ui.colored_label(
            ui.visuals().error_fg_color,
            tr(language, "transform.violations"),
        );
        for violation in validation.violations.iter().take(20) {
            ui.label(format!(
                "{}: {:?} ({:?})",
                violation.cell(),
                violation.value(),
                violation.rule()
            ));
        }
        let rest = validation.violations.len().saturating_sub(20);
        if rest > 0 {
            ui.label(tr_args(
                language,
                "transform.more",
                &[("count", &rest.to_string())],
            ));
        }
    }
    if let Some(message) = &validation.message {
        ui.colored_label(ui.visuals().error_fg_color, message);
    }
}

impl RowlyApp {
    // {
    //   "責務": { "open_transform_panel": "データ整形のpreviewパネルを開く" },
    //   "処理": ["開いた時の選択列・選択範囲・表示の並べ替えを初期値にする"],
    //   "引数": { "self": "画面状態", "command": "データ整形の操作" },
    //   "戻り値": [],
    //   "副作用": { "transform_panel": "パネルの状態を設定する" }
    // }
    pub(super) fn open_transform_panel(&mut self, command: CoreCommand) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let column = self.selection.column();
        let mut keys = vec![false; document.column_count()];
        if let Some(key) = keys.get_mut(column) {
            *key = true;
        }
        self.editing = false;
        self.transform_panel = Some(TransformPanel {
            command,
            column,
            range: CellRange::new(self.selection_anchor, self.selection),
            use_range: false,
            trim: TrimMode::Both,
            case: CaseMode::Upper,
            delimiter: String::new(),
            headers: vec![String::new(), String::new()],
            keep_source: true,
            combine: vec![column],
            add_column: column,
            separator: String::new(),
            header: String::new(),
            keys,
            policy: KeepPolicy::First,
            sort: self.view.view_sort(),
            plan: None,
            error: None,
        });
    }

    // {
    //   "責務": { "show_transform_panel": "modalのpreviewパネルを描画し、プレビュー・確定・キャンセルを処理する" },
    //   "処理": ["説明・入力欄・件数・sample・違反・stale警告・確定とキャンセルの順に描画する", "入力が変わったら計画を捨てる", "Escとキャンセルは何も変えずに閉じる"],
    //   "引数": { "self": "画面状態", "ctx": "描画先" },
    //   "戻り値": []
    // }
    pub(super) fn show_transform_panel(&mut self, ctx: &egui::Context) {
        let Some(mut panel) = self.transform_panel.take() else {
            return;
        };
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let language = self.language;
        let mut preview_requested = false;
        let mut commit_requested = false;
        let max_height = ctx.screen_rect().height() * 0.6;
        let response = egui::Modal::new(egui::Id::new("transform_panel")).show(ctx, |ui| {
            ui.set_max_width(560.0);
            ui.heading(core_command_text(language, panel.command).name);
            ui.label(tr(language, "transform.warning"));
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("transform_body")
                .max_height(max_height)
                .show(ui, |ui| {
                    let before = panel.operation();
                    show_inputs(ui, language, document, &mut panel);
                    // 入力を変えたら、計画とpreviewを捨てる
                    if before != panel.operation() {
                        panel.plan = None;
                        panel.error = None;
                    }
                    preview_requested = ui
                        .add_enabled(
                            panel.operation().is_some(),
                            egui::Button::new(tr(language, "transform.preview")),
                        )
                        .clicked();
                    if let Some(plan) = &panel.plan {
                        show_plan(ui, language, panel.command, plan);
                    }
                });
            if let Some(error) = &panel.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            let reason = panel.blocked_reason(document);
            if let Some(reason) = reason {
                let text = tr(language, reason);
                if reason == "transform.stale" {
                    ui.colored_label(ui.visuals().warn_fg_color, text);
                } else {
                    ui.weak(text);
                }
            }
            let mut cancel = false;
            ui.horizontal(|ui| {
                commit_requested = ui
                    .add_enabled(
                        reason.is_none(),
                        egui::Button::new(tr(language, "transform.commit")),
                    )
                    .clicked();
                cancel = ui.button(tr(language, "transform.cancel")).clicked();
            });
            cancel
        });
        if response.inner || response.should_close() {
            return;
        }
        if preview_requested {
            panel.preview(document);
            // 結果を次のframeで描画する
            ctx.request_repaint();
        }
        self.transform_panel = Some(panel);
        if commit_requested {
            self.commit_transform_panel();
        }
    }

    // {
    //   "責務": { "commit_transform_panel": "パネルの計画をcommit_transformで確定する" },
    //   "処理": ["確定できる状態か確認する", "成功ならパネルを閉じて件数を表示し、画面と再計算を同期する", "失敗ならパネルを残して理由を表示し、計画を捨てる"],
    //   "引数": { "self": "画面状態" },
    //   "戻り値": [],
    //   "副作用": { "document": "成功時に1回のUndoで戻せる変更を行う" }
    // }
    fn commit_transform_panel(&mut self) {
        let (Some(panel), Some(document)) = (self.transform_panel.as_mut(), self.document.as_mut())
        else {
            return;
        };
        if panel.blocked_reason(document).is_some() {
            return;
        }
        let Some(plan) = panel.plan.take() else {
            return;
        };
        let before = self.calculation_engine.clone();
        if let Err(error) = document.commit_transform(&plan) {
            panel.error = Some(error.to_string());
            return;
        }
        self.transform_panel = None;
        self.editing = false;
        let mut status = StatusMessage::new("transform.done", &[]);
        for (key, count) in count_items(&plan) {
            status = status
                .with_suffix(StatusMessage::raw(" "))
                .with_suffix(StatusMessage::new(key, &[("count", &count.to_string())]));
        }
        self.status = match self.refresh_calculation(&before) {
            Ok(()) => status,
            Err(message) => StatusMessage::raw(message),
        };
        self.clamp_selection();
        self.refresh_code_buffer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // {
    //   "責務": { "app": "3行の表を開いた状態の画面を作る" },
    //   "処理": ["空白を含む値と重複行を持つ未保存の表を設定する"],
    //   "引数": {},
    //   "戻り値": { "app": "A2を選択した画面" }
    // }
    fn app() -> RowlyApp {
        let mut app = RowlyApp {
            language: Language::Ja,
            ..RowlyApp::default()
        };
        app.document = Some(CsvDocument::new_unassigned(vec![
            vec!["name".into()],
            vec![" b ".into()],
            vec!["a".into()],
            vec!["a".into()],
        ]));
        app.set_selection(CellRef::new(1, 0), false);
        app
    }

    // {
    //   "責務": { "snapshot": "正本・履歴件数・dirtyを写し取る" },
    //   "処理": ["全行と履歴件数とdirtyを複製する"],
    //   "引数": { "app": "画面" },
    //   "戻り値": { "state": "比較用の状態" }
    // }
    fn snapshot(app: &RowlyApp) -> (Vec<Vec<String>>, usize, bool) {
        let document = app.document.as_ref().expect("document");
        (
            document.rows().map(<[String]>::to_vec).collect(),
            document.undo_history().len(),
            document.is_dirty(),
        )
    }

    // {
    //   "責務": { "press": "1つのkeyを押して離すframeを描画する" },
    //   "処理": ["key eventを入力にしてpanelを1 frame描画する"],
    //   "引数": { "ctx": "egui context", "app": "画面", "key": "押すkey" },
    //   "戻り値": []
    // }
    fn press(ctx: &egui::Context, app: &mut RowlyApp, key: egui::Key) {
        for pressed in [true, false] {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..egui::RawInput::default()
            };
            let _ = ctx.run(input, |ctx| app.show_transform_panel(ctx));
        }
    }

    // {
    //   "責務": { "tab_enter_until": "条件が満たされるまでTabとEnterを繰り返す" },
    //   "処理": ["focusを次へ移してEnterを押し、条件を調べる"],
    //   "引数": { "ctx": "egui context", "app": "画面", "done": "終了条件" },
    //   "戻り値": []
    // }
    fn tab_enter_until(ctx: &egui::Context, app: &mut RowlyApp, done: fn(&RowlyApp) -> bool) {
        for _ in 0..30 {
            press(ctx, app, egui::Key::Tab);
            press(ctx, app, egui::Key::Enter);
            if done(app) {
                return;
            }
        }
        panic!("keyboard操作で到達できません");
    }

    #[test]
    fn keyboard_only_preview_commit_and_single_undo() {
        let ctx = egui::Context::default();
        let mut app = app();
        let original = snapshot(&app);
        app.run_command(&ctx, CoreCommand::TrimText);
        press(&ctx, &mut app, egui::Key::F1);
        tab_enter_until(&ctx, &mut app, |app| {
            app.transform_panel
                .as_ref()
                .is_some_and(|panel| panel.plan.is_some())
        });
        assert_eq!(snapshot(&app), original);
        // 入力欄もEnterで操作できるため、確定内容は実際に作った計画のsampleと照合する
        let expected = app
            .transform_panel
            .as_ref()
            .and_then(|panel| panel.plan.as_ref())
            .map(|plan| plan.preview().samples[0].after[0].clone())
            .expect("sample");
        tab_enter_until(&ctx, &mut app, |app| app.transform_panel.is_none());
        let document = app.document.as_mut().expect("document");
        assert_eq!(document.cell(1, 0), Some(expected.as_str()));
        document.undo().expect("undo");
        assert_eq!(document.cell(1, 0), Some(" b "));
        assert!(!document.can_undo());
    }

    #[test]
    fn escape_closes_without_changes() {
        let ctx = egui::Context::default();
        let mut app = app();
        let original = snapshot(&app);
        app.open_transform_panel(CoreCommand::TrimText);
        press(&ctx, &mut app, egui::Key::F1);
        press(&ctx, &mut app, egui::Key::Escape);
        assert!(app.transform_panel.is_none());
        assert_eq!(snapshot(&app), original);
    }

    #[test]
    fn duplicate_preview_shows_removed_count_before_commit() {
        let mut app = app();
        app.open_transform_panel(CoreCommand::RemoveDuplicates);
        let document = app.document.as_ref().expect("document");
        let panel = app.transform_panel.as_mut().expect("panel");
        panel.preview(document);
        let plan = panel.plan.as_ref().expect("plan");
        assert_eq!(count_items(plan), [("transform.count.removed_rows", 1)]);
        assert_eq!(panel.blocked_reason(document), None);
        assert_eq!(document.row_count(), 4);
        app.commit_transform_panel();
        assert!(app.transform_panel.is_none());
        assert_eq!(app.document.as_ref().expect("document").row_count(), 3);
        assert!(app.status.text(Language::Ja).contains('1'));
    }

    #[test]
    fn stale_and_validation_failure_change_nothing() {
        let mut app = app();
        app.open_transform_panel(CoreCommand::TrimText);
        let panel = app.transform_panel.as_mut().expect("panel");
        panel.preview(app.document.as_ref().expect("document"));
        // 表が変わった後の計画はstaleになる
        app.document
            .as_mut()
            .expect("document")
            .set_cell(2, 0, "z")
            .expect("edit");
        let stale = snapshot(&app);
        let panel = app.transform_panel.as_ref().expect("panel");
        assert_eq!(
            panel.blocked_reason(app.document.as_ref().expect("document")),
            Some("transform.stale")
        );
        app.commit_transform_panel();
        assert!(app.transform_panel.is_some());
        assert_eq!(snapshot(&app), stale);

        app.document
            .as_mut()
            .expect("document")
            .set_validation_rule(
                crate::process::ValidationTarget::Header("name".into()),
                crate::process::ValidationRule::AllowedValues(vec![
                    " b ".into(),
                    "a".into(),
                    "z".into(),
                ]),
            )
            .expect("rule");
        let original = snapshot(&app);
        let document = app.document.as_ref().expect("document");
        let panel = app.transform_panel.as_mut().expect("panel");
        panel.preview(document);
        assert_eq!(
            panel.blocked_reason(document),
            Some("transform.reason.invalid")
        );
        app.commit_transform_panel();
        assert_eq!(snapshot(&app), original);
    }

    #[test]
    fn view_order_needs_a_sort_and_matches_the_screen() {
        let mut app = app();
        app.open_transform_panel(CoreCommand::ApplyViewOrder);
        let document = app.document.as_ref().expect("document");
        let panel = app.transform_panel.as_ref().expect("panel");
        assert_eq!(panel.blocked_reason(document), Some("transform.no_sort"));

        app.view.toggle(0);
        app.open_transform_panel(CoreCommand::ApplyViewOrder);
        let document = app.document.as_ref().expect("document");
        let panel = app.transform_panel.as_mut().expect("panel");
        panel.preview(document);
        app.commit_transform_panel();
        let document = app.document.as_ref().expect("document");
        assert_eq!(document.cell(1, 0), Some(" b "));
        assert_eq!(document.cell(2, 0), Some("a"));
    }
}
