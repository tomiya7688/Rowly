use std::error::Error;

use rowly::process::{
    CellRef, CsvDocument, PasteFormat,
    display_format::DisplayFormat,
    display_settings::{ColumnFormat, DisplaySettings},
};
use tempfile::TempDir;

// {
//   責務: [create_document: 貼り付けの形式検証用のCSVを一時directoryへ作る。],
//   引数: [rows: fixtureの各行とcell値。],
//   戻り値: [Result<(TempDir, CsvDocument), Box<dyn Error>>: fixture、または作成エラー。]
// }
fn create_document(rows: &[&[&str]]) -> Result<(TempDir, CsvDocument), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("paste_format.csv");
    let mut writer = csv::WriterBuilder::new().flexible(true).from_path(&path)?;
    for row in rows {
        writer.write_record(*row)?;
    }
    writer.flush()?;
    drop(writer);
    let document = CsvDocument::open(path)?;
    Ok((directory, document))
}

// {
//   責務: [settings: 列「amount」へ桁区切りの整数書式を持つ表示設定を作る。],
//   戻り値: [DisplaySettings: amount列だけ書式を持つ設定。]
// }
fn settings() -> DisplaySettings {
    DisplaySettings {
        formats: vec![ColumnFormat {
            column: "amount".to_owned(),
            format: DisplayFormat::Integer {
                thousands_separator: true,
            },
        }],
        ..DisplaySettings::default()
    }
}

// {
//   責務: [snapshot: documentの全行を比較用に複製する。]
// }
fn snapshot(document: &CsvDocument) -> Vec<Vec<String>> {
    document.rows().map(<[String]>::to_vec).collect()
}

// {
//   責務: [raw_format_matches_default_paste: 既定のRaw形式が従来のpaste_tsv_valuesと同じ結果になることを検証する。]
// }
#[test]
fn raw_format_matches_default_paste() -> Result<(), Box<dyn Error>> {
    let rows: &[&[&str]] = &[&["amount", "name"], &["0", "x"], &["0", "y"]];
    let (_a, mut legacy) = create_document(rows)?;
    let (_b, mut formatted) = create_document(rows)?;
    let resolved = settings().resolve(&["amount".to_owned(), "name".to_owned()]);
    let text = "1234567\tabc\n42\tdef\n";
    let legacy_cells = legacy.paste_tsv_values(CellRef::new(1, 0), text)?;
    let formatted_cells = formatted.paste_tsv_formatted(
        CellRef::new(1, 0),
        text,
        PasteFormat::Raw,
        Some(&resolved),
    )?;
    assert_eq!(legacy_cells, formatted_cells);
    assert_eq!(snapshot(&legacy), snapshot(&formatted));
    assert_eq!(formatted.cell(1, 0), Some("1234567"));
    Ok(())
}

// {
//   責務: [displayed_format_writes_displayed_text_and_undoes_in_one_step: 表示どおりの貼り付けが表示と同じ文字を書き、1回のUndoで戻ることを検証する。]
// }
#[test]
fn displayed_format_writes_displayed_text_and_undoes_in_one_step() -> Result<(), Box<dyn Error>> {
    let (_dir, mut document) = create_document(&[&["amount", "name"], &["0", "x"], &["0", "y"]])?;
    let before = snapshot(&document);
    let resolved = settings().resolve(&["amount".to_owned(), "name".to_owned()]);
    let text = "1234567\tabc\n42\tdef\n";
    let count = document.count_paste_changes(
        CellRef::new(1, 0),
        text,
        PasteFormat::Displayed,
        Some(&resolved),
    )?;
    assert_eq!(count, 4);
    document.paste_tsv_formatted(
        CellRef::new(1, 0),
        text,
        PasteFormat::Displayed,
        Some(&resolved),
    )?;
    assert_eq!(document.cell(1, 0), Some("1,234,567"));
    assert_eq!(document.cell(1, 1), Some("abc"));
    assert_eq!(document.cell(2, 0), Some("42"));
    assert!(document.undo()?);
    assert_eq!(snapshot(&document), before);
    Ok(())
}
