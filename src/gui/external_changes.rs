use eframe::egui;

use super::{
    CellRef, CsvDocument, CsvFileWatcher, RowlyApp, StatusMessage, tr, tr_args, validation_status,
};

impl RowlyApp {
    // {
    //   責務: [show_external_conflicts: 外部変更とのcell・row構造競合を表示し、選択されたlocal draftを再適用する。]
    //   処理: [競合baseline/local/disk情報を描画し、明示操作時のみCsvDocumentの再適用APIを呼ぶ。]
    //   引数: [self: 競合draftを保持するdocumentとstatus。 ctx: 競合表示領域。]
    //   戻り値: [(): 競合内容を表示し、再適用結果をstatusへ反映する。]
    //   副作用: [選択操作に応じてdocumentのlocal競合値または表全体を再適用する。]
    // }
    pub(super) fn show_external_conflicts(&mut self, ctx: &egui::Context) {
        let draft_count = self
            .document
            .as_ref()
            .map_or(0, |document| document.external_conflict_drafts().len());
        if draft_count == 0 {
            return;
        }

        let mut reapply_draft = None;
        let mut accept_draft = None;
        let language = self.language;
        egui::TopBottomPanel::top("external_conflicts").show(ctx, |ui| {
            ui.heading(tr_args(
                language,
                "conflict.heading",
                &[("count", &draft_count.to_string())],
            ));
            egui::ScrollArea::vertical()
                .id_salt("external_conflict_list")
                .max_height(190.0)
                .show(ui, |ui| {
                    if let Some(document) = self.document.as_ref() {
                        for (draft_index, draft) in
                            document.external_conflict_drafts().iter().enumerate()
                        {
                            egui::CollapsingHeader::new(tr_args(
                                language,
                                "conflict.item",
                                &[("number", &(draft_index + 1).to_string())],
                            ))
                                .id_salt(draft_index)
                                .default_open(true)
                                .show(ui, |ui| {
                                    if ui.button(tr(language, "conflict.accept_current")).clicked() {
                                        accept_draft = Some(draft_index);
                                    }
                                    if let Some(reason) = draft.structural_conflict {
                                        ui.label(tr_args(
                                            language,
                                            "conflict.structural",
                                            &[("reason", &format!("{reason:?}"))],
                                        ));
                                        ui.label(tr_args(
                                            language,
                                            "conflict.row_counts",
                                            &[
                                                ("baseline", &draft.baseline.len().to_string()),
                                                ("local", &draft.local.len().to_string()),
                                                ("disk", &draft.disk.len().to_string()),
                                            ],
                                        ));
                                        egui::ScrollArea::vertical()
                                            .id_salt(("structural_diff", draft_index))
                                            .max_height(100.0)
                                            .show(ui, |ui| {
                                                let row_count = draft
                                                    .baseline
                                                    .len()
                                                    .max(draft.local.len())
                                                    .max(draft.disk.len());
                                                for row in 0..row_count {
                                                    let baseline = draft.baseline.get(row);
                                                    let local = draft.local.get(row);
                                                    let disk = draft.disk.get(row);
                                                    if baseline != local || baseline != disk {
                                                        ui.monospace(tr_args(
                                                            language,
                                                            "conflict.row_diff",
                                                            &[
                                                                ("row", &(row + 1).to_string()),
                                                                (
                                                                    "detail",
                                                                    &format!(
                                                                        "B={baseline:?}  L={local:?}  D={disk:?}"
                                                                    ),
                                                                ),
                                                            ],
                                                        ));
                                                    }
                                                }
                                            });
                                        if ui.button(tr(language, "conflict.reapply_table")).clicked() {
                                            reapply_draft = Some((draft_index, true));
                                        }
                                    }
                                    for conflict in &draft.cell_conflicts {
                                        let cell = CellRef::new(conflict.row, conflict.column);
                                        ui.monospace(format!(
                                            "{cell}: B={:?}  L={:?}  D={:?}",
                                            conflict.baseline, conflict.local, conflict.disk
                                        ));
                                    }
                                    if !draft.cell_conflicts.is_empty()
                                        && ui.button(tr(language, "conflict.reapply_cells")).clicked()
                                    {
                                        reapply_draft = Some((draft_index, false));
                                    }
                                });
                        }
                    }
                });
        });

        if let Some(index) = accept_draft {
            if let Some(document) = self.document.as_mut() {
                if let Err(error) = document.accept_current_conflict(index) {
                    self.set_status("error.reapply_failed", &[("error", &error.to_string())]);
                }
            }
            return;
        }
        if let Some((draft_index, structural)) = reapply_draft {
            let document = self
                .document
                .as_mut()
                .expect("conflict panel requires an open document");
            let outcome = if structural {
                match document.reapply_local_structural_draft(draft_index) {
                    Ok(count) => StatusMessage::new(
                        "conflict.table_reapplied",
                        &[("count", &count.to_string())],
                    ),
                    Err(error) => {
                        StatusMessage::new("error.reapply_failed", &[("error", &error.to_string())])
                    }
                }
            } else {
                match document.reapply_local_cell_conflicts(draft_index) {
                    Ok(count) => StatusMessage::new(
                        "conflict.cells_reapplied",
                        &[("count", &count.to_string())],
                    ),
                    Err(error) => {
                        StatusMessage::new("error.reapply_failed", &[("error", &error.to_string())])
                    }
                }
            };
            self.status = outcome;
            if !self.code_buffer_dirty {
                self.refresh_code_buffer();
            }
            if let Some(document) = self.document.as_ref() {
                if let Err(error) = self.calculation_engine.recalculate_all(document) {
                    self.status = self.status.clone().with_suffix(StatusMessage::new(
                        "external.calc_failed_suffix",
                        &[("error", &error.to_string())],
                    ));
                }
            }
        }
    }

    // {
    //   責務: [poll_external_changes: watcher通知を受けて外部CSV変更を検出しdocumentを同期する。]
    //   処理: [change hint時にrefresh APIを呼び、競合・reload・watcher errorをstatusとselectionへ反映する。]
    //   引数: [self: watcher・document・editor state・statusを保持する画面状態。]
    //   戻り値: [(): 外部変更がない場合は何もせず、検出時に同期結果を画面状態へ反映する。]
    //   副作用: [外部変更をdocumentへ取り込み、必要に応じてlocal conflict draftを保持する。]
    // }
    pub(super) fn poll_external_changes(&mut self) {
        let hint = self
            .file_watcher
            .as_mut()
            .map(CsvFileWatcher::take_change_hint);
        let watcher_error = match hint {
            Some(Ok(false)) | None => return,
            Some(Ok(true)) => None,
            Some(Err(error)) => {
                self.file_watcher = None;
                Some(error.to_string())
            }
        };

        let refresh = self
            .document
            .as_mut()
            .map(CsvDocument::refresh_if_external_change);
        let reloaded = matches!(&refresh, Some(Ok(true)));
        let conflict_count = self
            .document
            .as_ref()
            .map_or(0, |document| document.external_conflict_drafts().len());
        let next_status = match refresh {
            Some(Ok(true)) => self.document.as_ref().map_or_else(
                || StatusMessage::new("external.detected", &[]),
                |document| {
                    let path = document.path().display().to_string();
                    if conflict_count == 0 {
                        StatusMessage::new("external.synced", &[("path", &path)])
                    } else {
                        StatusMessage::new(
                            "external.synced_with_conflicts",
                            &[("path", &path), ("count", &conflict_count.to_string())],
                        )
                    }
                },
            ),
            Some(Ok(false)) => match watcher_error.as_ref() {
                Some(error) => StatusMessage::new("external.watch_stopped", &[("error", error)]),
                // 変更が無くwatcherも正常なら、現在の状態表示を保つ
                None => self.status.clone(),
            },
            Some(Err(error)) => {
                StatusMessage::new("error.refresh_failed", &[("error", &error.to_string())])
            }
            None => return,
        };
        self.status = next_status;
        if let Some(error) = watcher_error {
            self.status = self.status.clone().with_suffix(StatusMessage::new(
                "external.watch_stopped_suffix",
                &[("error", &error)],
            ));
        }
        if reloaded {
            self.selection = CellRef::new(0, 0);
            self.selection_anchor = self.selection;
            self.reference_input = self.selection.to_string();
            self.editing = false;
            if !self.code_buffer_dirty {
                self.refresh_code_buffer();
            }
            if let Some(document) = self.document.as_ref() {
                if let Err(error) = self.calculation_engine.recalculate_all(document) {
                    self.status = self.status.clone().with_suffix(StatusMessage::new(
                        "external.calc_failed_suffix",
                        &[("error", &error.to_string())],
                    ));
                }
                let report = document.validation_report();
                if !report.is_valid() {
                    self.status = self
                        .status
                        .clone()
                        .with_details(validation_status(report.violations()));
                }
            }
        }
    }
}
