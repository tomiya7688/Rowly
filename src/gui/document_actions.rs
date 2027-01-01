use eframe::egui;
use std::path::PathBuf;

use crate::process::calculation::CalculationEngine;
use crate::process::transition_guard::TransitionDecision;

use crate::project::SourceKind;

use super::{CellRef, CsvDocument, CsvFileWatcher, ProjectSession, RowlyApp, StatusMessage};

impl RowlyApp {
    // {
    //   責務: [open_csv: 入力pathのCSVを開き、documentと関連するGUI状態を初期化する。]
    //   処理: [CsvDocumentを開き、text bufferとfile watcherを準備し、selectionとstatusを更新する。]
    //   引数: [self: 更新対象の画面状態。 ctx: file change時にrepaintするegui context。]
    //   戻り値: [(): 成功・失敗をstatusへ反映する。]
    //   エラー: [open・CSV text取得・file watcher開始の失敗をstatusへ表示する。]
    // }
    pub(super) fn open_csv(&mut self, ctx: &egui::Context) {
        if self
            .document
            .as_ref()
            .is_some_and(CsvDocument::has_unresolved_conflicts)
        {
            self.set_status("blocked.conflicts", &[]);
            return;
        }
        let path = PathBuf::from(self.path_input.trim());
        if path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("rwprj") || extension.eq_ignore_ascii_case("rowlyx")
        }) {
            self.open_project(path, ctx);
            return;
        }
        match CsvDocument::open(&path) {
            Ok(document) => {
                let code_buffer = match document.csv_text() {
                    Ok(text) => text,
                    Err(error) => {
                        self.set_status("error.open_failed", &[("error", &error.to_string())]);
                        return;
                    }
                };
                let repaint_context = ctx.clone();
                let watcher = CsvFileWatcher::new(document.path(), move || {
                    repaint_context.request_repaint();
                });
                match &watcher {
                    Ok(_) => {
                        self.set_status("file.opened", &[("path", &path.display().to_string())])
                    }
                    Err(error) => self.set_status(
                        "file.opened_no_watch",
                        &[
                            ("path", &path.display().to_string()),
                            ("error", &error.to_string()),
                        ],
                    ),
                }
                self.path_input = path.display().to_string();
                self.code_buffer = code_buffer;
                self.code_buffer_dirty = false;
                self.document = Some(document);
                // 開き直したら列幅と折り返しを既定に戻す
                self.view.layout_mut().reset();
                self.view_layout = Default::default();
                self.calculation_engine = CalculationEngine::default();
                self.project_session = None;
                self.project_source_id = None;
                self.calculation_bindings_dirty = false;
                self.file_watcher = watcher.ok();
                self.selection = CellRef::new(0, 0);
                self.selection_anchor = self.selection;
                self.reference_input = self.selection.to_string();
                self.editing = false;
                self.validation_candidates_open = false;
            }
            Err(error) => self.set_status("error.open_failed", &[("error", &error.to_string())]),
        }
    }

    // {
    //   責務: [open_project: projectファイルを開き、最初のfile sourceを表示対象にする。]
    //   処理: [ProjectSessionと計算規則つきdocumentを読み込み、画面状態を置き換えてstatusを言語別の文で設定する。]
    //   引数: [path: projectファイル。 ctx: watcher通知用context。]
    //   戻り値: [(): 成功時にdocumentと選択状態を置換し、失敗時はerrorをstatusへ表示する。]
    // }
    pub(super) fn open_project(&mut self, path: PathBuf, ctx: &egui::Context) {
        let result = (|| {
            let session = ProjectSession::open(&path).map_err(|error| {
                StatusMessage::new("error.open_failed", &[("error", &error.to_string())])
            })?;
            let source = session
                .project()
                .sources
                .iter()
                .find(|source| source.kind == SourceKind::File)
                .ok_or_else(|| StatusMessage::new("project.no_file_source", &[]))?;
            let source_id = source.id.clone();
            let (document, calculation_engine) = session
                .open_source_with_calculations(&source_id)
                .map_err(|error| {
                    StatusMessage::new("error.open_failed", &[("error", &error.to_string())])
                })?;
            Ok::<_, StatusMessage>((session, source_id, document, calculation_engine))
        })();
        match result {
            Ok((session, source_id, document, calculation_engine)) => {
                let code_buffer = match document.csv_text() {
                    Ok(text) => text,
                    Err(error) => {
                        self.set_status("error.open_failed", &[("error", &error.to_string())]);
                        return;
                    }
                };
                let repaint_context = ctx.clone();
                let watcher = CsvFileWatcher::new(document.path(), move || {
                    repaint_context.request_repaint();
                });
                self.set_status(
                    "project.source_opened_path",
                    &[
                        ("path", &path.display().to_string()),
                        ("source", &source_id),
                    ],
                );
                self.path_input = path.display().to_string();
                self.code_buffer = code_buffer;
                self.code_buffer_dirty = false;
                self.document = Some(document);
                // 開き直したら列幅と折り返しを既定に戻す
                self.view.layout_mut().reset();
                self.view_layout = Default::default();
                self.file_watcher = watcher.ok();
                self.calculation_engine = calculation_engine;
                self.project_session = Some(session);
                self.project_source_id = Some(source_id);
                self.calculation_bindings_dirty = false;
                self.selection = CellRef::new(0, 0);
                self.selection_anchor = self.selection;
                self.reference_input = self.selection.to_string();
                self.editing = false;
                self.validation_candidates_open = false;
            }
            Err(error) => self.status = error,
        }
    }

    // {
    //   責務: [save_csv: 開いているdocumentを保存し結果をstatusへ表示する。]
    //   処理: [CsvDocument::saveを呼び、保存先またはerrorをstatusへ設定する。保存先未割当なら呼び出し側がSave As画面を開くため呼ばれない。]
    //   引数: [self: 保存対象documentを保持する画面状態。]
    //   戻り値: [(): 保存成否をstatusへ反映する。]
    // }
    pub(super) fn save_csv(&mut self) {
        let Some(document) = self.document.as_mut() else {
            self.set_status("file.nothing_to_save", &[]);
            return;
        };
        if let Err(error) = document.save() {
            self.set_status("error.save_failed", &[("error", &error.to_string())]);
            return;
        }
        let saved_path = document.path().display().to_string();
        if self.project_session.is_some() && !self.save_project_calculations() {
            return;
        }
        self.set_status("file.saved", &[("path", &saved_path)]);
    }

    pub(super) fn save_project_calculations(&mut self) -> bool {
        let (Some(session), Some(source_id), Some(document)) = (
            self.project_session.as_mut(),
            self.project_source_id.as_deref(),
            self.document.as_ref(),
        ) else {
            return false;
        };
        match session.save_generated_calculation_bindings(
            source_id,
            document,
            &self.calculation_engine,
        ) {
            Ok(()) => match session.save() {
                Ok(()) => {
                    self.calculation_bindings_dirty = false;
                    true
                }
                Err(error) => {
                    self.set_status("error.save_failed", &[("error", &error.to_string())]);
                    false
                }
            },
            Err(error) => {
                self.set_status("error.save_failed", &[("error", &error.to_string())]);
                false
            }
        }
    }

    // {
    //   責務: [open_project_source: project内のsourceを切り替え、計算規則とCSVを再読込する。]
    //   処理: [Transition Guardで未保存変更を検査し、ProjectSessionからdocumentとCalculationEngineを復元する。]
    //   引数: [source_id: 開くsource ID。 previous_source_id: 失敗時に戻すsource ID。 ctx: watcher通知用context。]
    //   戻り値: [(): 成功時にsourceを置換し、失敗時は現在のsourceを保つ。]
    // }
    pub(super) fn open_project_source(
        &mut self,
        source_id: &str,
        previous_source_id: Option<&str>,
        ctx: &egui::Context,
    ) {
        // 未保存判定はTransition Guardへ任せる
        if self.discard_decision()
            == TransitionDecision::Blocked(crate::process::transition_guard::BlockReason::Conflicts)
        {
            self.set_status("blocked.conflicts", &[]);
            self.project_source_id = previous_source_id.map(str::to_owned);
            return;
        }
        if self.discard_decision() != TransitionDecision::Clean {
            self.set_status("project.save_before_switch", &[]);
            self.project_source_id = previous_source_id.map(str::to_owned);
            return;
        }
        let opened = self
            .project_session
            .as_ref()
            .ok_or_else(|| StatusMessage::new("project.session_not_open", &[]))
            .and_then(|session| {
                session
                    .open_source_with_calculations(source_id)
                    .map_err(|error| {
                        StatusMessage::new("error.open_failed", &[("error", &error.to_string())])
                    })
            });
        match opened {
            Ok((document, calculation_engine)) => match document.csv_text() {
                Ok(code_buffer) => {
                    let repaint_context = ctx.clone();
                    let watcher = CsvFileWatcher::new(document.path(), move || {
                        repaint_context.request_repaint();
                    });
                    self.code_buffer = code_buffer;
                    self.code_buffer_dirty = false;
                    self.document = Some(document);
                    // 開き直したら列幅と折り返しを既定に戻す
                    self.view.layout_mut().reset();
                    self.view_layout = Default::default();
                    self.file_watcher = watcher.ok();
                    self.calculation_engine = calculation_engine;
                    self.calculation_bindings_dirty = false;
                    self.calculation_editor_target = None;
                    self.selection = CellRef::new(0, 0);
                    self.selection_anchor = self.selection;
                    self.reference_input = self.selection.to_string();
                    self.editing = false;
                    self.validation_candidates_open = false;
                    self.set_status("project.source_opened", &[("source", source_id)]);
                }
                Err(error) => {
                    self.set_status("error.open_failed", &[("error", &error.to_string())]);
                    self.project_source_id = previous_source_id.map(str::to_owned);
                }
            },
            Err(error) => {
                self.status = error;
                self.project_source_id = previous_source_id.map(str::to_owned);
            }
        }
    }
}
