//! 単一 physical source の明示データ変換を同じ確定入口へ集約する。
use super::{
    CombinePlan, CsvDocument, DocumentError, DuplicatePlan, FillPlan, ReplacePlan, ReplaceRequest,
    RowOrderPlan, SplitPlan, TextTransformPlan, ValidationViolation,
    calculation::StructureEdit,
    remove_duplicates::KeepPolicy,
    sort_rows::SortKey,
    text_transform::{TextTransform, TransformTarget},
};

/// 単一 source の識別子と、その document の単調増加する変更世代。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateStamp {
    pub source_instance: u64,
    pub document_revision: u64,
}

/// 操作固有の入力。計画と確定直前の再計画に同じ入力を使う。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransformOperation {
    Sort(Vec<SortKey>),
    Text(TransformTarget, TextTransform),
    RemoveDuplicates(Vec<usize>, KeepPolicy),
    Split {
        column: usize,
        delimiter: String,
        headers: Vec<String>,
        keep_source: bool,
    },
    Combine {
        columns: Vec<usize>,
        separator: String,
        header: String,
        keep_sources: bool,
    },
    Replace(ReplaceRequest),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Payload {
    Sort(RowOrderPlan),
    Text(TextTransformPlan),
    RemoveDuplicates(DuplicatePlan),
    Split(SplitPlan),
    Combine(CombinePlan),
    Replace(ReplacePlan),
}

/// previewに含めるsampleの最大件数。
pub const PREVIEW_SAMPLE_LIMIT: usize = 20;

/* {
  "責務": {"TransformSample": "previewに表示する変更前後の1件"},
  "フィールド": {"row": "計画時の行番号（0始まり）", "column": "cell単位の操作の列番号", "before": "変更前の値の一覧", "after": "変更後の値の一覧", "new_row": "並べ替え後の行番号（View順の反映だけ）", "kept_row": "同じkeyで残る行番号（重複除去だけ）"}
} */
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransformSample {
    pub row: usize,
    pub column: Option<usize>,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub new_row: Option<usize>,
    pub kept_row: Option<usize>,
}

/* {
  "責務": {"TransformPreview": "確定前に表示できる変更件数とsample"},
  "フィールド": {"changed_cells": "変更cell数（並べ替えでは0）", "moved_rows": "移動する行数", "removed_rows": "削除行数", "added_columns": "追加列数", "removed_columns": "削除列数", "samples": "先頭から最大PREVIEW_SAMPLE_LIMIT件のsample", "sample_total": "sampleの対象の全件数"}
} */
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransformPreview {
    pub changed_cells: usize,
    pub moved_rows: usize,
    pub removed_rows: usize,
    pub added_columns: usize,
    pub removed_columns: usize,
    pub samples: Vec<TransformSample>,
    pub sample_total: usize,
}

/* {
  "責務": {"CommitRequest": "共通commit経路が受け取る操作別payloadの借用"},
  "フィールド": {"Sort": "行順", "Text": "文字列変換", "RemoveDuplicates": "重複除去", "Split": "列分割", "Combine": "列結合", "Fill": "Fill/Series/貼り付け", "Replace": "置換"}
} */
#[derive(Clone, Copy)]
pub(super) enum CommitRequest<'a> {
    Sort(&'a RowOrderPlan),
    Text(&'a TextTransformPlan),
    RemoveDuplicates(&'a DuplicatePlan),
    Split(&'a SplitPlan),
    Combine(&'a CombinePlan),
    Fill(&'a FillPlan),
    Replace(&'a ReplacePlan),
}

impl Payload {
    /* {
      "責務": {"request": "保持するpayloadを共通commit経路の入力にする"},
      "処理": ["variantごとに借用する"],
      "引数": {},
      "戻り値": {"CommitRequest": "借用した入力"}
    } */
    fn request(&self) -> CommitRequest<'_> {
        match self {
            Self::Sort(p) => CommitRequest::Sort(p),
            Self::Text(p) => CommitRequest::Text(p),
            Self::RemoveDuplicates(p) => CommitRequest::RemoveDuplicates(p),
            Self::Split(p) => CommitRequest::Split(p),
            Self::Combine(p) => CommitRequest::Combine(p),
            Self::Replace(p) => CommitRequest::Replace(p),
        }
    }
}

/* {
  "責務": {"TransformValidation": "計画時のdry runで得た確定不可の理由"},
  "フィールド": {"violations": "規則に違反するcell", "message": "違反cell一覧を持たない拒否理由"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformValidation {
    pub violations: Vec<ValidationViolation>,
    pub message: Option<String>,
}

impl TransformValidation {
    /* {
      "責務": {"is_valid": "確定できる計画かを返す"},
      "処理": ["違反と拒否理由がどちらも無いか確認する"],
      "引数": {},
      "戻り値": {"bool": "確定できればtrue"}
    } */
    pub fn is_valid(&self) -> bool {
        self.violations.is_empty() && self.message.is_none()
    }

    /* {
      "責務": {"check": "失敗した検証結果をcommitのエラーにする"},
      "処理": ["違反cellがあればValidationRejected、拒否理由があればEditを返す"],
      "引数": {},
      "戻り値": {"result": "確定可能なら空の成功"}
    } */
    fn check(&self) -> Result<(), DocumentError> {
        if !self.violations.is_empty() {
            return Err(DocumentError::ValidationRejected {
                violations: self.violations.clone(),
            });
        }
        match &self.message {
            Some(message) => Err(DocumentError::Edit(message.clone())),
            None => Ok(()),
        }
    }
}

/// 計画内容は生成後に書き換えず、確定時に再生成して照合する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformPlan {
    stamp: StateStamp,
    operation: TransformOperation,
    payload: Payload,
    preview: TransformPreview,
    validation: TransformValidation,
    structure_changes: Vec<StructureEdit>,
}

impl TransformPlan {
    /* {
      "責務": {"validation": "計画時の検証結果を返す"},
      "処理": ["保持する結果を借用する"],
      "引数": {},
      "戻り値": {"TransformValidation": "検証結果"}
    } */
    pub fn validation(&self) -> &TransformValidation {
        &self.validation
    }
    /* {
      "責務": {"structure_changes": "適用順の行・列の構造変更を返す。値や行順だけの変更では空"},
      "処理": ["保持する一覧を借用する"],
      "引数": {},
      "戻り値": {"changes": "StructureEditの一覧"}
    } */
    pub fn structure_changes(&self) -> &[StructureEdit] {
        &self.structure_changes
    }
    /* {
      "責務": {"replace_plan": "置換の計画なら対象・変更前・変更後を返す"},
      "処理": ["payloadが置換なら借用する"],
      "引数": {},
      "戻り値": {"plan": "ReplacePlan。置換以外はNone"}
    } */
    pub fn replace_plan(&self) -> Option<&ReplacePlan> {
        match &self.payload {
            Payload::Replace(plan) => Some(plan),
            _ => None,
        }
    }
    pub fn stamp(&self) -> StateStamp {
        self.stamp
    }
    pub fn operation(&self) -> &TransformOperation {
        &self.operation
    }
    pub fn preview(&self) -> &TransformPreview {
        &self.preview
    }
}

impl CsvDocument {
    /* {
      "責務": {"plan_transform": "現在の表から変換計画を作り、documentは変更しない"},
      "処理": ["操作別plannerでpayloadとpreviewを作る", "構造変更を列挙する", "複製へdry runして検証結果を得る"],
      "引数": {"operation": "操作の入力"},
      "戻り値": {"result": "TransformPlan。対象が不正またはtransaction中はエラー"}
    } */
    pub fn plan_transform(
        &self,
        operation: TransformOperation,
    ) -> Result<TransformPlan, DocumentError> {
        if self.transaction_active() {
            return Err(DocumentError::Transaction(
                "cannot plan a transform during a transaction".into(),
            ));
        }
        let mut preview = TransformPreview::default();
        let payload = match &operation {
            TransformOperation::Sort(keys) => {
                let plan = self.plan_sort_rows(keys)?;
                preview.moved_rows = plan.moved_count();
                Payload::Sort(plan)
            }
            TransformOperation::Text(target, transform) => {
                let plan = self.plan_text_transform(*target, *transform)?;
                preview.changed_cells = plan.change_count();
                Payload::Text(plan)
            }
            TransformOperation::RemoveDuplicates(keys, policy) => {
                let plan = self.plan_remove_duplicates(keys, *policy)?;
                preview.removed_rows = plan.removed_count();
                Payload::RemoveDuplicates(plan)
            }
            TransformOperation::Split {
                column,
                delimiter,
                headers,
                keep_source,
            } => {
                let plan = self.plan_split_column(*column, delimiter, headers, *keep_source)?;
                preview.added_columns = headers.len();
                preview.removed_columns = usize::from(!keep_source);
                preview.changed_cells = plan.pieces.len().saturating_mul(headers.len());
                Payload::Split(plan)
            }
            TransformOperation::Combine {
                columns,
                separator,
                header,
                keep_sources,
            } => {
                let plan = self.plan_combine_columns(columns, separator, header, *keep_sources)?;
                preview.added_columns = 1;
                preview.removed_columns = if *keep_sources { 0 } else { columns.len() };
                preview.changed_cells = plan.values.len();
                Payload::Combine(plan)
            }
            TransformOperation::Replace(request) => {
                let plan = self.plan_replace(request)?;
                preview.changed_cells = plan.changes().len();
                Payload::Replace(plan)
            }
        };
        self.fill_samples(&operation, &payload, &mut preview);
        let structure_changes = structure_changes_of(&payload);
        let validation = match self.scratch_copy().apply_payload(payload.request()) {
            Ok(_) => TransformValidation {
                violations: Vec::new(),
                message: None,
            },
            Err(DocumentError::ValidationRejected { violations }) => TransformValidation {
                violations,
                message: None,
            },
            Err(DocumentError::Edit(message)) => TransformValidation {
                violations: Vec::new(),
                message: Some(message),
            },
            Err(error) => return Err(error),
        };
        Ok(TransformPlan {
            stamp: self.transform_stamp(),
            operation,
            payload,
            preview,
            validation,
            structure_changes,
        })
    }

    /* {
      "責務": {"fill_samples": "計画と同じdocumentからpreviewのsampleと全件数を作る"},
      "処理": ["操作別のpayloadから変更前後を先頭PREVIEW_SAMPLE_LIMIT件まで取り出す", "対象の全件数を数える", "置換はreplace_planで参照できるためsampleを作らない"],
      "引数": {"operation": "操作の入力", "payload": "操作別の計画", "preview": "書き込み先"},
      "戻り値": []
    } */
    fn fill_samples(
        &self,
        operation: &TransformOperation,
        payload: &Payload,
        preview: &mut TransformPreview,
    ) {
        let value = |row: usize, column: usize| self.cell(row, column).unwrap_or("").to_owned();
        match payload {
            Payload::Sort(plan) => {
                let keys = match operation {
                    TransformOperation::Sort(keys) => keys.as_slice(),
                    _ => &[],
                };
                // 新しい位置はデータ行の先頭（1行目）から数える
                let moved = || {
                    plan.order()
                        .iter()
                        .enumerate()
                        .filter(|(position, row)| **row != position + 1)
                };
                preview.sample_total = moved().count();
                preview.samples = moved()
                    .take(PREVIEW_SAMPLE_LIMIT)
                    .map(|(position, &row)| TransformSample {
                        row,
                        before: keys.iter().map(|key| value(row, key.column)).collect(),
                        new_row: Some(position + 1),
                        ..TransformSample::default()
                    })
                    .collect();
            }
            Payload::Text(plan) => {
                preview.sample_total = plan.changes().len();
                preview.samples = plan
                    .changes()
                    .iter()
                    .take(PREVIEW_SAMPLE_LIMIT)
                    .map(|change| TransformSample {
                        row: change.reference.row(),
                        column: Some(change.reference.column()),
                        before: vec![change.before.clone()],
                        after: vec![change.after.clone()],
                        ..TransformSample::default()
                    })
                    .collect();
            }
            Payload::RemoveDuplicates(plan) => {
                preview.sample_total = plan.removed().len();
                preview.samples = plan
                    .removed()
                    .iter()
                    .take(PREVIEW_SAMPLE_LIMIT)
                    .map(|entry| TransformSample {
                        row: entry.row,
                        before: entry.cells.clone(),
                        kept_row: Some(entry.kept_row),
                        ..TransformSample::default()
                    })
                    .collect();
            }
            Payload::Split(plan) => {
                preview.sample_total = plan.pieces.len();
                preview.samples = plan
                    .pieces
                    .iter()
                    .take(PREVIEW_SAMPLE_LIMIT)
                    .map(|(row, pieces)| TransformSample {
                        row: *row,
                        column: Some(plan.column),
                        before: vec![value(*row, plan.column)],
                        after: pieces.clone(),
                        ..TransformSample::default()
                    })
                    .collect();
            }
            Payload::Combine(plan) => {
                preview.sample_total = plan.values.len();
                preview.samples = plan
                    .values
                    .iter()
                    .take(PREVIEW_SAMPLE_LIMIT)
                    .map(|(row, joined)| TransformSample {
                        row: *row,
                        before: plan.columns.iter().map(|c| value(*row, *c)).collect(),
                        after: vec![joined.clone()],
                        ..TransformSample::default()
                    })
                    .collect();
            }
            Payload::Replace(_) => {}
        }
    }

    /* {
      "責務": {"commit_transform": "StateStamp、再計画の一致、検証を確認してから計画を確定する"},
      "処理": ["StateStampを比較する", "再計画して一致を確認する", "検証結果を確認する", "共通経路で1回のUndoとして適用する"],
      "引数": {"plan": "plan_transformで作った計画"},
      "戻り値": {"result": "失敗時は正本・履歴・dirtyを変えないエラー"}
    } */
    pub fn commit_transform(&mut self, plan: &TransformPlan) -> Result<(), DocumentError> {
        if self.transform_stamp() != plan.stamp {
            return Err(DocumentError::Edit(
                "transform state changed; plan again".into(),
            ));
        }
        let current = self.plan_transform(plan.operation.clone())?;
        if current != *plan {
            return Err(DocumentError::Edit(
                "transform plan changed; plan again".into(),
            ));
        }
        plan.validation.check()?;
        self.commit_payload(plan.payload.request()).map(|_| ())
    }

    /* {
      "責務": {"commit_payload": "全ての計画適用が通る唯一の確定経路"},
      "処理": ["payloadが現在のdocumentと一致するか確認する", "適用する"],
      "引数": {"request": "操作別の計画"},
      "戻り値": {"result": "変更件数（cell・行・列）またはエラー"}
    } */
    pub(super) fn commit_payload(
        &mut self,
        request: CommitRequest<'_>,
    ) -> Result<usize, DocumentError> {
        match request {
            CommitRequest::Sort(p) => self.verify_row_order_plan(p)?,
            CommitRequest::Text(p) => self.verify_text_transform_plan(p)?,
            CommitRequest::RemoveDuplicates(p) => self.verify_duplicate_plan(p)?,
            CommitRequest::Split(p) => self.verify_split_plan(p)?,
            CommitRequest::Combine(p) => self.verify_combine_plan(p)?,
            CommitRequest::Fill(p) => self.verify_fill_plan(p)?,
            CommitRequest::Replace(p) => self.verify_replace_plan(p)?,
        }
        self.apply_payload(request)
    }

    /* {
      "責務": {"apply_payload": "照合済みの計画を1件の履歴として書き込む"},
      "処理": ["1回の書込みで済む操作は直接適用する", "複数段の操作はtransactionで包み、失敗時はrollbackする"],
      "引数": {"request": "照合済みの計画"},
      "戻り値": {"result": "変更件数またはエラー"}
    } */
    fn apply_payload(&mut self, request: CommitRequest<'_>) -> Result<usize, DocumentError> {
        // 単一の書込みは原子的で、呼び出し元のtransactionにも参加できる
        match request {
            CommitRequest::Sort(p) => return self.write_row_order_plan(p),
            CommitRequest::Text(p) => return self.write_text_transform_plan(p),
            CommitRequest::Fill(p) => return self.write_fill_plan(p),
            CommitRequest::Replace(p) => return self.write_replace_plan(p),
            CommitRequest::RemoveDuplicates(p) if p.removed_count() == 0 => return Ok(0),
            _ => {}
        }
        self.begin_transaction()?;
        let result = match request {
            CommitRequest::RemoveDuplicates(p) => self.write_duplicate_plan(p),
            CommitRequest::Split(p) => self.write_split_plan(p),
            CommitRequest::Combine(p) => self.write_combine_plan(p),
            CommitRequest::Sort(_)
            | CommitRequest::Text(_)
            | CommitRequest::Fill(_)
            | CommitRequest::Replace(_) => {
                unreachable!("single-write payloads return above")
            }
        };
        match result {
            Ok(count) => {
                self.commit_transaction()?;
                Ok(count)
            }
            Err(error) => Err(match self.rollback_transaction() {
                Ok(()) => error,
                Err(rollback) => {
                    DocumentError::Edit(format!("{error}; rollback also failed: {rollback}"))
                }
            }),
        }
    }
}

/* {
  "責務": {"structure_changes_of": "payloadが行う行・列の構造変更を適用順に列挙する"},
  "処理": ["分割・結合は列の挿入と右からの削除、重複除去は下からの行削除を返す"],
  "引数": {"payload": "操作別の計画"},
  "戻り値": {"changes": "構造変更の一覧"}
} */
fn structure_changes_of(payload: &Payload) -> Vec<StructureEdit> {
    match payload {
        Payload::Sort(_) | Payload::Text(_) | Payload::Replace(_) => Vec::new(),
        Payload::RemoveDuplicates(p) => p
            .removed()
            .iter()
            .rev()
            .map(|entry| StructureEdit::DeleteRows {
                index: entry.row,
                count: 1,
            })
            .collect(),
        Payload::Split(p) => {
            let mut changes = vec![StructureEdit::InsertColumns {
                index: p.column + 1,
                count: p.headers.len(),
            }];
            if !p.keep_source {
                changes.push(StructureEdit::DeleteColumns {
                    index: p.column,
                    count: 1,
                });
            }
            changes
        }
        Payload::Combine(p) => {
            let mut changes = vec![StructureEdit::InsertColumns {
                index: p.columns.iter().copied().max().unwrap_or(0) + 1,
                count: 1,
            }];
            if !p.keep_sources {
                let mut columns = p.columns.clone();
                columns.sort_unstable_by(|a, b| b.cmp(a));
                changes.extend(
                    columns
                        .into_iter()
                        .map(|index| StructureEdit::DeleteColumns { index, count: 1 }),
                );
            }
            changes
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::text_transform::TrimMode;
    use super::super::{ValidationRule, ValidationTarget};
    use super::*;

    fn document() -> CsvDocument {
        CsvDocument::new_unassigned(vec![
            vec!["name".into()],
            vec![" a ".into()],
            vec![" b ".into()],
        ])
    }

    #[test]
    fn transaction_and_rollback_invalidate_plans() {
        let mut doc = document();
        let operation = TransformOperation::Text(
            TransformTarget::Column(0),
            TextTransform::Trim(TrimMode::Both),
        );
        let plan = doc.plan_transform(operation.clone()).unwrap();
        doc.begin_transaction().unwrap();
        doc.set_cell(2, 0, "changed").unwrap();
        assert!(doc.plan_transform(operation).is_err());
        doc.rollback_transaction().unwrap();
        assert!(doc.commit_transform(&plan).is_err());
    }

    #[test]
    fn stale_and_other_document_plans_are_rejected() {
        let mut doc = document();
        let plan = doc
            .plan_transform(TransformOperation::Text(
                TransformTarget::Column(0),
                TextTransform::Trim(TrimMode::Both),
            ))
            .unwrap();
        assert!(document().commit_transform(&plan).is_err());
        doc.set_cell(1, 0, "changed").unwrap();
        doc.undo().unwrap();
        assert!(doc.commit_transform(&plan).is_err());
    }

    #[test]
    fn structural_operations_commit_as_one_undo() {
        let operations = [
            TransformOperation::Split {
                column: 0,
                delimiter: " ".into(),
                headers: vec!["first".into(), "second".into()],
                keep_source: false,
            },
            TransformOperation::Combine {
                columns: vec![0, 1],
                separator: " ".into(),
                header: "combined".into(),
                keep_sources: false,
            },
            TransformOperation::RemoveDuplicates(vec![0], KeepPolicy::First),
        ];
        for operation in operations {
            let mut doc = CsvDocument::new_unassigned(vec![
                vec!["name".into(), "other".into()],
                vec!["a b".into(), "x".into()],
                vec!["a b".into(), "x".into()],
            ]);
            let original = doc.rows().map(<[String]>::to_vec).collect::<Vec<_>>();
            let plan = doc.plan_transform(operation).unwrap();
            doc.commit_transform(&plan).unwrap();
            assert_eq!(doc.undo_history().len(), 1);
            doc.undo().unwrap();
            assert_eq!(
                doc.rows().map(<[String]>::to_vec).collect::<Vec<_>>(),
                original
            );
            doc.redo().unwrap();
            assert!(doc.commit_transform(&plan).is_err());
        }
    }

    #[test]
    fn commit_is_one_undo_and_empty_plan_is_clean() {
        let mut doc = document();
        let operation = TransformOperation::Text(
            TransformTarget::Column(0),
            TextTransform::Trim(TrimMode::Both),
        );
        let plan = doc.plan_transform(operation.clone()).unwrap();
        assert_eq!(plan.preview().changed_cells, 2);
        doc.commit_transform(&plan).unwrap();
        assert_eq!(doc.undo_history().len(), 1);
        let empty = doc.plan_transform(operation).unwrap();
        doc.commit_transform(&empty).unwrap();
        assert_eq!(doc.undo_history().len(), 1);
        doc.undo().unwrap();
        assert_eq!(doc.cell(1, 0), Some(" a "));
    }

    #[test]
    fn invalid_plan_reports_validation_and_changes_nothing() {
        let mut doc = document();
        doc.set_validation_rule(
            ValidationTarget::Header("name".into()),
            ValidationRule::AllowedValues(vec![" a ".into(), " b ".into()]),
        )
        .unwrap();
        let plan = doc
            .plan_transform(TransformOperation::Text(
                TransformTarget::Column(0),
                TextTransform::Trim(TrimMode::Both),
            ))
            .unwrap();
        assert!(!plan.validation().is_valid());
        assert!(matches!(
            doc.commit_transform(&plan),
            Err(DocumentError::ValidationRejected { .. })
        ));
        // 規則の設定自体が1件の履歴になるため、件数が増えないことを確認する
        assert_eq!(doc.undo_history().len(), 1);
        assert_eq!(doc.cell(1, 0), Some(" a "));
    }

    #[test]
    fn structure_changes_list_column_edits_only_for_reshapes() {
        let doc = document();
        let split = doc
            .plan_transform(TransformOperation::Split {
                column: 0,
                delimiter: " ".into(),
                headers: vec!["x".into(), "y".into()],
                keep_source: false,
            })
            .unwrap();
        assert_eq!(
            split.structure_changes(),
            [
                StructureEdit::InsertColumns { index: 1, count: 2 },
                StructureEdit::DeleteColumns { index: 0, count: 1 },
            ]
        );
        let text = doc
            .plan_transform(TransformOperation::Text(
                TransformTarget::Column(0),
                TextTransform::Trim(TrimMode::Both),
            ))
            .unwrap();
        assert!(text.structure_changes().is_empty());
    }

    /* {
      "責務": {"samples_match_committed_result": "件数とsampleが確定後の内容と一致することを確かめる"},
      "処理": ["操作ごとに計画し、確定後のcellとsampleを照合する"],
      "引数": {},
      "戻り値": []
    } */
    #[test]
    fn samples_match_committed_result() {
        use super::super::sort_rows::{SortDirection, SortKind};
        let table = || {
            CsvDocument::new_unassigned(vec![
                vec!["name".into(), "other".into()],
                vec!["b c".into(), "1".into()],
                vec!["a d".into(), "2".into()],
                vec!["a d".into(), "3".into()],
            ])
        };

        let mut doc = table();
        let plan = doc
            .plan_transform(TransformOperation::Sort(vec![SortKey {
                column: 0,
                direction: SortDirection::Ascending,
                kind: SortKind::Raw,
            }]))
            .unwrap();
        let preview = plan.preview().clone();
        assert_eq!((preview.moved_rows, preview.changed_cells), (3, 0));
        assert_eq!(preview.sample_total, 3);
        doc.commit_transform(&plan).unwrap();
        for sample in &preview.samples {
            assert_eq!(
                doc.cell(sample.new_row.unwrap(), 0),
                Some(sample.before[0].as_str())
            );
        }

        let mut doc = table();
        let plan = doc
            .plan_transform(TransformOperation::Split {
                column: 0,
                delimiter: " ".into(),
                headers: vec!["x".into(), "y".into()],
                keep_source: true,
            })
            .unwrap();
        doc.commit_transform(&plan).unwrap();
        for sample in &plan.preview().samples {
            assert_eq!(doc.cell(sample.row, 1), Some(sample.after[0].as_str()));
            assert_eq!(doc.cell(sample.row, 2), Some(sample.after[1].as_str()));
        }
        assert_eq!(plan.preview().sample_total, 3);

        let mut doc = table();
        let plan = doc
            .plan_transform(TransformOperation::Combine {
                columns: vec![1, 0],
                separator: "-".into(),
                header: "z".into(),
                keep_sources: true,
            })
            .unwrap();
        doc.commit_transform(&plan).unwrap();
        let first = &plan.preview().samples[0];
        assert_eq!(first.before, ["1", "b c"]);
        assert_eq!(doc.cell(first.row, 2), Some(first.after[0].as_str()));

        let doc = table();
        let plan = doc
            .plan_transform(TransformOperation::RemoveDuplicates(
                vec![0],
                KeepPolicy::First,
            ))
            .unwrap();
        assert_eq!(plan.preview().removed_rows, 1);
        assert_eq!(plan.preview().samples[0].row, 3);
        assert_eq!(plan.preview().samples[0].kept_row, Some(2));
        assert_eq!(plan.preview().samples[0].before, ["a d", "3"]);
    }

    /* {
      "責務": {"samples_are_limited_but_totals_are_not": "sampleは20件までで全件数は保たれる"},
      "処理": ["30行を変換する計画を作って件数を確かめる"],
      "引数": {},
      "戻り値": []
    } */
    #[test]
    fn samples_are_limited_but_totals_are_not() {
        let mut rows = vec![vec!["name".to_owned()]];
        rows.extend((0..30).map(|_| vec![" a ".to_owned()]));
        let doc = CsvDocument::new_unassigned(rows);
        let plan = doc
            .plan_transform(TransformOperation::Text(
                TransformTarget::Column(0),
                TextTransform::Trim(TrimMode::Both),
            ))
            .unwrap();
        assert_eq!(plan.preview().samples.len(), PREVIEW_SAMPLE_LIMIT);
        assert_eq!(plan.preview().sample_total, 30);
    }

    #[test]
    fn apply_functions_record_the_same_history_as_commit_transform() {
        let operation = TransformOperation::Text(
            TransformTarget::Column(0),
            TextTransform::Trim(TrimMode::Both),
        );
        let mut committed = document();
        let plan = committed.plan_transform(operation).unwrap();
        committed.commit_transform(&plan).unwrap();
        let mut applied = document();
        let plan = applied
            .plan_text_transform(
                TransformTarget::Column(0),
                TextTransform::Trim(TrimMode::Both),
            )
            .unwrap();
        applied.apply_text_transform_plan(&plan).unwrap();
        assert_eq!(committed.undo_history(), applied.undo_history());
    }
}
