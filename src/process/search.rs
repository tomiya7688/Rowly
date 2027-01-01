//! 読み取り専用の表検索。結果はsource identityと元cellへ戻れるCellRefを持つ。
use std::{ops::Range, path::PathBuf};

use thiserror::Error;

use super::{
    CellRange, CellRef, CsvDocument, MatchMode, replace::match_spans, transform_plan::StateStamp,
};
use crate::logical_table::LogicalTable;

/* {
  "責務": {"SearchValueKind": "検索が照合する値の種類。指定を必須にして混同を防ぐ"},
  "フィールド": {"Raw": "正本のraw cell text", "Derived": "計算結果(未対応)", "Displayed": "表示文字列(未対応)"}
} */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchValueKind {
    Raw,
    Derived,
    Displayed,
}

/* {
  "責務": {"SearchPattern": "検索文字列の解釈方法。正規表現はこの境界でだけ追加する"},
  "フィールド": {"Text": "文字列を一致方式で照合する", "Regex": "正規表現(未対応。文字列照合へ読み替えない)"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchPattern {
    Text { find: String, mode: MatchMode },
    Regex(String),
}

/* {
  "責務": {"SearchQuery": "検索条件"},
  "フィールド": {"pattern": "検索文字列と解釈方法", "case_sensitive": "大文字小文字の区別", "value_kind": "照合する値の種類", "columns": "対象列の限定。Noneは全列", "include_header": "単一sourceのheader行(0行目)も対象にするか"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchQuery {
    pub pattern: SearchPattern,
    pub case_sensitive: bool,
    pub value_kind: SearchValueKind,
    pub columns: Option<Vec<usize>>,
    pub include_header: bool,
}

/* {
  "責務": {"SearchScope": "単一sourceで検索する行の範囲。行は常に正本の物理行番号"},
  "フィールド": {"Source": "source全体(canonical順)", "Selection": "選択範囲(canonical順)", "VisibleRows": "Viewの表示行を物理行へ解決した表示順の一覧"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchScope {
    Source,
    Selection(CellRange),
    VisibleRows(Vec<usize>),
}

/* {
  "責務": {"SourceIdentity": "検索結果が属するsourceの識別情報"},
  "フィールド": {"source_id": "project上のsource id。単一document検索ではNone", "source_instance": "document instance。論理table検索ではNone", "path": "CSVのpath。未割当ならNone"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceIdentity {
    pub source_id: Option<String>,
    pub source_instance: Option<u64>,
    pub path: Option<PathBuf>,
}

/* {
  "責務": {"SearchResult": "1件の一致。値は複製せず元cellの位置で保持する"},
  "フィールド": {"source": "SearchResults::sourcesの添字", "cell": "source内の物理cell(0行目はheader)", "span": "raw値内の一致byte範囲", "view_position": "Viewでの行位置。Viewが無ければNone"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub source: usize,
    pub cell: CellRef,
    pub span: Range<usize>,
    pub view_position: Option<usize>,
}

/* {
  "責務": {"SearchStamp": "検索時点の状態。変われば結果は古い"},
  "フィールド": {"document": "単一documentの世代。論理table検索ではNone", "workspace_revision": "呼び出し側が管理するWorkspaceRevision(View変更を含む)"}
} */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchStamp {
    pub document: Option<StateStamp>,
    pub workspace_revision: u64,
}

/* {
  "責務": {"SearchError": "検索できない理由"},
  "フィールド": {"EmptyText": "Exact以外で検索文字列が空", "RegexUnsupported": "正規表現は未対応", "ValueKindUnsupported": "Raw以外は未対応", "OutOfRange": "対象の行・列が表の外", "Stale": "検索後に状態が変わった"}
} */
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum SearchError {
    #[error("search text is empty")]
    EmptyText,
    #[error("regular expression search is not supported yet")]
    RegexUnsupported,
    #[error("only raw value search is supported")]
    ValueKindUnsupported,
    #[error("search target is outside the table")]
    OutOfRange,
    #[error("the workspace changed after the search; search again")]
    Stale,
}

/* {
  "責務": {"SearchResults": "検索順に並んだ結果と、検索時点の状態"},
  "フィールド": {"stamp": "検索時点の状態", "sources": "結果が参照するsource一覧", "hits": "検索順の一致一覧"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResults {
    stamp: SearchStamp,
    sources: Vec<SourceIdentity>,
    hits: Vec<SearchResult>,
}

impl SearchResults {
    /* {
      "責務": {"stamp": "検索時点の状態を返す"},
      "処理": ["保持値を返す"],
      "引数": {},
      "戻り値": {"SearchStamp": "検索時点の状態"}
    } */
    pub fn stamp(&self) -> SearchStamp {
        self.stamp
    }

    /* {
      "責務": {"sources": "結果が参照するsource一覧を返す"},
      "処理": ["一覧を借用する"],
      "引数": {},
      "戻り値": {"sources": "SourceIdentityの一覧"}
    } */
    pub fn sources(&self) -> &[SourceIdentity] {
        &self.sources
    }

    /* {
      "責務": {"hits": "検索順の一致一覧を返す"},
      "処理": ["一覧を借用する"],
      "引数": {},
      "戻り値": {"hits": "SearchResultの一覧"}
    } */
    pub fn hits(&self) -> &[SearchResult] {
        &self.hits
    }

    /* {
      "責務": {"next": "次の一致の添字を返す"},
      "処理": ["状態が検索時点と同じか確認する", "現在の次を選ぶ。末尾では折り返さない"],
      "引数": {"now": "現在の状態", "current": "現在の添字。Noneなら先頭を選ぶ"},
      "戻り値": {"index": "次の添字。無ければNone"},
      "エラー": {"Stale": "状態が変わった"}
    } */
    pub fn next(
        &self,
        now: SearchStamp,
        current: Option<usize>,
    ) -> Result<Option<usize>, SearchError> {
        self.check_fresh(now)?;
        let index = current.map_or(Some(0), |index| index.checked_add(1));
        Ok(index.filter(|index| *index < self.hits.len()))
    }

    /* {
      "責務": {"previous": "前の一致の添字を返す"},
      "処理": ["状態が検索時点と同じか確認する", "現在の前を選ぶ。先頭では折り返さない"],
      "引数": {"now": "現在の状態", "current": "現在の添字。Noneなら末尾を選ぶ"},
      "戻り値": {"index": "前の添字。無ければNone"},
      "エラー": {"Stale": "状態が変わった"}
    } */
    pub fn previous(
        &self,
        now: SearchStamp,
        current: Option<usize>,
    ) -> Result<Option<usize>, SearchError> {
        self.check_fresh(now)?;
        let end = current.map_or(self.hits.len(), |index| index.min(self.hits.len()));
        Ok(end.checked_sub(1))
    }

    /* {
      "責務": {"check_fresh": "結果が現在の状態に対して有効か確認する"},
      "処理": ["検索時点の状態と比較する"],
      "引数": {"now": "現在の状態"},
      "戻り値": {"result": "同じなら成功"},
      "エラー": {"Stale": "状態が変わった"}
    } */
    pub fn check_fresh(&self, now: SearchStamp) -> Result<(), SearchError> {
        if now == self.stamp {
            Ok(())
        } else {
            Err(SearchError::Stale)
        }
    }
}

/* {
  "責務": {"cell_spans": "検索条件を検査し、1つのraw値の一致範囲を返す関数を作る"},
  "処理": ["値の種類とpatternを検査する", "置換と共通の照合を使う"],
  "引数": {"query": "検索条件"},
  "戻り値": {"matcher": "raw値から一致byte範囲の一覧を返す関数"},
  "エラー": {"SearchError": "未対応の指定、または空の検索文字列"}
} */
fn cell_spans(query: &SearchQuery) -> Result<impl Fn(&str) -> Vec<Range<usize>> + '_, SearchError> {
    if query.value_kind != SearchValueKind::Raw {
        return Err(SearchError::ValueKindUnsupported);
    }
    let SearchPattern::Text { find, mode } = &query.pattern else {
        return Err(SearchError::RegexUnsupported);
    };
    if find.is_empty() && *mode != MatchMode::Exact {
        return Err(SearchError::EmptyText);
    }
    Ok(move |value: &str| match_spans(value, find, *mode, query.case_sensitive))
}

impl CsvDocument {
    /* {
      "責務": {"search_stamp": "単一document検索の現在の状態を返す"},
      "処理": ["documentの世代とWorkspaceRevisionを組にする"],
      "引数": {"workspace_revision": "呼び出し側のWorkspaceRevision"},
      "戻り値": {"SearchStamp": "現在の状態"}
    } */
    pub fn search_stamp(&self, workspace_revision: u64) -> SearchStamp {
        SearchStamp {
            document: Some(self.transform_stamp()),
            workspace_revision,
        }
    }

    /* {
      "責務": {"search": "単一sourceを読み取り専用で検索する"},
      "処理": ["条件と範囲を検査する", "scopeの順に行を、列順にcellを照合する"],
      "引数": {"query": "検索条件", "scope": "対象範囲", "workspace_revision": "呼び出し側のWorkspaceRevision"},
      "戻り値": {"result": "検索順のSearchResults"},
      "エラー": {"SearchError": "未対応の指定、または範囲外の行・列"}
    } */
    pub fn search(
        &self,
        query: &SearchQuery,
        scope: &SearchScope,
        workspace_revision: u64,
    ) -> Result<SearchResults, SearchError> {
        let spans = cell_spans(query)?;
        if query
            .columns
            .iter()
            .flatten()
            .any(|column| *column >= self.column_count())
        {
            return Err(SearchError::OutOfRange);
        }
        let mut columns = 0..self.column_count();
        let rows: Vec<(usize, Option<usize>)> = match scope {
            SearchScope::Source => (0..self.row_count()).map(|row| (row, None)).collect(),
            SearchScope::Selection(range) => {
                let (start, end) = (range.start(), range.end());
                if end.row() >= self.row_count() || end.column() >= self.column_count() {
                    return Err(SearchError::OutOfRange);
                }
                columns = start.column()..end.column() + 1;
                (start.row()..=end.row()).map(|row| (row, None)).collect()
            }
            SearchScope::VisibleRows(rows) => {
                if rows.iter().any(|row| *row >= self.row_count()) {
                    return Err(SearchError::OutOfRange);
                }
                rows.iter()
                    .enumerate()
                    .map(|(position, row)| (*row, Some(position)))
                    .collect()
            }
        };

        let mut hits = Vec::new();
        for (row, view_position) in rows {
            if row == 0 && !query.include_header {
                continue;
            }
            for column in columns.clone() {
                if query.columns.as_ref().is_some_and(|c| !c.contains(&column)) {
                    continue;
                }
                // 短い行に無いcellは対象にしない
                let cell = CellRef::new(row, column);
                let Some(value) = self.cell_ref(cell) else {
                    continue;
                };
                hits.extend(spans(value).into_iter().map(|span| SearchResult {
                    source: 0,
                    cell,
                    span,
                    view_position,
                }));
            }
        }
        Ok(SearchResults {
            stamp: self.search_stamp(workspace_revision),
            sources: vec![SourceIdentity {
                source_id: None,
                source_instance: Some(self.transform_stamp().source_instance),
                path: Some(self.path())
                    .filter(|path| !path.as_os_str().is_empty())
                    .map(|path| path.to_path_buf()),
            }],
            hits,
        })
    }
}

impl LogicalTable {
    /* {
      "責務": {"search": "論理tableを読み取り専用で検索し、結果を物理sourceのcellへ解決する"},
      "処理": ["条件と対象行を検査する", "View指定があれば表示順、無ければcanonical順に照合する", "行のprovenanceからsourceと物理行を記録する"],
      "引数": {"query": "検索条件。headerは論理tableの行に含まれないため対象外", "view_rows": "表示中の論理行indexを表示順に並べた一覧。Noneは全行のcanonical順", "workspace_revision": "呼び出し側のWorkspaceRevision"},
      "戻り値": {"result": "検索順のSearchResults"},
      "エラー": {"SearchError": "未対応の指定、または範囲外の行・列"}
    } */
    pub fn search(
        &self,
        query: &SearchQuery,
        view_rows: Option<&[usize]>,
        workspace_revision: u64,
    ) -> Result<SearchResults, SearchError> {
        let spans = cell_spans(query)?;
        if query
            .columns
            .iter()
            .flatten()
            .any(|column| *column >= self.schema.len())
        {
            return Err(SearchError::OutOfRange);
        }
        let rows: Vec<(usize, Option<usize>)> = match view_rows {
            Some(rows) => rows
                .iter()
                .enumerate()
                .map(|(position, row)| (*row, Some(position)))
                .collect(),
            None => {
                let mut positions = vec![None; self.rows.len()];
                for (position, &row) in self.display_order.iter().enumerate() {
                    if let Some(slot) = positions.get_mut(row) {
                        *slot = Some(position);
                    }
                }
                positions.into_iter().enumerate().collect()
            }
        };

        let mut sources: Vec<SourceIdentity> = Vec::new();
        let mut hits = Vec::new();
        for (index, view_position) in rows {
            let row = self.rows.get(index).ok_or(SearchError::OutOfRange)?;
            let identity = SourceIdentity {
                source_id: Some(row.origin.source_id.clone()),
                source_instance: None,
                path: Some(row.origin.path.clone()),
            };
            for (column, value) in row.values.iter().enumerate() {
                if query.columns.as_ref().is_some_and(|c| !c.contains(&column)) {
                    continue;
                }
                for span in spans(value) {
                    let source = sources
                        .iter()
                        .position(|known| *known == identity)
                        .unwrap_or_else(|| {
                            sources.push(identity.clone());
                            sources.len() - 1
                        });
                    hits.push(SearchResult {
                        source,
                        // record_indexはheaderを除くため物理行は1つ後ろ
                        cell: CellRef::new(row.origin.record_index + 1, column),
                        span,
                        view_position,
                    });
                }
            }
        }
        Ok(SearchResults {
            stamp: SearchStamp {
                document: None,
                workspace_revision,
            },
            sources,
            hits,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logical_table::{LogicalRow, LogicalTable, SourceRecord};

    fn document() -> CsvDocument {
        CsvDocument::new_unassigned(vec![
            vec!["old".into(), "note".into()],
            vec!["b".into(), "Old-old".into()],
            vec!["old".into()],
        ])
    }

    fn query(find: &str) -> SearchQuery {
        SearchQuery {
            pattern: SearchPattern::Text {
                find: find.into(),
                mode: MatchMode::Contains,
            },
            case_sensitive: false,
            value_kind: SearchValueKind::Raw,
            columns: None,
            include_header: false,
        }
    }

    fn cells(results: &SearchResults) -> Vec<(usize, usize, usize)> {
        results
            .hits()
            .iter()
            .map(|h| (h.cell.row(), h.cell.column(), h.span.start))
            .collect()
    }

    #[test]
    fn search_is_read_only_and_follows_scope_order() {
        let doc = document();
        let before: Vec<Vec<String>> = doc.rows().map(<[String]>::to_vec).collect();
        let all = doc.search(&query("old"), &SearchScope::Source, 0).unwrap();
        assert_eq!(cells(&all), [(1, 1, 0), (1, 1, 4), (2, 0, 0)]);
        let view = doc
            .search(&query("old"), &SearchScope::VisibleRows(vec![2, 1]), 0)
            .unwrap();
        assert_eq!(cells(&view), [(2, 0, 0), (1, 1, 0), (1, 1, 4)]);
        assert_eq!(view.hits()[1].view_position, Some(1));
        let range = CellRange::new(CellRef::new(0, 0), CellRef::new(2, 0));
        let mut header = query("old");
        header.include_header = true;
        let selected = doc
            .search(&header, &SearchScope::Selection(range), 0)
            .unwrap();
        assert_eq!(cells(&selected), [(0, 0, 0), (2, 0, 0)]);
        assert!(doc.undo_history().is_empty());
        assert_eq!(
            doc.rows().map(<[String]>::to_vec).collect::<Vec<_>>(),
            before
        );
    }

    #[test]
    fn next_previous_stop_at_ends_and_reject_stale_results() {
        let mut doc = document();
        let found = doc.search(&query("old"), &SearchScope::Source, 7).unwrap();
        let now = doc.search_stamp(7);
        assert_eq!(found.next(now, None), Ok(Some(0)));
        assert_eq!(found.next(now, Some(2)), Ok(None));
        assert_eq!(found.previous(now, None), Ok(Some(2)));
        assert_eq!(found.previous(now, Some(0)), Ok(None));
        assert_eq!(
            found.next(doc.search_stamp(8), None),
            Err(SearchError::Stale)
        );
        doc.set_cell(2, 0, "changed").unwrap();
        assert_eq!(
            found.previous(doc.search_stamp(7), None),
            Err(SearchError::Stale)
        );
    }

    #[test]
    fn unsupported_requests_are_rejected() {
        let doc = document();
        let run = |q: &SearchQuery| doc.search(q, &SearchScope::Source, 0).unwrap_err();
        let mut q = query("");
        assert_eq!(run(&q), SearchError::EmptyText);
        q.pattern = SearchPattern::Regex("o.d".into());
        assert_eq!(run(&q), SearchError::RegexUnsupported);
        q.value_kind = SearchValueKind::Displayed;
        assert_eq!(run(&q), SearchError::ValueKindUnsupported);
        let mut q = query("old");
        q.columns = Some(vec![9]);
        assert_eq!(run(&q), SearchError::OutOfRange);
    }

    #[test]
    fn logical_table_results_identify_source_records() {
        let row = |source: &str, index: usize| LogicalRow {
            values: vec!["old".into()],
            origin: SourceRecord {
                source_id: source.into(),
                path: format!("{source}.csv").into(),
                record_index: index,
            },
        };
        let table = LogicalTable::from_rows_for_test(
            vec!["name".into()],
            vec![row("a", 0), row("b", 0)],
            vec![1, 0],
        );
        let all = table.search(&query("old"), None, 1).unwrap();
        assert_eq!(cells(&all), [(1, 0, 0), (1, 0, 0)]);
        assert_eq!(
            all.sources()[all.hits()[1].source].source_id.as_deref(),
            Some("b")
        );
        assert_eq!(all.hits()[0].view_position, Some(1));
        let view = table.search(&query("old"), Some(&[1, 0]), 1).unwrap();
        assert_eq!(
            view.sources()[view.hits()[0].source].source_id.as_deref(),
            Some("b")
        );
        assert!(table.search(&query("old"), Some(&[5]), 1).is_err());
    }
}
