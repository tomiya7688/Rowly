//! 列見出しからの表示だけの絞り込み（Filter）の純粋な核。
//! 文書は読むだけで、CSVの内容・行数・dirty状態を変更しない。

use super::CsvDocument;

/// ```text
/// 責務: [
/// ViewFilter: 1列に対する表示だけの絞り込み条件（残す値の一覧）を保持する
/// ]
/// フィールド: [
/// column: 絞り込む列（0始まり）
/// allowed: 表示に残すセルのraw文字列
/// ]
/// 補足: [
/// 条件に合わない行は隠れるだけで、文書からは削除されない
/// ]
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewFilter {
    pub column: usize,
    pub allowed: Vec<String>,
}

impl ViewFilter {
    /// ```text
    /// 責務: [
    /// is_visible: セルのraw文字列が残す値に含まれるか判定する
    /// ]
    /// 引数: [
    /// cell_raw: セルのraw文字列
    /// ]
    /// 戻り値: [
    /// bool: 表示に残すならtrue
    /// ]
    /// ```
    pub fn is_visible(&self, cell_raw: &str) -> bool {
        self.allowed.iter().any(|value| value == cell_raw)
    }
}

/// ```text
/// 責務: [
/// distinct_values: 絞り込みポップアップ用に、列の値の重複を除いた一覧を返す
/// ]
/// 処理: [
/// 1: 見出し行（0行目）を除くデータ行だけを走査する
/// 2: raw文字列のまま、最初に現れた順で重複を除く（セルが無ければ空文字）
/// ]
/// 引数: [
/// document: 読み取り専用の文書
/// column: 対象列（0始まり）
/// ]
/// 戻り値: [
/// Vec<String>: 値の一覧
/// ]
/// ```
pub fn distinct_values(document: &CsvDocument, column: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut values = Vec::new();
    for row in 1..document.row_count() {
        let value = document.cell(row, column).unwrap_or("");
        if seen.insert(value) {
            values.push(value.to_owned());
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ```text
    /// 責務: [
    /// sample: 見出しと4データ行の2列文書を作る
    /// ]
    /// 戻り値: [
    /// CsvDocument: テスト用文書
    /// ]
    /// ```
    fn sample() -> CsvDocument {
        let rows = [["h", "n"], ["b", "1"], ["a", "2"], ["b", "3"], ["", "4"]]
            .iter()
            .map(|row| row.iter().map(|cell| cell.to_string()).collect())
            .collect();
        CsvDocument::new_unassigned(rows)
    }

    /// ```text
    /// 責務: [
    /// is_visibleが残す値だけを真にし、空文字も区別することを確認する
    /// ]
    /// ```
    #[test]
    fn is_visible_matches_allowed_values() {
        let filter = ViewFilter {
            column: 0,
            allowed: vec!["a".into(), "".into()],
        };
        assert!(filter.is_visible("a"));
        assert!(filter.is_visible(""));
        assert!(!filter.is_visible("b"));
    }

    /// ```text
    /// 責務: [
    /// distinct_valuesが見出しを除き、初出順で重複を除くことを確認する
    /// ]
    /// ```
    #[test]
    fn distinct_values_keep_first_seen_order_without_header() {
        let document = sample();
        assert_eq!(distinct_values(&document, 0), vec!["b", "a", ""]);
        assert!(!distinct_values(&document, 0).contains(&"h".to_string()));
    }

    /// ```text
    /// 責務: [
    /// 値の取得と判定が文書の内容・行数・dirty状態を変えないことを確認する
    /// ]
    /// ```
    #[test]
    fn filter_never_changes_document() {
        let document = sample();
        let before: Vec<_> = (0..5)
            .map(|row| document.cell(row, 0).map(str::to_owned))
            .collect();
        let filter = ViewFilter {
            column: 0,
            allowed: vec!["a".into()],
        };
        let _ = distinct_values(&document, 0);
        for row in 1..document.row_count() {
            let _ = filter.is_visible(document.cell(row, 0).unwrap_or(""));
        }
        let after: Vec<_> = (0..5)
            .map(|row| document.cell(row, 0).map(str::to_owned))
            .collect();
        assert_eq!(before, after);
        assert_eq!(document.row_count(), 5);
        assert!(!document.is_dirty());
    }
}
