use tempfile::{TempDir, tempdir};

use crate::process::{CsvDocument, DocumentError};

type TestResult = Result<(), Box<dyn std::error::Error>>;

// {
// 責務: [
// document_with_three_edits: 3回のcell編集を行った保存済み起点のdocumentを作る
// ]
// 引数: [
// ]
// 戻り値: [
// (TempDir, CsvDocument): 一時directoryと、A1を3回編集したdocument
// ]
// }
fn document_with_three_edits() -> Result<(TempDir, CsvDocument), Box<dyn std::error::Error>> {
    let directory = tempdir()?;
    let path = directory.path().join("data.csv");
    std::fs::write(&path, "a,b\n1,2\n")?;
    let mut document = CsvDocument::open(&path)?;
    document.set_cell_a1("A2", "x1")?;
    document.set_cell_a1("A2", "x2")?;
    document.set_cell_a1("A2", "x3")?;
    Ok((directory, document))
}

#[test]
// {
// 責務: [
// history_lists_newest_first_with_labels: 一覧が新しい順で名前と件数を持つことを確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn history_lists_newest_first_with_labels() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;
    document.insert_rows(1, 2)?;

    let entries = document.undo_history();

    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0].position, 0);
    assert_eq!(entries[0].label, "行の挿入");
    assert_eq!(entries[0].changed_count, 2);
    for (index, entry) in entries.iter().enumerate().skip(1) {
        assert_eq!(entry.position, index);
        assert_eq!(entry.label, "セルの編集");
        assert_eq!(entry.changed_count, 1);
    }
    Ok(())
}

#[test]
// {
// 責務: [
// restore_goes_back_and_redo_returns: 時点への復元とredoでの再到達を確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn restore_goes_back_and_redo_returns() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;

    assert_eq!(document.restore_history_position(2)?, 2);
    assert_eq!(document.cell_a1("A2")?, Some("x1"));
    assert!(document.is_dirty());
    assert!(document.can_redo());
    assert_eq!(document.undo_history().len(), 1);

    // 最後まで戻すと、保存済みの内容に一致するためcleanへ戻る（undoと同じ規則）
    assert_eq!(document.restore_history_position(9)?, 1);
    assert_eq!(document.cell_a1("A2")?, Some("1"));
    assert!(!document.is_dirty());

    while document.redo()? {}
    assert_eq!(document.cell_a1("A2")?, Some("x3"));
    assert!(document.is_dirty());
    Ok(())
}

#[test]
// {
// 責務: [
// redo_side_is_listed_and_advance_returns: 復元後のredo一覧と「ここへ進む」の復元を確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn redo_side_is_listed_and_advance_returns() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;
    assert!(document.redo_history().is_empty());

    document.restore_history_position(2)?;
    let entries = document.redo_history();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].position, 1);
    assert_eq!(entries[1].position, 2);
    assert_eq!(entries[0].label, "セルの編集");

    assert_eq!(document.advance_history_position(1)?, 1);
    assert_eq!(document.cell_a1("A2")?, Some("x2"));
    assert_eq!(document.redo_history().len(), 1);

    assert_eq!(document.advance_history_position(9)?, 1);
    assert_eq!(document.cell_a1("A2")?, Some("x3"));
    assert!(document.redo_history().is_empty());
    Ok(())
}

#[test]
// {
// 責務: [
// redo_side_lists_nearest_step_first: 全部戻した後のredo一覧が現在位置に近い手順から並ぶことを確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn redo_side_lists_nearest_step_first() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;

    assert_eq!(document.restore_history_position(3)?, 3);
    assert_eq!(document.cell_a1("A2")?, Some("1"));

    let entries = document.redo_history();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].position, 1);
    assert_eq!(entries[1].position, 2);
    assert_eq!(entries[2].position, 3);
    assert!(entries.iter().all(|entry| entry.label == "セルの編集"));

    // 先頭の「次の1段」へ進むと、最も近い編集（x1）が復元される
    assert_eq!(document.advance_history_position(1)?, 1);
    assert_eq!(document.cell_a1("A2")?, Some("x1"));
    let entries = document.redo_history();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].position, 1);
    assert_eq!(entries[1].position, 2);

    // 次の段（x2）も先頭に並び、進めるとx2が復元される
    assert_eq!(document.advance_history_position(1)?, 1);
    assert_eq!(document.cell_a1("A2")?, Some("x2"));
    Ok(())
}

#[test]
// {
// 責務: [
// advance_is_refused_during_transaction: transaction中の「ここへ進む」拒否を確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn advance_is_refused_during_transaction() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;
    document.restore_history_position(1)?;
    document.begin_transaction()?;

    let result = document.advance_history_position(1);

    assert!(matches!(result, Err(DocumentError::Transaction(_))));
    Ok(())
}

#[test]
// {
// 責務: [
// restore_zero_is_noop: position 0が何もしないことを確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn restore_zero_is_noop() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;

    assert_eq!(document.restore_history_position(0)?, 0);

    assert_eq!(document.cell_a1("A2")?, Some("x3"));
    assert_eq!(document.undo_history().len(), 3);
    assert!(!document.can_redo());
    Ok(())
}

#[test]
// {
// 責務: [
// new_edit_after_restore_discards_redo: 復元後の新しい編集がredoを破棄することを確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn new_edit_after_restore_discards_redo() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;
    document.restore_history_position(2)?;
    assert!(document.can_redo());

    document.set_cell_a1("A2", "new")?;

    assert!(!document.can_redo());
    assert_eq!(document.undo_history().len(), 2);
    assert_eq!(document.cell_a1("A2")?, Some("new"));
    Ok(())
}

#[test]
// {
// 責務: [
// restore_is_refused_during_transaction: transaction中の復元拒否を確認する
// ]
// 引数: [
// ]
// 戻り値: [
// TestResult: 成功時はOk
// ]
// }
fn restore_is_refused_during_transaction() -> TestResult {
    let (_directory, mut document) = document_with_three_edits()?;
    document.begin_transaction()?;

    let result = document.restore_history_position(1);

    assert!(matches!(result, Err(DocumentError::Transaction(_))));
    assert_eq!(document.cell_a1("A2")?, Some("x3"));
    Ok(())
}
