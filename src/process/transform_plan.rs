//! 単一 physical source の明示データ変換を同じ確定入口へ集約する。
use super::{
    CombinePlan, CsvDocument, DocumentError, DuplicatePlan, RowOrderPlan, SplitPlan,
    TextTransformPlan,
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Payload {
    Sort(RowOrderPlan),
    Text(TextTransformPlan),
    RemoveDuplicates(DuplicatePlan),
    Split(SplitPlan),
    Combine(CombinePlan),
}

/// 確定前に表示できる変更件数と構造変更の概要。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransformPreview {
    pub changed_cells: usize,
    pub removed_rows: usize,
    pub added_columns: usize,
    pub removed_columns: usize,
}

/// 計画内容は生成後に書き換えず、確定時に再生成して照合する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformPlan {
    stamp: StateStamp,
    operation: TransformOperation,
    payload: Payload,
    preview: TransformPreview,
}

impl TransformPlan {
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
    /// 現在の表から変換計画を作成し、document は変更しない。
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
                preview.changed_cells = plan.moved_count().saturating_mul(self.column_count());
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
        };
        Ok(TransformPlan {
            stamp: self.transform_stamp(),
            operation,
            payload,
            preview,
        })
    }

    /// 世代と再計画を照合してから、操作全体を一度だけ履歴へ確定する。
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
        // 構造操作は既存の適用処理が自身のtransactionを管理する。
        match &plan.payload {
            Payload::RemoveDuplicates(p) => return self.apply_duplicate_plan(p).map(|_| ()),
            Payload::Split(p) => return self.apply_split_plan(p).map(|_| ()),
            Payload::Combine(p) => return self.apply_combine_plan(p),
            _ => {}
        }
        self.begin_transaction()?;
        let result = match &plan.payload {
            Payload::Sort(p) => self.apply_row_order_plan(p).map(|_| ()),
            Payload::Text(p) => self.apply_text_transform_plan(p).map(|_| ()),
            Payload::RemoveDuplicates(_) => unreachable!(),
            Payload::Split(_) => unreachable!(),
            Payload::Combine(_) => unreachable!(),
        };
        match result {
            Ok(()) => self.commit_transaction(),
            Err(error) => match self.rollback_transaction() {
                Ok(()) => Err(error),
                Err(rollback) => Err(DocumentError::Edit(format!(
                    "{error}; rollback failed: {rollback}"
                ))),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::text_transform::TrimMode;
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
}
