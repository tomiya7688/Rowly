//! 単一 source の置換対象を事前に確定する。確定は`transform_plan`の共通経路で行う。
use std::{collections::BTreeSet, ops::Range};

use super::{CellRange, CellRef, CsvDocument, DocumentError, PlannedChange};

/* {
  "責務": {"MatchMode": "検索文字列とcell値の一致方式"},
  "フィールド": {"Exact": "cell全体が一致", "Contains": "部分一致(重ならない全出現)", "Prefix": "先頭一致", "Suffix": "末尾一致"}
} */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchMode {
    Exact,
    Contains,
    Prefix,
    Suffix,
}

/* {
  "責務": {"ReplaceScope": "置換するcellの範囲。行は常に正本の物理行番号"},
  "フィールド": {"Source": "source全体", "Range": "選択範囲", "Rows": "Viewの表示行を物理行へ解決した一覧", "Cell": "Replace Oneの1cell"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaceScope {
    Source,
    Range(CellRange),
    Rows(Vec<usize>),
    Cell(CellRef),
}

/* {
  "責務": {"ReplaceRequest": "置換の検索条件と対象範囲"},
  "フィールド": {"find": "検索文字列", "replacement": "置換後の文字列", "mode": "一致方式", "case_sensitive": "大文字小文字の区別", "scope": "対象範囲", "columns": "対象列の限定。Noneは全列", "include_header": "header行(0行目)も対象にするか"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplaceRequest {
    pub find: String,
    pub replacement: String,
    pub mode: MatchMode,
    pub case_sensitive: bool,
    pub scope: ReplaceScope,
    pub columns: Option<Vec<usize>>,
    pub include_header: bool,
}

/* {
  "責務": {"ReplacePlan": "値が変わるcellの対象・変更前・変更後を保持する"},
  "フィールド": {"request": "計画時の条件", "changes": "行・列順の変更一覧"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplacePlan {
    request: ReplaceRequest,
    changes: Vec<PlannedChange>,
}

impl ReplacePlan {
    /* {
      "責務": {"changes": "変更前後つきの変更一覧を返す"},
      "処理": ["保持する一覧を借用する"],
      "引数": {},
      "戻り値": {"changes": "PlannedChangeの一覧"}
    } */
    pub fn changes(&self) -> &[PlannedChange] {
        &self.changes
    }

    /* {
      "責務": {"changes_header": "header行を変えるかを返す。trueなら列名に依存する設定の再解決が必要"},
      "処理": ["0行目の変更があるか調べる"],
      "引数": {},
      "戻り値": {"bool": "headerを変えるならtrue"}
    } */
    pub fn changes_header(&self) -> bool {
        self.changes.iter().any(|c| c.reference.row() == 0)
    }
}

impl CsvDocument {
    /* {
      "責務": {"plan_replace": "置換で値が変わるcellを列挙する。documentは変更しない"},
      "処理": ["検索条件と対象範囲を検査する", "対象cellのraw値を照合する", "値が変わるcellだけを記録する"],
      "引数": {"request": "置換条件"},
      "戻り値": {"result": "ReplacePlan"},
      "エラー": {"Edit": "Exact以外で検索文字列が空、または対象の行・列・範囲が表の外"}
    } */
    pub fn plan_replace(&self, request: &ReplaceRequest) -> Result<ReplacePlan, DocumentError> {
        if request.find.is_empty() && request.mode != MatchMode::Exact {
            return Err(DocumentError::Edit("search text is empty".into()));
        }
        let outside =
            |what: String| DocumentError::Edit(format!("{what} is outside the existing CSV table"));
        let columns: Option<BTreeSet<usize>> = request
            .columns
            .as_ref()
            .map(|columns| columns.iter().copied().collect());
        if let Some(column) = columns
            .iter()
            .flatten()
            .find(|column| **column >= self.column_count())
        {
            return Err(outside(format!("column {column}")));
        }
        let mut targets = Vec::new();
        match &request.scope {
            ReplaceScope::Source => {
                for (row, values) in self.rows().enumerate() {
                    targets.extend((0..values.len()).map(|column| CellRef::new(row, column)));
                }
            }
            ReplaceScope::Range(range) => {
                let (start, end) = (range.start(), range.end());
                if end.row() >= self.row_count() || end.column() >= self.column_count() {
                    return Err(outside(format!("range `{range}`")));
                }
                for row in start.row()..=end.row() {
                    targets.extend(
                        (start.column()..=end.column()).map(|column| CellRef::new(row, column)),
                    );
                }
            }
            ReplaceScope::Rows(rows) => {
                for &row in rows.iter().collect::<BTreeSet<_>>() {
                    if row >= self.row_count() {
                        return Err(outside(format!("row {row}")));
                    }
                    targets.extend((0..self.column_count()).map(|c| CellRef::new(row, c)));
                }
            }
            ReplaceScope::Cell(reference) => {
                if self.cell_ref(*reference).is_none() {
                    return Err(outside(format!("cell `{reference}`")));
                }
                targets.push(*reference);
            }
        }

        let changes = targets
            .into_iter()
            .filter(|r| request.include_header || r.row() > 0)
            .filter(|r| columns.as_ref().is_none_or(|c| c.contains(&r.column())))
            .filter_map(|reference| {
                // 短い行に無いcellは対象にしない
                let before = self.cell_ref(reference)?;
                let after = replaced(request, before)?;
                (after != before).then(|| PlannedChange {
                    reference,
                    before: before.to_owned(),
                    after,
                })
            })
            .collect();
        Ok(ReplacePlan {
            request: request.clone(),
            changes,
        })
    }

    /* {
      "責務": {"verify_replace_plan": "置換計画が現在のcellと一致するか確認する"},
      "処理": ["現在のdocumentで計画し直して照合する"],
      "引数": {"plan": "照合する計画"},
      "戻り値": {"result": "古い計画ならエラー"}
    } */
    pub(super) fn verify_replace_plan(&self, plan: &ReplacePlan) -> Result<(), DocumentError> {
        if self.plan_replace(&plan.request)? != *plan {
            return Err(DocumentError::Edit(
                "target cells changed after the replace was planned; plan again".into(),
            ));
        }
        Ok(())
    }

    /* {
      "責務": {"write_replace_plan": "全件を検証してから一括で書き込む"},
      "処理": ["set_cell_valuesへ変更を渡し、1件でも違反があれば何も書かない"],
      "引数": {"plan": "照合済みの計画"},
      "戻り値": {"result": "変更cell数またはエラー"}
    } */
    pub(super) fn write_replace_plan(
        &mut self,
        plan: &ReplacePlan,
    ) -> Result<usize, DocumentError> {
        self.set_cell_values(
            plan.changes
                .iter()
                .map(|change| (change.reference, change.after.clone())),
        )?;
        Ok(plan.changes.len())
    }
}

/* {
  "責務": {"replaced": "1つのcell値へ置換条件を適用する"},
  "処理": ["共通の照合で一致範囲を探し、一致部分だけを置き換える"],
  "引数": {"request": "置換条件", "value": "raw値"},
  "戻り値": {"after": "一致があれば置換後の値、無ければNone"}
} */
fn replaced(request: &ReplaceRequest, value: &str) -> Option<String> {
    let spans = match_spans(value, &request.find, request.mode, request.case_sensitive);
    if spans.is_empty() {
        return None;
    }
    let mut result = String::new();
    let mut copied = 0;
    for span in spans {
        result.push_str(&value[copied..span.start]);
        result.push_str(&request.replacement);
        copied = span.end;
    }
    result.push_str(&value[copied..]);
    Some(result)
}

/* {
  "責務": {"match_spans": "置換と検索で共通の照合。raw値内の一致範囲を返す"},
  "処理": ["一致方式ごとに一致範囲を探す。部分一致は重ならない全出現"],
  "引数": {"value": "raw値", "find": "検索文字列。Exact以外では空にしない", "mode": "一致方式", "case_sensitive": "大文字小文字の区別"},
  "戻り値": {"spans": "先頭からの順の一致byte範囲"}
} */
pub(super) fn match_spans(
    value: &str,
    find: &str,
    mode: MatchMode,
    case_sensitive: bool,
) -> Vec<Range<usize>> {
    let matched = |tail: &str| match_len(tail, find, case_sensitive);
    match mode {
        MatchMode::Exact => (matched(value) == Some(value.len()))
            .then_some(0..value.len())
            .into_iter()
            .collect(),
        MatchMode::Prefix => matched(value).map(|len| 0..len).into_iter().collect(),
        MatchMode::Suffix => value
            .char_indices()
            .find(|&(start, _)| matched(&value[start..]) == Some(value.len() - start))
            .map(|(start, _)| start..value.len())
            .into_iter()
            .collect(),
        MatchMode::Contains => {
            let mut spans: Vec<Range<usize>> = Vec::new();
            for (start, _) in value.char_indices() {
                if spans.last().is_some_and(|last| start < last.end) {
                    continue;
                }
                if let Some(len) = matched(&value[start..]) {
                    spans.push(start..start + len);
                }
            }
            spans
        }
    }
}

/* {
  "責務": {"match_len": "textの先頭がfindに一致するbyte長を返す"},
  "処理": ["区別する場合はそのまま比較する", "区別しない場合は小文字化した文字列を文字境界ごとに比較する。保存値は正規化しない"],
  "引数": {"text": "照合する値", "find": "検索文字列", "case_sensitive": "大文字小文字の区別"},
  "戻り値": {"len": "一致したtext側のbyte長、不一致はNone"}
} */
fn match_len(text: &str, find: &str, case_sensitive: bool) -> Option<usize> {
    if case_sensitive {
        return text.starts_with(find).then_some(find.len());
    }
    let mut wanted = find.chars().flat_map(char::to_lowercase).peekable();
    let mut len = 0;
    let mut chars = text.chars();
    while wanted.peek().is_some() {
        let c = chars.next()?;
        for lower in c.to_lowercase() {
            if wanted.next() != Some(lower) {
                return None;
            }
        }
        len += c.len_utf8();
    }
    Some(len)
}

#[cfg(test)]
mod tests {
    use super::super::transform_plan::TransformOperation;
    use super::super::{ValidationRule, ValidationTarget};
    use super::*;

    fn document() -> CsvDocument {
        CsvDocument::new_unassigned(vec![
            vec!["old".into(), "note".into()],
            vec!["old".into(), "Old-old".into()],
            vec!["keep".into(), "old".into()],
        ])
    }

    fn request(scope: ReplaceScope) -> ReplaceRequest {
        ReplaceRequest {
            find: "old".into(),
            replacement: "new".into(),
            mode: MatchMode::Contains,
            case_sensitive: false,
            scope,
            columns: None,
            include_header: false,
        }
    }

    fn rows(doc: &CsvDocument) -> Vec<Vec<String>> {
        doc.rows().map(<[String]>::to_vec).collect()
    }

    #[test]
    fn replace_all_is_one_undo_and_skips_header() {
        let mut doc = document();
        let original = rows(&doc);
        let plan = doc
            .plan_transform(TransformOperation::Replace(request(ReplaceScope::Source)))
            .unwrap();
        assert_eq!(plan.preview().changed_cells, 3);
        assert_eq!(rows(&doc), original);
        doc.commit_transform(&plan).unwrap();
        assert_eq!(doc.cell(0, 0), Some("old"));
        assert_eq!(doc.cell(1, 1), Some("new-new"));
        assert_eq!(doc.cell(2, 0), Some("keep"));
        assert_eq!(doc.undo_history().len(), 1);
        doc.undo().unwrap();
        assert_eq!(rows(&doc), original);
    }

    #[test]
    fn one_invalid_match_changes_nothing() {
        let mut doc = document();
        doc.set_validation_rule(
            ValidationTarget::Header("note".into()),
            ValidationRule::AllowedValues(vec!["old".into(), "Old-old".into()]),
        )
        .unwrap();
        let original = rows(&doc);
        let plan = doc
            .plan_transform(TransformOperation::Replace(request(ReplaceScope::Source)))
            .unwrap();
        assert!(matches!(
            doc.commit_transform(&plan),
            Err(DocumentError::ValidationRejected { .. })
        ));
        assert_eq!(rows(&doc), original);
        assert_eq!(doc.undo_history().len(), 1);
    }

    #[test]
    fn stale_plan_is_rejected() {
        let mut doc = document();
        let plan = doc
            .plan_transform(TransformOperation::Replace(request(ReplaceScope::Source)))
            .unwrap();
        doc.set_cell(2, 0, "changed").unwrap();
        assert!(doc.commit_transform(&plan).is_err());
        assert_eq!(doc.cell(1, 0), Some("old"));
    }

    #[test]
    fn scopes_columns_and_header_limit_targets() {
        let doc = document();
        let cells = |request: ReplaceRequest| {
            let plan = doc.plan_replace(&request).unwrap();
            plan.changes()
                .iter()
                .map(|c| (c.reference.row(), c.reference.column()))
                .collect::<Vec<_>>()
        };
        let one = ReplaceScope::Cell(CellRef::new(2, 1));
        assert_eq!(cells(request(one)), [(2, 1)]);
        let range = CellRange::new(CellRef::new(0, 0), CellRef::new(1, 0));
        assert_eq!(cells(request(ReplaceScope::Range(range))), [(1, 0)]);
        assert_eq!(cells(request(ReplaceScope::Rows(vec![2, 2]))), [(2, 1)]);
        let mut header = request(ReplaceScope::Source);
        header.include_header = true;
        header.columns = Some(vec![0]);
        assert!(doc.plan_replace(&header).unwrap().changes_header());
        assert_eq!(cells(header), [(0, 0), (1, 0)]);
        assert!(
            doc.plan_replace(&request(ReplaceScope::Rows(vec![9])))
                .is_err()
        );
    }

    #[test]
    fn match_modes_replace_only_the_matched_part() {
        let mut request = request(ReplaceScope::Source);
        for (mode, value, expected) in [
            (MatchMode::Exact, "OLD", Some("new")),
            (MatchMode::Exact, "older", None),
            (MatchMode::Prefix, "Old old", Some("new old")),
            (MatchMode::Suffix, "old Old", Some("old new")),
            (MatchMode::Contains, "日old本", Some("日new本")),
        ] {
            request.mode = mode;
            assert_eq!(replaced(&request, value).as_deref(), expected);
        }
        request.case_sensitive = true;
        assert_eq!(replaced(&request, "OLD"), None);
        request.find.clear();
        assert!(document().plan_replace(&request).is_err());
    }
}
