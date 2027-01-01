//! View用の列レイアウト(表示・非表示、列順、列幅、固定行・固定列)。CSVには触れない(#247)。
//!
//! 列は見出し(stable identity)で指定し、現在の見出しへ`resolve`で引き直す。
//! 見出しが無い、または複数ある指定は捨てずに休眠(dormant)にする。

use std::collections::{BTreeMap, BTreeSet};

/// 列幅の上限(論理pixel)。
const MAX_COLUMN_WIDTH: f32 = 10_000.0;

/// 非破壊のViewレイアウト。`CsvDocument`を受け取らないため、CSVのraw cell textは変わらない。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewLayout {
    /// 非表示にする列の見出し。
    hidden: BTreeSet<String>,
    /// 表示順の指定。指定の無い列は、指定した列の後ろに物理順で並ぶ。
    order: Vec<String>,
    /// 列幅(論理pixel)。指定の無い列は描画側の既定幅。
    widths: BTreeMap<String, f32>,
    /// 固定する先頭の表示行数。
    frozen_rows: usize,
    /// 固定する左側の表示列数。
    frozen_columns: usize,
}

/// レイアウトの指定の不備。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ViewLayoutError {
    /// 列幅が正で有限な範囲にない。
    #[error("column width must be a positive finite length up to 10000 px")]
    InvalidColumnWidth,
    /// 列順の指定に同じ見出しが複数ある。
    #[error("column order must not contain the same header twice")]
    DuplicateOrder,
}

/// 表示する1列。
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutColumn {
    /// CSV上の物理列位置。
    pub column: usize,
    /// 指定された列幅。Noneは既定幅。
    pub width: Option<f32>,
}

/// 現在の見出しに解決できず休眠した列指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DormantColumnReason {
    /// 見出しが現在のCSVに無い。
    Missing,
    /// 同じ見出しが複数あり、列を特定できない。
    Ambiguous,
}

/// 現在の見出しへ解決したレイアウト。
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedLayout {
    /// 表示順の表示列(非表示の列は含まない)。
    pub columns: Vec<LayoutColumn>,
    /// 固定する先頭の表示行数(表示行数以下)。
    pub frozen_rows: usize,
    /// `columns`の左から固定する列数(表示列数以下)。
    pub frozen_columns: usize,
    /// 休眠した見出しと理由。
    pub dormant: BTreeMap<String, DormantColumnReason>,
}

impl ViewLayout {
    // {
    //   "責務": { "hide_column": "列を非表示にする" },
    //   "処理": ["見出しを非表示の集合へ加える"],
    //   "引数": { "header": "対象列の見出し" },
    //   "戻り値": []
    // }
    pub fn hide_column(&mut self, header: impl Into<String>) {
        self.hidden.insert(header.into());
    }

    // {
    //   "責務": { "show_column": "非表示の列を再表示する" },
    //   "処理": ["見出しを非表示の集合から除く"],
    //   "引数": { "header": "対象列の見出し" },
    //   "戻り値": []
    // }
    pub fn show_column(&mut self, header: &str) {
        self.hidden.remove(header);
    }

    // {
    //   "責務": { "set_column_order": "View上の列順を置き換える" },
    //   "処理": ["見出しの重複を検査する", "列順の指定を置き換える"],
    //   "引数": { "headers": "左から並べる見出し。空なら物理順へ戻す" },
    //   "戻り値": { "result": "成功、または不備" },
    //   "エラー": { "DuplicateOrder": "同じ見出しが複数ある" }
    // }
    pub fn set_column_order(&mut self, headers: Vec<String>) -> Result<(), ViewLayoutError> {
        let mut seen = BTreeSet::new();
        if !headers.iter().all(|header| seen.insert(header)) {
            return Err(ViewLayoutError::DuplicateOrder);
        }
        self.order = headers;
        Ok(())
    }

    // {
    //   "責務": { "set_column_width": "列幅を指定する" },
    //   "処理": ["幅が正で有限かつ上限以下か検査する", "見出しに幅を対応付ける"],
    //   "引数": { "header": "対象列の見出し", "width": "論理pixelの幅" },
    //   "戻り値": { "result": "成功、または不備" },
    //   "エラー": { "InvalidColumnWidth": "幅が範囲外" }
    // }
    pub fn set_column_width(
        &mut self,
        header: impl Into<String>,
        width: f32,
    ) -> Result<(), ViewLayoutError> {
        if !width.is_finite() || width <= 0.0 || width > MAX_COLUMN_WIDTH {
            return Err(ViewLayoutError::InvalidColumnWidth);
        }
        self.widths.insert(header.into(), width);
        Ok(())
    }

    // {
    //   "責務": { "clear_column_width": "列幅の指定を消して既定幅へ戻す" },
    //   "処理": ["見出しの幅の指定を除く"],
    //   "引数": { "header": "対象列の見出し" },
    //   "戻り値": []
    // }
    pub fn clear_column_width(&mut self, header: &str) {
        self.widths.remove(header);
    }

    // {
    //   "責務": { "set_freeze": "固定する先頭行数と左列数を指定する" },
    //   "処理": ["固定数を保持する。行や列は複製しない"],
    //   "引数": { "rows": "固定する先頭の表示行数", "columns": "固定する左側の表示列数" },
    //   "戻り値": []
    // }
    pub fn set_freeze(&mut self, rows: usize, columns: usize) {
        self.frozen_rows = rows;
        self.frozen_columns = columns;
    }

    // {
    //   "責務": { "column_order": "列順の指定(休眠分を含む)を返す" },
    //   "処理": ["保持している指定を参照で返す"],
    //   "引数": {},
    //   "戻り値": { "order": "左から並べる見出し。未指定なら空" }
    // }
    pub fn column_order(&self) -> &[String] {
        &self.order
    }

    // {
    //   "責務": { "freeze": "丸める前の固定行数と固定列数を返す" },
    //   "処理": ["保持している指定をそのまま返す"],
    //   "引数": {},
    //   "戻り値": ["固定行数", "固定列数"]
    // }
    pub fn freeze(&self) -> (usize, usize) {
        (self.frozen_rows, self.frozen_columns)
    }

    // {
    //   "責務": { "resolve": "現在の見出しと表示行数に対する表示列と固定数を求める" },
    //   "処理": [
    //     "指定された見出しのうち、無い・複数あるものを休眠として記録する",
    //     "列順の指定がある列を先に、残りを物理順で並べる",
    //     "非表示の列を除いて幅を付ける",
    //     "固定数を表示行数・表示列数以下に丸める"
    //   ],
    //   "引数": { "headers": "現在のCSVの見出し(物理順)", "row_count": "Viewの表示行数" },
    //   "戻り値": { "layout": "表示列、固定数、休眠した指定" },
    //   "補足": ["指定そのものは変更しないため、見出しが戻れば再び有効になる"]
    // }
    pub fn resolve(&self, headers: &[String], row_count: usize) -> ResolvedLayout {
        // 見出しごとの物理列位置。重複する見出しはNoneにする
        let mut positions: BTreeMap<&str, Option<usize>> = BTreeMap::new();
        for (column, header) in headers.iter().enumerate() {
            positions
                .entry(header)
                .and_modify(|position| *position = None)
                .or_insert(Some(column));
        }

        let mut dormant = BTreeMap::new();
        for header in self
            .hidden
            .iter()
            .chain(&self.order)
            .chain(self.widths.keys())
        {
            let reason = match positions.get(header.as_str()) {
                Some(Some(_)) => continue,
                Some(None) => DormantColumnReason::Ambiguous,
                None => DormantColumnReason::Missing,
            };
            dormant.insert(header.clone(), reason);
        }

        // 一意に解決できた指定を先に置き、残りは物理順のまま後ろへ続ける
        let mut placed = vec![false; headers.len()];
        let mut sequence = Vec::with_capacity(headers.len());
        for header in &self.order {
            if let Some(Some(column)) = positions.get(header.as_str()) {
                placed[*column] = true;
                sequence.push(*column);
            }
        }
        sequence.extend((0..headers.len()).filter(|column| !placed[*column]));

        // 重複する見出しの列には、非表示も幅も適用しない
        let columns: Vec<LayoutColumn> = sequence
            .into_iter()
            .filter_map(|column| {
                let header = headers[column].as_str();
                let unique = positions.get(header) == Some(&Some(column));
                if unique && self.hidden.contains(header) {
                    return None;
                }
                let width = self.widths.get(header).copied().filter(|_| unique);
                Some(LayoutColumn { column, width })
            })
            .collect();

        ResolvedLayout {
            frozen_rows: self.frozen_rows.min(row_count),
            frozen_columns: self.frozen_columns.min(columns.len()),
            columns,
            dormant,
        }
    }
}
