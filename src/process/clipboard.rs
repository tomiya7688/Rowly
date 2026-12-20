use csv::{ReaderBuilder, Terminator, WriterBuilder};

use super::display_format::NoCustomFormats;
use super::display_settings::ResolvedDisplay;
use super::{CellRange, CellRef, CsvDocument, DocumentError};

// {
//   責務: [PasteFormat: 貼り付けで書き込む値の形式を表す。],
//   フィールド: [Raw: clipboardの値をそのまま書き込む（既定）。 Displayed: 貼り付け先の列の表示書式を適用した表示どおりの文字を書き込む。]
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteFormat {
    Raw,
    Displayed,
}

impl CsvDocument {
    // {
    //   責務: [copy_range_tsv: 指定範囲のCSV値をclipboard用のTSV文字列へ変換する。],
    //   処理: [範囲を確認し、タブ・改行・引用符をTSVの引用規則で符号化する。],
    //   引数: [self: コピー元のCSV document, range: コピーする矩形範囲。],
    //   戻り値: [Result<String, DocumentError>: TSV文字列、または範囲・変換エラー。],
    //   補足: [短い行の欠けた末尾cellは空欄として出力する。計算式と計算結果は参照しない。]
    // }
    pub fn copy_range_tsv(&self, range: CellRange) -> Result<String, DocumentError> {
        if range.end().row() >= self.row_count() || range.end().column() >= self.column_count() {
            return Err(DocumentError::Edit(
                "コピー範囲が既存CSVの行数または列数を超えています".to_owned(),
            ));
        }

        let mut writer = WriterBuilder::new()
            .delimiter(b'\t')
            .terminator(Terminator::Any(b'\n'))
            .from_writer(Vec::new());
        // CSV値を参照して符号化するため、コピーでdocumentや編集履歴は変更されない。
        for row_index in range.start().row()..=range.end().row() {
            let cells = (range.start().column()..=range.end().column())
                .map(|column_index| self.cell(row_index, column_index).unwrap_or(""));
            writer
                .write_record(cells)
                .map_err(|error| DocumentError::Csv(error.to_string()))?;
        }
        let bytes = writer
            .into_inner()
            .map_err(|error| DocumentError::Csv(error.error().to_string()))?;
        String::from_utf8(bytes).map_err(|error| DocumentError::Csv(error.to_string()))
    }

    // {
    //   責務: [paste_tsv_values: clipboardのTSV値を既存CSV cellへ一括適用する。],
    //   処理: [TSVと全対象cellを確認し、CSV全体の検証に成功した場合だけ置換する。],
    //   引数: [self: 更新対象のCSV document, start: 貼り付け先の左上cell, text: TSV文字列。],
    //   戻り値: [Result<Vec<CellRef>, DocumentError>: 変更cell一覧、または解析・範囲・検証エラー。],
    //   副作用: [成功時の全変更を一つのUndo単位として記録する。失敗時はCSVと履歴を保つ。],
    //   補足: [短い行の欠けた末尾cellへ空欄を貼る場合は行を拡張しない。Bindingは操作しない。]
    // }
    pub fn paste_tsv_values(
        &mut self,
        start: CellRef,
        text: &str,
    ) -> Result<Vec<CellRef>, DocumentError> {
        self.paste_tsv_formatted(start, text, PasteFormat::Raw, None)
    }

    // {
    //   責務: [paste_tsv_formatted: 形式を選んでclipboardのTSV値を既存CSV cellへ一括適用する。],
    //   処理: [Rawは値をそのまま、Displayedは貼り付け先の列の表示書式を適用した文字へ変えて、paste_tsv_valuesと同じ検証・置換で書き込む。],
    //   引数: [self: 更新対象のCSV document, start: 貼り付け先の左上cell, text: TSV文字列, format: 書き込む値の形式, display: Displayedで使う解決済みの表示設定（Rawでは参照しない。Noneなら書式なし）。],
    //   戻り値: [Result<Vec<CellRef>, DocumentError>: 変更cell一覧、または解析・範囲・検証エラー。],
    //   副作用: [成功時の全変更を一つのUndo単位として記録する。失敗時はCSVと履歴を保つ。]
    // }
    pub fn paste_tsv_formatted(
        &mut self,
        start: CellRef,
        text: &str,
        format: PasteFormat,
        display: Option<&ResolvedDisplay>,
    ) -> Result<Vec<CellRef>, DocumentError> {
        let changes = self.plan_paste_changes(start, text, format, display)?;
        if changes.is_empty() {
            return Ok(Vec::new());
        }

        // 既存の一括置換APIで最終状態を検証する。header変更時も列名による規則を検証する。
        // 範囲不正・変更なしの貼り付けでは全表snapshotを作らず、redo履歴も保持する。
        let mut rows = self.rows().map(<[String]>::to_vec).collect::<Vec<_>>();
        let mut changed_cells = Vec::with_capacity(changes.len());
        for (reference, value) in changes {
            rows[reference.row()][reference.column()] = value;
            changed_cells.push(reference);
        }
        self.replace_contents(rows)?;
        Ok(changed_cells)
    }

    // {
    //   責務: [count_paste_changes: 形式を選んだ貼り付けで書き込まれるcell数を、documentを変更せずに数える。],
    //   処理: [貼り付けと同じ解析・形式変換・範囲確認を行い、値が変わるcellの数だけを返す。],
    //   引数: [self: 貼り付け先のCSV document, start: 左上cell, text: TSV文字列, format: 書き込む値の形式, display: 解決済みの表示設定。],
    //   戻り値: [Result<usize, DocumentError>: 書き込むcell数、または解析・範囲エラー。]
    // }
    pub fn count_paste_changes(
        &self,
        start: CellRef,
        text: &str,
        format: PasteFormat,
        display: Option<&ResolvedDisplay>,
    ) -> Result<usize, DocumentError> {
        Ok(self.plan_paste_changes(start, text, format, display)?.len())
    }

    // {
    //   責務: [plan_paste_changes: TSVを解析し、形式を適用して、値が変わる既存cellだけを集める。],
    //   処理: [Displayedでは各値へ貼り付け先の列の表示書式を適用し、その後に共通の範囲確認を行う。],
    //   引数: [self: 読み取り専用の貼り付け先, start: 左上cell, text: TSV文字列, format: 値の形式, display: 解決済みの表示設定。],
    //   戻り値: [Result<Vec<(CellRef, String)>, DocumentError>: cellと新値の組、または解析・範囲エラー。]
    // }
    fn plan_paste_changes(
        &self,
        start: CellRef,
        text: &str,
        format: PasteFormat,
        display: Option<&ResolvedDisplay>,
    ) -> Result<Vec<(CellRef, String)>, DocumentError> {
        let mut pasted_rows = parse_clipboard_tsv(text)?;
        if let (PasteFormat::Displayed, Some(display)) = (format, display) {
            // 既存の表示整形を再利用し、貼り付け先の列ごとに表示と同じ文字へ変える。
            for pasted_row in &mut pasted_rows {
                for (offset, value) in pasted_row.iter_mut().enumerate() {
                    let column = start.column().saturating_add(offset);
                    *value = display.format_column(column, value, &NoCustomFormats);
                }
            }
        }
        collect_clipboard_changes(self, start, pasted_rows)
    }
}

// {
//   責務: [parse_clipboard_tsv: clipboardのTSV文字列を行とcell値へ解析する。],
//   処理: [引用されたタブ・改行と行ごとの列数の違いを許容してrecordを読む。],
//   引数: [text: clipboardのTSV文字列。],
//   戻り値: [Result<Vec<Vec<String>>, DocumentError>: 解析した行、またはTSV解析エラー。]
// }
pub(super) fn parse_clipboard_tsv(text: &str) -> Result<Vec<Vec<String>>, DocumentError> {
    ReaderBuilder::new()
        .delimiter(b'\t')
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes())
        .records()
        .map(|record| {
            record
                .map(|record| record.iter().map(str::to_owned).collect())
                .map_err(|error| DocumentError::Csv(error.to_string()))
        })
        .collect()
}

// {
//   責務: [collect_clipboard_changes: 貼り付け範囲を確認し、値が変わる既存cellだけを集める。],
//   処理: [行列の加算overflowと範囲外を拒否し、短い行への空欄の貼り付けを変更なしとする。],
//   引数: [document: 読み取り専用の貼り付け先, start: 左上cell, pasted_rows: 解析済みTSV値。],
//   戻り値: [Result<Vec<(CellRef, String)>, DocumentError>: cellと新値の組、または範囲エラー。]
// }
fn collect_clipboard_changes(
    document: &CsvDocument,
    start: CellRef,
    pasted_rows: Vec<Vec<String>>,
) -> Result<Vec<(CellRef, String)>, DocumentError> {
    if start
        .row()
        .checked_add(pasted_rows.len())
        .is_none_or(|end_row| end_row > document.row_count())
    {
        return Err(DocumentError::Edit(
            "貼り付け範囲がCSVの行数を超えています".to_owned(),
        ));
    }
    let column_count = document.column_count();
    let mut changes = Vec::new();
    for (row_offset, pasted_row) in pasted_rows.into_iter().enumerate() {
        if start
            .column()
            .checked_add(pasted_row.len())
            .is_none_or(|end_column| end_column > column_count)
        {
            return Err(DocumentError::Edit(
                "貼り付け範囲がCSVの列数を超えています".to_owned(),
            ));
        }
        for (column_offset, value) in pasted_row.into_iter().enumerate() {
            let reference = CellRef::new(start.row() + row_offset, start.column() + column_offset);
            match document.cell_ref(reference) {
                Some(before) if before != value => changes.push((reference, value)),
                Some(_) => {}
                None if value.is_empty() => {}
                None => {
                    return Err(DocumentError::Edit(format!(
                        "貼り付け先cell {reference} が存在しません"
                    )));
                }
            }
        }
    }
    Ok(changes)
}

// {
//   責務: [parse_clipboard_tsv_keeping_blank_rows: TSVを解析し、途中の空行を空cell1つの行として保持する。],
//   処理: [recordの間のbyte範囲にある改行を数えて、読み飛ばされた空行を復元する。],
//   引数: [text: clipboardのTSV文字列。],
//   戻り値: [Result<Vec<Vec<String>>, DocumentError>: 解析した行、またはTSV解析エラー。],
//   補足: [末尾の空行は貼り付け元の終端改行とみなして保持しない。1列を外部アプリからcopyした空cellを後続の行がずれないようにする。]
// }
pub(super) fn parse_clipboard_tsv_keeping_blank_rows(
    text: &str,
) -> Result<Vec<Vec<String>>, DocumentError> {
    let mut reader = ReaderBuilder::new()
        .delimiter(b'\t')
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut rows: Vec<Vec<String>> = Vec::new();
    // 直前のrecordが終わったbyte位置。次のrecordの開始までの改行数が読み飛ばされた空行の数になる
    let bytes = text.as_bytes();
    let mut previous_end = 0_usize;
    let mut record = csv::StringRecord::new();
    while reader
        .read_record(&mut record)
        .map_err(|error| DocumentError::Csv(error.to_string()))?
    {
        // csvはrecordの前の空行を読み飛ばすため、前回の終端から続く改行・復帰だけの部分を空行として数える
        let blank_lines = bytes
            .get(previous_end..)
            .unwrap_or_default()
            .iter()
            .take_while(|b| **b == b'\n' || **b == b'\r')
            .filter(|b| **b == b'\n')
            .count();
        rows.extend((0..blank_lines).map(|_| vec![String::new()]));
        previous_end = usize::try_from(reader.position().byte()).unwrap_or(previous_end);
        rows.push(record.iter().map(str::to_owned).collect());
    }
    Ok(rows)
}
