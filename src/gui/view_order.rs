use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::process::view_filter::{ViewFilter, distinct_values};
use crate::process::{CsvDocument, SortDirection, SortKey, SortKind};

use super::{Language, tr, tr_args};

/// ```text
/// 責務: [
/// ViewSortDirection: 表示だけの並べ替えの方向を表す（並べ替えなしはOptionのNoneで表す）
/// ]
/// フィールド: [
/// Ascending: 昇順
/// Descending: 降順
/// ]
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewSortDirection {
    Ascending,
    Descending,
}

/// ```text
/// 責務: [
/// ViewOrderState: 表示だけの並べ替え状態と、表示位置から文書行への対応表を保持する
/// ]
/// フィールド: [
/// view_sort: 並べ替え中の列と方向。未設定なら元の順序
/// view_order: 表示位置（データ行の先頭から）ごとの文書行番号。1以上
/// signature: view_orderを作った時点の文書の指紋。変化したら作り直す
/// filters: 列ごとの表示絞り込み（複数列はAND）
/// mapped: 対応表を使うか（並べ替えか絞り込みが有効）。有効なら全行が隠れても空の表を使う
/// total_rows: 絞り込み前のデータ行数（状態表示用）
/// popup: 開いている絞り込みポップアップ
/// layout: 列ごとの表示幅と折り返し（表示だけの状態。CSVには書かない）
/// ]
/// 補足: [
/// CSV文書は一切変更しない。文書を読むだけである
/// ]
/// ```
#[derive(Clone, Debug, Default)]
pub struct ViewOrderState {
    view_sort: Option<(usize, ViewSortDirection)>,
    view_order: Vec<usize>,
    signature: Option<u64>,
    filters: Vec<ViewFilter>,
    mapped: bool,
    total_rows: usize,
    popup: Option<FilterPopup>,
    layout: super::column_layout::ColumnLayout,
}

/// ```text
/// 責務: [
/// FilterPopup: 開いている絞り込みポップアップの列と、値ごとのチェック状態を保持する
/// ]
/// フィールド: [
/// column: 対象列（0始まり）
/// items: (値, チェック済みか) の一覧
/// ]
/// ```
#[derive(Clone, Debug)]
pub struct FilterPopup {
    pub column: usize,
    pub items: Vec<(String, bool)>,
}

impl ViewOrderState {
    /// ```text
    /// 責務: [
    /// layout: 列幅と折り返しの状態を読み取り専用で返す
    /// ]
    /// 戻り値: [
    /// &ColumnLayout: 列幅と折り返しの状態
    /// ]
    /// ```
    pub fn layout(&self) -> &super::column_layout::ColumnLayout {
        &self.layout
    }

    /// ```text
    /// 責務: [
    /// layout_mut: 列幅と折り返しの状態を更新用に返す
    /// ]
    /// 戻り値: [
    /// &mut ColumnLayout: 列幅と折り返しの状態。文書は変更しない
    /// ]
    /// ```
    pub fn layout_mut(&mut self) -> &mut super::column_layout::ColumnLayout {
        &mut self.layout
    }

    /// ```text
    /// 責務: [
    /// view_sort: 現在の表示並べ替えを返す
    /// ]
    /// 引数: []
    /// 戻り値: [
    /// Option<(usize, ViewSortDirection)>: 列と方向。並べ替えなしならNone
    /// ]
    /// ```
    #[cfg(test)]
    pub fn view_sort(&self) -> Option<(usize, ViewSortDirection)> {
        self.view_sort
    }

    /// ```text
    /// 責務: [
    /// toggle: 列見出しのクリックで 昇順 -> 降順 -> なし を切り替える
    /// ]
    /// 処理: [
    /// 1: 別の列なら昇順から始める
    /// 2: 同じ列なら昇順 -> 降順 -> なしへ進める
    /// 3: 対応表を無効にする
    /// ]
    /// 引数: [
    /// column: クリックされた列（0始まり）
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する。文書は変更しない
    /// ]
    /// ```
    pub fn toggle(&mut self, column: usize) {
        self.view_sort = match self.view_sort {
            Some((current, ViewSortDirection::Ascending)) if current == column => {
                Some((column, ViewSortDirection::Descending))
            }
            Some((current, ViewSortDirection::Descending)) if current == column => None,
            _ => Some((column, ViewSortDirection::Ascending)),
        };
        self.signature = None;
        self.view_order.clear();
    }

    /// ```text
    /// 責務: [
    /// refresh: 文書の内容に合わせて対応表を必要なときだけ作り直す
    /// ]
    /// 処理: [
    /// 1: 並べ替えも絞り込みも無ければ対応表を空にして終える
    /// 2: 行数・並べ替え列・絞り込み列の内容と条件から指紋を作り、前回と同じなら何もしない
    /// 3: plan_sort_rowsで文書を変更せずに行順を計算する（並べ替えなしは文書順）
    /// 4: 絞り込みに合わない行を表示の一覧から除く（文書からは削除しない）
    /// ]
    /// 引数: [
    /// document: 読み取り専用の文書
    /// ]
    /// 戻り値: [
    /// (): 対応表を更新する
    /// ]
    /// ```
    pub fn refresh(&mut self, document: &CsvDocument) {
        // 表の外の列の絞り込みは無効として捨てる
        self.filters
            .retain(|filter| filter.column < document.column_count());
        if self.view_sort.is_none() && self.filters.is_empty() {
            self.view_order.clear();
            self.signature = None;
            self.mapped = false;
            self.total_rows = document.row_count().saturating_sub(1);
            return;
        }
        let mut hasher = DefaultHasher::new();
        document.row_count().hash(&mut hasher);
        document.column_count().hash(&mut hasher);
        if let Some((column, direction)) = self.view_sort {
            column.hash(&mut hasher);
            (direction == ViewSortDirection::Ascending).hash(&mut hasher);
            for row in 1..document.row_count() {
                document.cell(row, column).hash(&mut hasher);
            }
        }
        for filter in &self.filters {
            filter.column.hash(&mut hasher);
            filter.allowed.hash(&mut hasher);
            for row in 1..document.row_count() {
                document.cell(row, filter.column).hash(&mut hasher);
            }
        }
        let signature = hasher.finish();
        self.mapped = true;
        self.total_rows = document.row_count().saturating_sub(1);
        if self.signature == Some(signature) {
            return;
        }
        self.signature = Some(signature);
        // 並べ替えなしは文書順、ありはplan_sort_rowsの順
        let mut order: Vec<usize> = (1..document.row_count()).collect();
        if let Some((column, direction)) = self.view_sort {
            let direction = match direction {
                ViewSortDirection::Ascending => SortDirection::Ascending,
                ViewSortDirection::Descending => SortDirection::Descending,
            };
            let key = SortKey {
                column,
                direction,
                kind: SortKind::Raw,
            };
            if let Ok(plan) = document.plan_sort_rows(&[key]) {
                order = plan.order().to_vec();
            }
        }
        let filters = &self.filters;
        order.retain(|&row| {
            filters
                .iter()
                .all(|filter| filter.is_visible(document.cell(row, filter.column).unwrap_or("")))
        });
        self.view_order = order;
    }

    /// ```text
    /// 責務: [
    /// display_row_count: 見出しを含む表示行数を返す
    /// ]
    /// 引数: [
    /// document_rows: 文書の行数（見出し含む）
    /// ]
    /// 戻り値: [
    /// usize: 対応表があれば見出し+表示中のデータ行数、なければ文書の行数
    /// ]
    /// ```
    pub fn display_row_count(&self, document_rows: usize) -> usize {
        if self.mapped {
            1 + self.view_order.len()
        } else {
            document_rows
        }
    }

    /// ```text
    /// 責務: [
    /// filter_for: 列に設定中の絞り込みを返す
    /// ]
    /// 引数: [
    /// column: 列（0始まり）
    /// ]
    /// 戻り値: [
    /// Option<&ViewFilter>: 設定中ならSome
    /// ]
    /// ```
    pub fn filter_for(&self, column: usize) -> Option<&ViewFilter> {
        self.filters.iter().find(|filter| filter.column == column)
    }

    /// ```text
    /// 責務: [
    /// set_filter: 列の絞り込みを設定する。全値を残すなら絞り込みなしと同じなので解除する
    /// ]
    /// 引数: [
    /// column: 列（0始まり）
    /// allowed: 残す値
    /// all_values: その列の全ての値
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する。文書は変更しない
    /// ]
    /// ```
    pub fn set_filter(&mut self, column: usize, allowed: Vec<String>, all_values: &[String]) {
        self.clear_filter(column);
        if all_values.iter().all(|value| allowed.contains(value)) {
            return;
        }
        self.filters.push(ViewFilter { column, allowed });
        self.signature = None;
    }

    /// ```text
    /// 責務: [
    /// clear_filter: 列の絞り込みを解除する
    /// ]
    /// 引数: [
    /// column: 列（0始まり）
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する
    /// ]
    /// ```
    pub fn clear_filter(&mut self, column: usize) {
        self.filters.retain(|filter| filter.column != column);
        self.signature = None;
    }

    /// ```text
    /// 責務: [
    /// open_popup: 列の絞り込みポップアップを開き、現在の条件でチェックを初期化する
    /// ]
    /// 引数: [
    /// document: 読み取り専用の文書
    /// column: 列（0始まり）
    /// ]
    /// 戻り値: [
    /// (): popupを設定する
    /// ]
    /// ```
    pub fn open_popup(&mut self, document: &CsvDocument, column: usize) {
        let items = distinct_values(document, column)
            .into_iter()
            .map(|value| {
                let checked = self
                    .filter_for(column)
                    .is_none_or(|filter| filter.is_visible(&value));
                (value, checked)
            })
            .collect();
        self.popup = Some(FilterPopup { column, items });
    }

    /// ```text
    /// 責務: [
    /// popup_mut: 開いているポップアップを可変で返す
    /// ]
    /// 戻り値: [
    /// &mut Option<FilterPopup>: ポップアップ状態
    /// ]
    /// ```
    pub fn popup_mut(&mut self) -> &mut Option<FilterPopup> {
        &mut self.popup
    }

    /// ```text
    /// 責務: [
    /// apply_popup: ポップアップのチェック状態を絞り込みとして適用して閉じる
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する。文書は変更しない
    /// ]
    /// ```
    pub fn apply_popup(&mut self) {
        if let Some(popup) = self.popup.take() {
            let all: Vec<String> = popup.items.iter().map(|(value, _)| value.clone()).collect();
            let allowed = popup
                .items
                .into_iter()
                .filter(|(_, checked)| *checked)
                .map(|(value, _)| value)
                .collect();
            self.set_filter(popup.column, allowed, &all);
        }
    }

    /// ```text
    /// 責務: [
    /// document_row: 表示行から文書の行番号へ対応させる
    /// ]
    /// 処理: [
    /// 1: 0行目（見出し）は常に0
    /// 2: 対応表があればデータ行の位置から文書行を返す
    /// 3: 対応表が無い、または範囲外なら表示行をそのまま返す
    /// ]
    /// 引数: [
    /// display_row: 表示上の行（0は見出し行）
    /// ]
    /// 戻り値: [
    /// usize: 文書の行番号（0始まり、見出し行が0）
    /// ]
    /// ```
    pub fn document_row(&self, display_row: usize) -> usize {
        if display_row == 0 {
            return 0;
        }
        if !self.mapped {
            return display_row;
        }
        self.view_order
            .get(display_row - 1)
            .copied()
            .unwrap_or(display_row)
    }

    /// ```text
    /// 責務: [
    /// display_position: 文書行から表示位置へ逆引きする
    /// ]
    /// 処理: [
    /// 1: 0行目（見出し）は常に0
    /// 2: 対応表からその文書行の位置を探し、データ行は位置+1を返す
    /// 3: 対応表が無い、または見つからなければ文書行をそのまま返す
    /// ]
    /// 引数: [
    /// document_row: 文書の行番号（0始まり、見出し行が0）
    /// ]
    /// 戻り値: [
    /// usize: 表示上の行（0は見出し行）
    /// ]
    /// ```
    pub fn display_position(&self, document_row: usize) -> usize {
        if document_row == 0 {
            return 0;
        }
        if !self.mapped {
            return document_row;
        }
        self.view_order
            .iter()
            .position(|&row| row == document_row)
            .map_or(document_row, |index| index + 1)
    }

    /// ```text
    /// 責務: [
    /// neighbor_row: 文書行から表示順で隣の文書行を返す
    /// ]
    /// 処理: [
    /// 1: 対応表が無ければ従来どおり文書行に差分を足す（下端はset_selection側で丸める）
    /// 2: あれば表示位置に差分を足し、先頭行と最終行の範囲に収める
    /// 3: 表示位置を文書行へ戻す（絞り込みで隠れた行は飛ばす）
    /// ]
    /// 引数: [
    /// document_row: 現在の文書行
    /// delta: 表示順での移動量（上が負、下が正）
    /// ]
    /// 戻り値: [
    /// usize: 移動先の文書行。端では同じ行にとどまる
    /// ]
    /// ```
    pub fn neighbor_row(&self, document_row: usize, delta: isize) -> usize {
        if !self.mapped {
            return document_row.saturating_add_signed(delta);
        }
        let last = self.view_order.len();
        let display = self
            .display_position(document_row)
            .saturating_add_signed(delta)
            .min(last);
        self.document_row(display)
    }

    /// ```text
    /// 責務: [
    /// row_number_label: 行見出しに表示する番号を返す
    /// ]
    /// 引数: [
    /// display_row: 表示上の行（0は見出し行）
    /// ]
    /// 戻り値: [
    /// usize: 表示位置の番号（1始まり）。並べ替えなしでは文書の行番号と一致する
    /// ]
    /// ```
    pub fn row_number_label(&self, display_row: usize) -> usize {
        display_row + 1
    }

    /// ```text
    /// 責務: [
    /// status_text: 表示並べ替えの状態と選択中の元の行を利用者向けに説明する
    /// ]
    /// 引数: [
    /// selected_document_row: 選択中セルの文書行（0始まり）
    /// language: 説明文の表示言語（カタログのキー view.* から取り出す）
    /// ]
    /// 戻り値: [
    /// Option<String>: 並べ替え中なら説明文、そうでなければNone。元の行は行見出しと同じ1始まり
    /// ]
    /// ```
    pub fn status_text(&self, selected_document_row: usize, language: Language) -> Option<String> {
        let mut parts = Vec::new();
        if let Some((column, direction)) = self.view_sort {
            let label = tr(
                language,
                match direction {
                    ViewSortDirection::Ascending => "view.sort_ascending",
                    ViewSortDirection::Descending => "view.sort_descending",
                },
            );
            parts.push(tr_args(
                language,
                "view.sort_status",
                &[
                    ("column", &(column + 1).to_string()),
                    ("direction", &label),
                    ("row", &(selected_document_row + 1).to_string()),
                ],
            ));
        }
        if !self.filters.is_empty() {
            let columns: Vec<String> = self
                .filters
                .iter()
                .map(|filter| (filter.column + 1).to_string())
                .collect();
            parts.push(tr_args(
                language,
                "view.filter_status",
                &[
                    ("columns", &columns.join("・")),
                    ("shown", &self.view_order.len().to_string()),
                    ("total", &self.total_rows.to_string()),
                ],
            ));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" / "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ```text
    /// 責務: [
    /// sample: テスト用の3列でなく1列の文書を作る
    /// ]
    /// 引数: []
    /// 戻り値: [
    /// CsvDocument: 見出しと3データ行
    /// ]
    /// ```
    fn sample() -> CsvDocument {
        let rows = [["h"], ["b"], ["c"], ["a"]]
            .iter()
            .map(|row| row.iter().map(|cell| cell.to_string()).collect())
            .collect();
        CsvDocument::new_unassigned(rows)
    }

    /// ```text
    /// 責務: [
    /// 昇順・降順で見出しを除いた表示順になることを確認する
    /// ]
    /// ```
    #[test]
    fn view_order_sorts_without_header() {
        let document = sample();
        let mut state = ViewOrderState::default();
        state.toggle(0);
        state.refresh(&document);
        assert_eq!(state.view_order, vec![3, 1, 2]);
        state.toggle(0);
        state.refresh(&document);
        assert_eq!(state.view_order, vec![2, 1, 3]);
        state.toggle(0);
        state.refresh(&document);
        assert!(state.view_order.is_empty());
        assert_eq!(state.view_sort(), None);
    }

    /// ```text
    /// 責務: [
    /// 並べ替えの切り替えで文書の行とdirty状態が変わらないことを確認する
    /// ]
    /// ```
    #[test]
    fn toggling_does_not_change_document() {
        let document = sample();
        let before: Vec<_> = (0..4)
            .map(|row| document.cell(row, 0).map(str::to_owned))
            .collect();
        let mut state = ViewOrderState::default();
        for _ in 0..3 {
            state.toggle(0);
            state.refresh(&document);
        }
        let after: Vec<_> = (0..4)
            .map(|row| document.cell(row, 0).map(str::to_owned))
            .collect();
        assert_eq!(before, after);
        assert!(!document.is_dirty());
    }

    /// ```text
    /// 責務: [
    /// 表示行から元の文書行へ対応することを確認する
    /// ]
    /// ```
    #[test]
    fn display_row_maps_to_document_row() {
        let document = sample();
        let mut state = ViewOrderState::default();
        assert_eq!(state.document_row(2), 2);
        state.toggle(0);
        state.refresh(&document);
        assert_eq!(state.document_row(0), 0);
        assert_eq!(state.document_row(1), 3);
        assert_eq!(document.cell(state.document_row(1), 0), Some("a"));
        assert_eq!(state.document_row(3), 2);
        assert!(
            state
                .status_text(3, Language::Ja)
                .expect("status")
                .contains("昇順")
        );
    }

    /// ```text
    /// 責務: [
    /// 並べ替え中の上下移動が表示順の隣の行になり、端で止まることを確認する
    /// ]
    /// ```
    #[test]
    fn neighbor_follows_display_order() {
        let document = sample();
        let mut state = ViewOrderState::default();
        state.toggle(0);
        state.refresh(&document);
        // 表示順は文書行 3, 1, 2
        assert_eq!(state.neighbor_row(3, 1), 1);
        assert_eq!(state.neighbor_row(1, 1), 2);
        assert_eq!(state.neighbor_row(2, 1), 2);
        assert_eq!(state.neighbor_row(2, -1), 1);
        // 先頭のデータ行の上は見出し行、見出し行の上は見出し行にとどまる
        assert_eq!(state.neighbor_row(3, -1), 0);
        assert_eq!(state.neighbor_row(0, -1), 0);
        assert_eq!(state.display_position(2), 3);
    }

    /// ```text
    /// 責務: [
    /// 行番号が表示位置になり、状態表示が元の行番号を返すことを確認する
    /// ]
    /// ```
    #[test]
    fn numbers_are_display_positions_and_status_has_original_row() {
        let document = sample();
        let mut state = ViewOrderState::default();
        state.toggle(0);
        state.refresh(&document);
        assert_eq!(state.row_number_label(1), 2);
        assert_eq!(state.row_number_label(3), 4);
        let text = state.status_text(3, Language::Ja).expect("status");
        assert!(text.ends_with("選択中の元の行: 行 4"));
    }

    /// ```text
    /// 責務: [
    /// 並べ替えなしでは従来と同じ移動と番号になることを確認する
    /// ]
    /// ```
    #[test]
    fn unsorted_view_keeps_document_behavior() {
        let state = ViewOrderState::default();
        assert_eq!(state.neighbor_row(2, 1), 3);
        assert_eq!(state.neighbor_row(2, -1), 1);
        assert_eq!(state.neighbor_row(0, -1), 0);
        for row in 0..4 {
            assert_eq!(state.row_number_label(row), row + 1);
            assert_eq!(state.document_row(row), row);
        }
        assert_eq!(state.status_text(2, Language::Ja), None);
    }

    /// ```text
    /// 責務: [
    /// sample2: 見出しと4データ行（列0: b,a,b,c）の文書を作る
    /// ]
    /// ```
    fn sample2() -> CsvDocument {
        let rows = [["h"], ["b"], ["a"], ["b"], ["c"]]
            .iter()
            .map(|row| row.iter().map(|cell| cell.to_string()).collect())
            .collect();
        CsvDocument::new_unassigned(rows)
    }

    /// ```text
    /// 責務: [
    /// 絞り込みで隠れた行が表示から消え、文書には残り、番号が連番になることを確認する
    /// ]
    /// ```
    #[test]
    fn filter_hides_rows_but_keeps_document() {
        let document = sample2();
        let mut state = ViewOrderState::default();
        let all = distinct_values(&document, 0);
        state.set_filter(0, vec!["b".into()], &all);
        state.refresh(&document);
        assert_eq!(state.display_row_count(document.row_count()), 3);
        assert_eq!(state.document_row(1), 1);
        assert_eq!(state.document_row(2), 3);
        assert_eq!(document.row_count(), 5);
        assert_eq!(document.cell(2, 0), Some("a"));
        assert!(!document.is_dirty());
        for display in 0..3 {
            assert_eq!(state.row_number_label(display), display + 1);
        }
        // 矢印移動は隠れた行を飛ばす
        assert_eq!(state.neighbor_row(1, 1), 3);
        assert_eq!(state.neighbor_row(3, 1), 3);
        let text = state.status_text(1, Language::Ja).expect("status");
        assert!(text.contains("絞り込み: 列 1（2 行を表示中 / 全 4 行、CSVは変わりません）"));
    }

    /// ```text
    /// 責務: [
    /// 並べ替えと絞り込みの併用で、表示中の行だけが並び、隠れた行は除かれたままなことを確認する
    /// ]
    /// ```
    #[test]
    fn sort_and_filter_combine() {
        let document = sample2();
        let mut state = ViewOrderState::default();
        let all = distinct_values(&document, 0);
        state.set_filter(0, vec!["b".into(), "c".into()], &all);
        state.toggle(0);
        state.toggle(0);
        state.refresh(&document);
        // 降順: c(4), b(1), b(3)。aの行2は隠れたまま
        assert_eq!(state.document_row(1), 4);
        assert_eq!(state.document_row(2), 1);
        assert_eq!(state.document_row(3), 3);
        assert_eq!(state.display_row_count(document.row_count()), 4);
        state.clear_filter(0);
        state.refresh(&document);
        assert_eq!(state.display_row_count(document.row_count()), 5);
    }

    /// ```text
    /// 責務: [
    /// 全値を残す設定は絞り込みなしになり、全行が隠れても表が空として扱われることを確認する
    /// ]
    /// ```
    #[test]
    fn all_values_means_no_filter_and_empty_filter_hides_all() {
        let document = sample2();
        let mut state = ViewOrderState::default();
        let all = distinct_values(&document, 0);
        state.set_filter(0, all.clone(), &all);
        state.refresh(&document);
        assert!(state.filter_for(0).is_none());
        assert_eq!(state.document_row(2), 2);
        state.set_filter(0, Vec::new(), &all);
        state.refresh(&document);
        assert_eq!(state.display_row_count(document.row_count()), 1);
        assert_eq!(state.neighbor_row(0, 1), 0);
    }
}
