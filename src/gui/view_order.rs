use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::process::{CsvDocument, SortDirection, SortKey, SortKind};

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
}

impl ViewOrderState {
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
    /// 1: 並べ替えなし、または列が表の外なら対応表を空にする
    /// 2: 行数と並べ替え列の内容から指紋を作り、前回と同じなら何もしない
    /// 3: plan_sort_rowsで文書を変更せずに行順を計算する
    /// ]
    /// 引数: [
    /// document: 読み取り専用の文書
    /// ]
    /// 戻り値: [
    /// (): 対応表を更新する
    /// ]
    /// ```
    pub fn refresh(&mut self, document: &CsvDocument) {
        let Some((column, direction)) = self.view_sort else {
            self.view_order.clear();
            self.signature = None;
            return;
        };
        let mut hasher = DefaultHasher::new();
        document.row_count().hash(&mut hasher);
        document.column_count().hash(&mut hasher);
        for row in 1..document.row_count() {
            document.cell(row, column).hash(&mut hasher);
        }
        let signature = hasher.finish();
        if self.signature == Some(signature) {
            return;
        }
        self.signature = Some(signature);
        let direction = match direction {
            ViewSortDirection::Ascending => SortDirection::Ascending,
            ViewSortDirection::Descending => SortDirection::Descending,
        };
        let key = SortKey {
            column,
            direction,
            kind: SortKind::Raw,
        };
        self.view_order = match document.plan_sort_rows(&[key]) {
            Ok(plan) => plan.order().to_vec(),
            Err(_) => Vec::new(),
        };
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
        self.view_order
            .get(display_row - 1)
            .copied()
            .unwrap_or(display_row)
    }

    /// ```text
    /// 責務: [
    /// status_text: 表示並べ替えの状態を利用者向けに説明する
    /// ]
    /// 引数: []
    /// 戻り値: [
    /// Option<String>: 並べ替え中なら説明文、そうでなければNone
    /// ]
    /// ```
    pub fn status_text(&self) -> Option<String> {
        let (column, direction) = self.view_sort?;
        let label = match direction {
            ViewSortDirection::Ascending => "昇順",
            ViewSortDirection::Descending => "降順",
        };
        Some(format!(
            "表示の並べ替え: 列 {} {} (CSVは変わりません)",
            column + 1,
            label
        ))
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
        assert!(state.status_text().expect("status").contains("昇順"));
    }
}
