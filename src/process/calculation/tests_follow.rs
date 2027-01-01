//! document編集・Undo/RedoへのBinding追従を検証する。

use super::{
    CalculationBindingId, CalculationEngine, CalculationExpression, CalculationTarget,
    CalculationTrigger, StructureEdit,
};
use crate::process::{CellRef, CsvDocument};

/*
{
  "責務": { "cell": "A1表記をCellRefへ変換する" },
  "処理": ["文字列を解析する"],
  "引数": { "a1": "A1表記" },
  "戻り値": { "cell": "cell位置" }
}
*/
fn cell(a1: &str) -> CellRef {
    a1.parse().expect("valid reference")
}

/*
{
  "責務": { "bind": "参照元cellをそのまま返すBindingをdsl:<target>で登録する" },
  "処理": ["set_bindingを呼ぶ"],
  "引数": { "engine": "登録先", "document": "対象表", "target": "結果cell", "source": "参照cell" },
  "戻り値": []
}
*/
fn bind(engine: &mut CalculationEngine, document: &CsvDocument, target: &str, source: &str) {
    engine
        .set_binding(
            document,
            CalculationBindingId::new(format!("dsl:{target}")).expect("id"),
            CalculationTarget::Cell(cell(target)),
            CalculationExpression::Cell(cell(source)),
            CalculationTrigger::DependencyChange,
        )
        .expect("binding");
}

/*
{
  "責務": { "fixture": "3行2列の表とA2を参照するB3のBindingを作る" },
  "処理": ["表を作りBindingを登録する"],
  "引数": {},
  "戻り値": ["document", "engine"]
}
*/
fn fixture() -> (CsvDocument, CalculationEngine) {
    let rows = (1..=3)
        .map(|row| vec![row.to_string(), String::new()])
        .collect();
    let document = CsvDocument::new_unassigned(rows);
    let mut engine = CalculationEngine::default();
    bind(&mut engine, &document, "B3", "A2");
    (document, engine)
}

/*
{
  "責務": { "insert_rows_follows_through_undo_redo": "挿入の追従とUndo/Redoを検証する" },
  "処理": ["行挿入、Undo、Redoの各時点の規則を比較する"],
  "引数": {},
  "戻り値": []
}
*/
#[test]
fn insert_rows_follows_through_undo_redo() {
    let (mut document, mut engine) = fixture();
    let original = engine.clone();
    let edit = StructureEdit::InsertRows { index: 0, count: 1 };
    document.edit_structure(edit, &mut engine).expect("edit");
    let edited = engine.clone();
    let id = CalculationBindingId::new("dsl:B4").expect("id");
    assert!(engine.binding(&id).is_some());

    assert!(document.undo_with_calculation(&mut engine).expect("undo"));
    assert!(engine.has_same_rules(&original));
    assert!(document.redo_with_calculation(&mut engine).expect("redo"));
    assert!(engine.has_same_rules(&edited));
}

/*
{
  "責務": { "undo_restores_deleted_reference_and_target": "削除で壊れた参照と取り除いたBindingがUndoで戻ることを検証する" },
  "処理": ["参照先とtargetの削除をそれぞれUndo/Redoする"],
  "引数": {},
  "戻り値": []
}
*/
#[test]
fn undo_restores_deleted_reference_and_target() {
    for index in [1, 2] {
        let (mut document, mut engine) = fixture();
        let original = engine.clone();
        let edit = StructureEdit::DeleteRows { index, count: 1 };
        document.edit_structure(edit, &mut engine).expect("edit");
        let edited = engine.clone();
        assert!(!engine.has_same_rules(&original));

        for _ in 0..2 {
            document.undo_with_calculation(&mut engine).expect("undo");
            assert!(engine.has_same_rules(&original));
            document.redo_with_calculation(&mut engine).expect("redo");
            assert!(engine.has_same_rules(&edited));
        }
        assert_eq!(document.row_count(), 2);
    }
}

/*
{
  "責務": { "later_bindings_follow_undo": "編集後の登録・解除がUndoで正しく扱われることを検証する" },
  "処理": ["編集後にBindingを追加して壊れた規則を解除し、Undoする"],
  "引数": {},
  "戻り値": []
}
*/
#[test]
fn later_bindings_follow_undo() {
    let (mut document, mut engine) = fixture();
    let edit = StructureEdit::DeleteRows { index: 1, count: 1 };
    document.edit_structure(edit, &mut engine).expect("edit");
    let broken = CalculationBindingId::new("dsl:B2").expect("id");
    engine.remove_binding(&broken).expect("unbind");
    bind(&mut engine, &document, "A2", "A1");

    let history = document
        .restore_history_position_with_calculation(1, &mut engine)
        .expect("undo");
    assert_eq!(history, 1);
    let moved = CalculationBindingId::new("dsl:A3").expect("id");
    assert!(engine.binding(&moved).is_some());
    // 利用者が解除した規則は復活させない。
    assert!(
        engine
            .binding(&CalculationBindingId::new("dsl:B3").expect("id"))
            .is_none()
    );
}
