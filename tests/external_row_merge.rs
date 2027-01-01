//! 外部変更と行の追加・削除が重なる3-way mergeで、Local値が失われないことを確認する回帰テスト。

use std::fs;

use rowly::process::CsvDocument;
use tempfile::tempdir;

const BASE: &str = "name,value\na,old\nb,2\nc,3\n";

/* {
  "責務": {"assert_row_conflict": "行構造変更と同一cell競合でLocalがdraftに残り、Undo可能に復元できることを確認する"},
  "処理": ["Baseを開きLocalを編集する", "diskを書き換えて外部同期する", "current・draft・再適用・Undoを確認する"],
  "引数": {"local_extra_row": "Local側でも行を追加するか", "disk": "外部で書き換えるCSV本文"},
  "戻り値": []
} */
fn assert_row_conflict(local_extra_row: bool, disk: &str) {
    let directory = tempdir().unwrap();
    let path = directory.path().join("rows.csv");
    fs::write(&path, BASE).unwrap();
    let mut document = CsvDocument::open(&path).unwrap();
    document.set_cell(1, 1, "local-only").unwrap();
    if local_extra_row {
        document.insert_rows(4, 1).unwrap();
    }
    let local: Vec<Vec<String>> = document.rows().map(<[String]>::to_vec).collect();
    fs::write(&path, disk).unwrap();

    assert!(document.refresh_if_external_change().unwrap());
    // currentはDiskを採用し、Localはdraftに残る
    assert_eq!(document.csv_text().unwrap(), disk);
    let drafts = document.external_conflict_drafts();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].local, local);
    assert!(drafts[0].structural_conflict.is_some());

    document.reapply_local_structural_draft(0).unwrap();
    assert_eq!(document.cell_a1("B2").unwrap(), Some("local-only"));
    assert!(document.undo().unwrap());
    assert_eq!(document.csv_text().unwrap(), disk);
}

/* {"責務": {"disk_row_insertion_with_same_cell_change_keeps_local_draft": "disk側の行追加と同一cell競合を確認する"}, "処理": ["共通の確認関数を呼ぶ"], "引数": {}, "戻り値": []} */
#[test]
fn disk_row_insertion_with_same_cell_change_keeps_local_draft() {
    assert_row_conflict(false, "name,value\na,disk-only\nb,2\nc,3\nd,4\n");
}

/* {"責務": {"disk_row_deletion_with_same_cell_change_keeps_local_draft": "disk側の行削除と同一cell競合を確認する"}, "処理": ["共通の確認関数を呼ぶ"], "引数": {}, "戻り値": []} */
#[test]
fn disk_row_deletion_with_same_cell_change_keeps_local_draft() {
    assert_row_conflict(false, "name,value\na,disk-only\nb,2\n");
}

/* {"責務": {"local_row_insertion_with_same_cell_change_keeps_local_draft": "Local側の行追加と同一cell競合を確認する"}, "処理": ["共通の確認関数を呼ぶ"], "引数": {}, "戻り値": []} */
#[test]
fn local_row_insertion_with_same_cell_change_keeps_local_draft() {
    assert_row_conflict(true, "name,value\na,disk-only\nb,2\nc,3\n");
}
