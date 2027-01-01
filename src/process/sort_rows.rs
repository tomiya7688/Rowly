//! ```text
//! 責務: [
//! sort_rows: View Sortと同じ並び替えkeyを、single sourceのCSV行順へ明示Commandとして反映する
//! ]
//! 処理: [
//! 1: Sort key（列・方向・比較方式）から、全データ行の新しい並び（RowOrderPlan）をdocumentを変えずに作る
//! 2: 計画をapply_row_order_planで適用し、全行を1回のUndoで並べ替える
//! ]
//! 補足: [
//! Filterは行の削除に使わない。Filterで非表示の行も含めて、全データ行を並べ替える
//! header行（0行目）は動かさず、データ行（1行目以降）だけを並べ替える
//! 同順位の行は元の行順を保つstable sortで、実行のたびに順番が揺れない
//! Number比較では数値として読めないcell（空・文字・NaN・無限大）を、方向に関係なく末尾へ安定配置する
//! 複数physical sourceにまたがるlogical tableは、暗黙に行をsource間で移さず拒否する
//! ]
//! ```
use super::transform_plan::CommitRequest;
use std::cmp::Ordering;

use super::{CsvDocument, DocumentError};

/// ```text
/// 責務: [
/// SortDirection: 並び替えの方向を表す
/// ]
/// フィールド: [
/// Ascending: 昇順
/// Descending: 降順
/// ]
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

/// ```text
/// 責務: [
/// SortKind: cell値の比較方式を表す
/// ]
/// フィールド: [
/// Raw: raw文字列をバイト順で比較する（暗黙の型推論をしない）
/// Number: 数値として明示的に比較する。読めないcellは末尾へまとめる
/// ]
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortKind {
    Raw,
    Number,
}

/// ```text
/// 責務: [
/// SortKey: 並び替えに使う1つのkeyを表す
/// ]
/// フィールド: [
/// column: 比較する列（0始まり）
/// direction: 昇順か降順か
/// kind: 比較方式
/// ]
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SortKey {
    pub column: usize,
    pub direction: SortDirection,
    pub kind: SortKind,
}

/// ```text
/// 責務: [
/// RowOrderPlan: 並び替え後のデータ行の並びを保持する
/// ]
/// フィールド: [
/// keys: 計画に使ったSort key（先頭が最優先）
/// order: 新しい並びの各位置にくる元の行番号（データ行だけ。1以上）
/// ]
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowOrderPlan {
    keys: Vec<SortKey>,
    order: Vec<usize>,
}

impl RowOrderPlan {
    /// ```text
    /// 責務: [
    /// order: 新しい並びの元行番号を返す
    /// ]
    /// 引数: [
    /// ]
    /// 戻り値: [
    /// &[usize]: 新しい位置（データ行の先頭から）ごとの元の行番号
    /// ]
    /// ```
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// ```text
    /// 責務: [
    /// moved_count: 元の位置から動く行数を返す
    /// ]
    /// 引数: [
    /// ]
    /// 戻り値: [
    /// usize: 位置が変わるデータ行の数（0なら適用しても何も変わらない）
    /// ]
    /// ```
    pub fn moved_count(&self) -> usize {
        self.order
            .iter()
            .enumerate()
            .filter(|(position, row)| **row != position + 1)
            .count()
    }
}

/// ```text
/// 責務: [
/// reject_multi_source: 複数physical sourceにまたがる並び替えの反映を拒否する
/// ]
/// 引数: [
/// source_count: logical tableを構成するphysical sourceの数
/// ]
/// 戻り値: [
/// (): single source（1つ）の場合
/// ]
/// エラー: [
/// DocumentError: 2つ以上のsourceにまたがる場合。source内の並び替えか、行を明示的に移すCommandを使う
/// ]
/// ```
pub fn reject_multi_source(source_count: usize) -> Result<(), DocumentError> {
    if source_count > 1 {
        return Err(DocumentError::Edit(format!(
            "the view spans {source_count} physical sources; sort inside each source or use an explicit redistribution command"
        )));
    }
    Ok(())
}

// {
// 責務: [
// parse_number: cell値を有限の数値として読む。読めなければNoneを返す
// ]
// 引数: [
// cell: Option<&str>
// ]
// 戻り値: [
// Option<f64>: 前後の空白を除いて有限の数値として読めた値
// ]
// }
fn parse_number(cell: Option<&str>) -> Option<f64> {
    cell?.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

// {
// 責務: [
// compare_rows: 2つのデータ行をSort keyの順に比較する
// ]
// 引数: [
// document: &CsvDocument
// keys: &[SortKey]
// a: usize
// b: usize
// ]
// 戻り値: [
// Ordering: aがbより前なら Less。全keyが同順位なら Equal（stable sortが元の順を保つ）
// ]
// }
fn compare_rows(document: &CsvDocument, keys: &[SortKey], a: usize, b: usize) -> Ordering {
    for key in keys {
        let left = document.cell(a, key.column);
        let right = document.cell(b, key.column);
        let ordering = match key.kind {
            SortKind::Raw => {
                let base = left.unwrap_or_default().cmp(right.unwrap_or_default());
                match key.direction {
                    SortDirection::Ascending => base,
                    SortDirection::Descending => base.reverse(),
                }
            }
            SortKind::Number => match (parse_number(left), parse_number(right)) {
                (Some(x), Some(y)) => {
                    let base = x.total_cmp(&y);
                    match key.direction {
                        SortDirection::Ascending => base,
                        SortDirection::Descending => base.reverse(),
                    }
                }
                // 読めないcellは方向に関係なく末尾の未解決グループへ置く
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            },
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    Ordering::Equal
}

impl CsvDocument {
    /// ```text
    /// 責務: [
    /// plan_sort_rows: Sort keyで全データ行を並べ替えた場合の行順を、documentを変更せずに計算する
    /// ]
    /// 処理: [
    /// 1: keyが1つ以上で、すべての列がtable内にあるか確認する
    /// 2: header行を除く全データ行（Filterで隠れた行も含む）をstable sortする
    /// ]
    /// 引数: [
    /// keys: Sort key（先頭が最優先）
    /// ]
    /// 戻り値: [
    /// RowOrderPlan: 新しい行順
    /// ]
    /// エラー: [
    /// DocumentError: keyが空、またはtable外の列を含む場合
    /// ]
    /// ```
    pub fn plan_sort_rows(&self, keys: &[SortKey]) -> Result<RowOrderPlan, DocumentError> {
        if keys.is_empty() {
            return Err(DocumentError::Edit(
                "at least one sort key is required to reorder rows".into(),
            ));
        }
        if let Some(key) = keys.iter().find(|key| key.column >= self.column_count()) {
            return Err(DocumentError::Edit(format!(
                "column {} is outside the existing CSV table",
                key.column
            )));
        }
        let mut order: Vec<usize> = (1..self.row_count()).collect();
        order.sort_by(|a, b| compare_rows(self, keys, *a, *b));
        Ok(RowOrderPlan {
            keys: keys.to_vec(),
            order,
        })
    }

    /* {
      "責務": {"apply_row_order_plan": "並び替え計画を共通経路で1回のUndoとして適用する"},
      "処理": ["共通のcommit経路へ計画を渡す"],
      "引数": {"plan": "適用する計画"},
      "戻り値": {"result": "成功時の件数。古い計画や検証違反はエラー"}
    } */
    pub fn apply_row_order_plan(&mut self, plan: &RowOrderPlan) -> Result<usize, DocumentError> {
        self.commit_payload(CommitRequest::Sort(plan))
    }

    /* {
      "責務": {"verify_row_order_plan": "並び替え計画が現在の行と一致するか確認する"},
      "処理": ["現在のdocumentで計画し直して照合する"],
      "引数": {"plan": "照合する計画"},
      "戻り値": {"result": "古い計画ならエラー"}
    } */
    pub(super) fn verify_row_order_plan(&self, plan: &RowOrderPlan) -> Result<(), DocumentError> {
        let current = self.plan_sort_rows(&plan.keys)?;
        if &current != plan {
            return Err(DocumentError::Edit(
                "rows changed after the sort was planned; plan again".into(),
            ));
        }
        Ok(())
    }

    /* {
      "責務": {"write_row_order_plan": "header行を残してデータ行を新しい順へ置き換える"},
      "処理": ["照合済みの計画を書き込む。transactionは共通経路が管理する"],
      "引数": {"plan": "照合済みの計画"},
      "戻り値": {"result": "件数またはエラー"}
    } */
    pub(super) fn write_row_order_plan(
        &mut self,
        plan: &RowOrderPlan,
    ) -> Result<usize, DocumentError> {
        let moved = plan.moved_count();
        if moved == 0 {
            return Ok(0);
        }
        let mut rows: Vec<Vec<String>> = Vec::with_capacity(self.row_count());
        rows.push(
            self.rows()
                .next()
                .map(<[String]>::to_vec)
                .unwrap_or_default(),
        );
        let data: Vec<Vec<String>> = self.rows().skip(1).map(<[String]>::to_vec).collect();
        rows.extend(plan.order.iter().map(|old| data[old - 1].clone()));
        self.replace_contents(rows)?;
        Ok(moved)
    }

    /// ```text
    /// 責務: [
    /// sort_rows: 計画と適用を続けて行い、位置が変わった行数を返す
    /// ]
    /// 引数: [
    /// keys: Sort key
    /// ]
    /// 戻り値: [
    /// usize: 位置が変わった行数
    /// ]
    /// エラー: [
    /// DocumentError: keyが不正、またはvalidationに反する場合（何も変更しない）
    /// ]
    /// ```
    pub fn sort_rows(&mut self, keys: &[SortKey]) -> Result<usize, DocumentError> {
        if self.transaction_active() {
            let plan = self.plan_sort_rows(keys)?;
            return self.apply_row_order_plan(&plan);
        }
        let plan = self.plan_transform(super::transform_plan::TransformOperation::Sort(
            keys.to_vec(),
        ))?;
        let count = self.plan_sort_rows(keys)?.moved_count();
        self.commit_transform(&plan)?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests;
