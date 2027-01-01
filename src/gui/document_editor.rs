use crate::process::calculation::{CalculationEngine, StructureEdit};
use crate::process::{CellRef, DocumentError};

use super::{RowlyApp, StatusMessage, update_selection, validation_status};

impl RowlyApp {
    // {
    //   責務: [refresh_code_buffer: CSV documentの現在のtextをeditor bufferへ同期する。]
    //   処理: [documentがなければbufferをclearし、取得できればtextを置き換えてdirty flagを解除する。]
    //   引数: [self: document・code buffer・statusを保持する画面状態。]
    //   戻り値: [(): text取得errorはstatusへ反映する。]
    // }
    pub(super) fn refresh_code_buffer(&mut self) {
        let Some(document) = self.document.as_ref() else {
            self.code_buffer.clear();
            self.code_buffer_dirty = false;
            return;
        };
        match document.csv_text() {
            Ok(text) => {
                self.code_buffer = text;
                self.code_buffer_dirty = false;
            }
            Err(error) => self.set_status_raw(error.to_string()),
        }
    }

    // {
    //   責務: [apply_code_buffer: text editorのCSV textをdocumentへ検証付きで適用する。]
    //   処理: [CsvDocument::apply_csv_textを呼び、成功時にbuffer・selectionを同期し、失敗理由をstatusへ示す。]
    //   引数: [self: 適用対象documentとcode buffer。]
    //   戻り値: [(): 適用成否をdirty flag・buffer・statusへ反映する。]
    // }
    pub(super) fn apply_code_buffer(&mut self) {
        let Some(document) = self.document.as_mut() else {
            self.status = StatusMessage::new("status.no_csv_apply", &[]);
            return;
        };
        let result = document.apply_csv_text(&self.code_buffer);
        match result {
            Ok(()) => {
                self.code_buffer_dirty = false;
                self.status = match self.calculation_engine.recalculate_all(document) {
                    Ok(_) => StatusMessage::new("status.code_applied", &[]),
                    Err(error) => StatusMessage::raw(error.to_string()),
                };
                self.refresh_code_buffer();
                self.clamp_selection();
            }
            Err(DocumentError::ValidationRejected { violations }) => {
                self.status = validation_status(&violations);
            }
            Err(error) => self.set_status_raw(error.to_string()),
        }
    }

    // {
    //   責務: [set_selection: document bounds内へcell selectionを更新する。]
    //   処理: [現在のrow・column数を取得しupdate_selectionへselectionとanchor更新を委譲する。]
    //   引数: [self: selection・anchor・reference入力を保持する画面状態。 reference: 選択先。 extend: anchorを維持するか。]
    //   戻り値: [(): selection・address入力・editing状態を同期する。]
    // }
    pub(super) fn set_selection(&mut self, reference: CellRef, extend: bool) {
        let (row_count, column_count) = self.document.as_ref().map_or((0, 0), |document| {
            (document.row_count(), document.column_count())
        });
        update_selection(
            &mut self.selection,
            &mut self.selection_anchor,
            &mut self.reference_input,
            &mut self.editing,
            reference,
            extend,
            (row_count, column_count),
        );
    }

    // {
    //   責務: [begin_edit: 選択cellのinline editを開始し、既存値に対応する候補位置を設定する。]
    //   処理: [入力値をcopyし、allowed values内で一致する候補indexを探す。]
    //   引数: [self: selection・editing・candidate state。 value: 編集開始時のcell text。]
    //   戻り値: [(): inline editを有効化する。]
    // }
    pub(super) fn begin_edit(&mut self, value: &str) {
        self.edit_value = value.to_owned();
        self.editing = true;
        self.validation_candidates_open = false;
        self.validation_candidate_index = self
            .document
            .as_ref()
            .and_then(|document| {
                document
                    .allowed_values_for_column(self.selection.column())
                    .and_then(|values| values.iter().position(|candidate| candidate == value))
            })
            .unwrap_or(0);
    }

    // {
    //   責務: [set_cell: process APIでcell textを更新し結果をstatusへ反映する。]
    //   処理: [documentがあればset_cellを呼び、入力規則違反と他のdocument errorを区別する。]
    //   引数: [self: 更新対象documentとstatus。 row: 0-based row index。 column: 0-based column index。 value: 書き込むtext。]
    //   戻り値: [bool: 更新成功ならtrue、document不在または失敗ならfalse。]
    //   副作用: [成功時にdocumentを編集する。]
    // }
    pub(super) fn set_cell(&mut self, row: usize, column: usize, value: String) -> bool {
        let Some(document) = self.document.as_mut() else {
            return false;
        };
        match document.set_cell(row, column, value) {
            Ok(()) => {
                let cell = self.selection.to_string();
                self.status = match self
                    .calculation_engine
                    .recalculate_for_changes(document, [CellRef::new(row, column)])
                {
                    Ok(_) => StatusMessage::new("status.cell_updated", &[("cell", &cell)]),
                    Err(error) => StatusMessage::raw(error.to_string()),
                };
                true
            }
            Err(DocumentError::ValidationRejected { violations }) => {
                self.status = validation_status(&violations);
                false
            }
            Err(error) => {
                self.set_status_raw(error.to_string());
                false
            }
        }
    }

    // {
    //   責務: [move_selection_after_tab: Tab確定後の次cellへselectionを進める。]
    //   処理: [同じrowの次columnを優先し、末columnなら表示順で次のrowの先頭columnへ移動する。]
    //   引数: [self: documentと現在selectionを保持する画面状態。]
    //   戻り値: [(): selection更新対象がある場合に次cellへ移動する。]
    // }
    pub(super) fn move_selection_after_tab(&mut self) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let row_count = document.row_count();
        let column_count = document.column_count();
        if row_count == 0 || column_count == 0 {
            return;
        }

        let next = if self.selection.column() + 1 < column_count {
            CellRef::new(self.selection.row(), self.selection.column() + 1)
        } else if self.view.display_position(self.selection.row()) + 1 < row_count {
            // 次の行は表示順で数える
            CellRef::new(self.view.neighbor_row(self.selection.row(), 1), 0)
        } else {
            self.selection
        };
        self.set_selection(next, false);
    }

    // {
    //   責務: [navigate_to_cell: reference入力をCellRefとして解析し、該当cellへ移動する。]
    //   処理: [入力をparseし成功時はselection/statusを更新し、parse errorはstatusへ表示する。]
    //   引数: [self: reference入力・selection・statusを保持する画面状態。]
    //   戻り値: [(): reference解析結果を画面状態へ反映する。]
    // }
    pub(super) fn navigate_to_cell(&mut self) {
        match self.reference_input.parse::<CellRef>() {
            Ok(reference) => {
                self.set_selection(reference, false);
                self.set_status("status.selected", &[("cell", &self.selection.to_string())]);
            }
            Err(error) => self.set_status_raw(error.to_string()),
        }
    }

    // {
    //   責務: [insert_row: 選択rowの位置へ1行を挿入する。]
    //   処理: [InsertRowsの構造編集をedit_structureへ渡す。]
    //   引数: [self: 選択位置・documentを保持する画面状態。]
    //   戻り値: [(): 挿入結果をstatus・selectionへ反映する。]
    //   副作用: [documentがあればrow構造を変更する。]
    // }
    pub(super) fn insert_row(&mut self) {
        let edit = StructureEdit::InsertRows {
            index: self.selection.row(),
            count: 1,
        };
        self.edit_structure(edit, "status.inserted_row");
    }

    // {
    //   責務: [delete_row: 選択rowを1行削除する。]
    //   処理: [DeleteRowsの構造編集をedit_structureへ渡す。]
    //   引数: [self: 選択位置・documentを保持する画面状態。]
    //   戻り値: [(): 削除結果をstatus・selectionへ反映する。]
    //   副作用: [documentがあればrow構造を変更する。]
    // }
    pub(super) fn delete_row(&mut self) {
        let edit = StructureEdit::DeleteRows {
            index: self.selection.row(),
            count: 1,
        };
        self.edit_structure(edit, "status.deleted_row");
    }

    // {
    //   責務: [insert_column: 選択columnの位置へ1列を挿入する。]
    //   処理: [InsertColumnsの構造編集をedit_structureへ渡す。]
    //   引数: [self: 選択位置・documentを保持する画面状態。]
    //   戻り値: [(): 挿入結果をstatus・selectionへ反映する。]
    //   副作用: [documentがあればcolumn構造を変更する。]
    // }
    pub(super) fn insert_column(&mut self) {
        let edit = StructureEdit::InsertColumns {
            index: self.selection.column(),
            count: 1,
        };
        self.edit_structure(edit, "status.inserted_column");
    }

    // {
    //   責務: [delete_column: 選択columnを1列削除する。]
    //   処理: [DeleteColumnsの構造編集をedit_structureへ渡す。]
    //   引数: [self: 選択位置・documentを保持する画面状態。]
    //   戻り値: [(): 削除結果をstatus・selectionへ反映する。]
    //   副作用: [documentがあればcolumn構造を変更する。]
    // }
    pub(super) fn delete_column(&mut self) {
        let edit = StructureEdit::DeleteColumns {
            index: self.selection.column(),
            count: 1,
        };
        self.edit_structure(edit, "status.deleted_column");
    }

    // {
    //   "責務": { "edit_structure": "構造編集をdocumentとCalculation Bindingへ適用する" },
    //   "処理": ["CsvDocument::edit_structureを呼ぶ", "結果をstatusへ反映し、Bindingを再計算する"],
    //   "引数": { "edit": "適用する構造編集", "success": "成功時のstatusキー" },
    //   "戻り値": []
    // }
    fn edit_structure(&mut self, edit: StructureEdit, success: &'static str) {
        let before = self.calculation_engine.clone();
        let result = self.document.as_mut().map(|document| {
            document
                .edit_structure(edit, &mut self.calculation_engine)
                .map(|_| ())
        });
        let succeeded = matches!(result, Some(Ok(())));
        self.apply_structure_result(result, success);
        if succeeded {
            if let Err(message) = self.refresh_calculation(&before) {
                self.set_status_raw(message);
            }
        }
    }

    // {
    //   "責務": { "refresh_calculation": "構造編集や履歴移動の後にBindingの状態と画面を同期する" },
    //   "処理": ["規則が変わったら未保存にして式の入力欄を読み直させる", "全Bindingを再計算する"],
    //   "引数": { "before": "操作前のengine" },
    //   "戻り値": { "result": "再計算に失敗した場合はerrorの文面" },
    //   "副作用": { "self": "calculation_bindings_dirtyと式の入力対象を更新する" }
    // }
    pub(super) fn refresh_calculation(&mut self, before: &CalculationEngine) -> Result<(), String> {
        if !self.calculation_engine.has_same_rules(before) {
            self.calculation_bindings_dirty = true;
            // Bindingが移動するため、選択cellの式を読み直す。
            self.calculation_editor_target = None;
        }
        let Some(document) = self.document.as_ref() else {
            return Ok(());
        };
        self.calculation_engine
            .recalculate_all(document)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    // {
    //   責務: [apply_structure_result: row・column構造操作のoption付き結果を画面状態へ反映する。]
    //   処理: [成功時にstatus設定とselection clampを行い、errorまたはdocument不在をstatusへ表示する。]
    //   引数: [self: status・selection・editing state。 result: document不在または構造操作結果。 success: 成功時に使うstatusのカタログキー。]
    //   戻り値: [(): 操作結果を画面状態へ反映する。]
    // }
    pub(super) fn apply_structure_result(
        &mut self,
        result: Option<Result<(), crate::process::DocumentError>>,
        success: &'static str,
    ) {
        match result {
            Some(Ok(())) => {
                self.set_status(success, &[]);
                self.clamp_selection();
            }
            Some(Err(error)) => self.set_status_raw(error.to_string()),
            None => self.set_status("status.open_csv", &[]),
        }
        self.editing = false;
    }

    // {
    //   責務: [clamp_selection: documentのrow・column範囲外にあるselectionを末尾へ収める。]
    //   処理: [現在位置を各dimensionの最大indexへ制限し、通常のselection更新経路を使う。]
    //   引数: [self: documentとselectionを保持する画面状態。]
    //   戻り値: [(): documentがある場合にselectionを範囲内へ更新する。]
    // }
    pub(super) fn clamp_selection(&mut self) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let row = self
            .selection
            .row()
            .min(document.row_count().saturating_sub(1));
        let column = self
            .selection
            .column()
            .min(document.column_count().saturating_sub(1));
        self.set_selection(CellRef::new(row, column), false);
    }

    // {
    //   責務: [undo: documentの直近commandを取り消し、selectionを有効範囲へ保つ。]
    //   処理: [CsvDocument::undo_with_calculation結果をstatusへ反映し、変更時はselectionをclampする。]
    //   引数: [self: document・selection・statusを保持する画面状態。]
    //   戻り値: [(): undo結果をstatus・selection・editing stateへ反映する。]
    // }
    pub(super) fn undo(&mut self) {
        let before = self.calculation_engine.clone();
        let result = self
            .document
            .as_mut()
            .map(|document| document.undo_with_calculation(&mut self.calculation_engine));
        match result {
            Some(Ok(true)) => {
                self.status = match self.refresh_calculation(&before) {
                    Ok(()) => StatusMessage::new("status.undone", &[]),
                    Err(message) => StatusMessage::raw(message),
                };
                self.clamp_selection();
            }
            Some(Ok(false)) => self.set_status("status.nothing_undo", &[]),
            Some(Err(error)) => self.set_status_raw(error.to_string()),
            None => {}
        }
        self.editing = false;
    }

    // {
    //   責務: [redo: documentの直近undo commandを再適用し、selectionを有効範囲へ保つ。]
    //   処理: [CsvDocument::redo_with_calculation結果をstatusへ反映し、変更時はselectionをclampする。]
    //   引数: [self: document・selection・statusを保持する画面状態。]
    //   戻り値: [(): redo結果をstatus・selection・editing stateへ反映する。]
    // }
    pub(super) fn redo(&mut self) {
        let before = self.calculation_engine.clone();
        let result = self
            .document
            .as_mut()
            .map(|document| document.redo_with_calculation(&mut self.calculation_engine));
        match result {
            Some(Ok(true)) => {
                self.status = match self.refresh_calculation(&before) {
                    Ok(()) => StatusMessage::new("status.undone", &[]),
                    Err(message) => StatusMessage::raw(message),
                };
                self.clamp_selection();
            }
            Some(Ok(false)) => self.set_status("status.nothing_redo", &[]),
            Some(Err(error)) => self.set_status_raw(error.to_string()),
            None => {}
        }
        self.editing = false;
    }
}
