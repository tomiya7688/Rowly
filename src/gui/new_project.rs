//! New ProjectのGUIアダプタ。入力の収集と結果の表示だけを行い、
//! 名前の検査・衝突検査・作成はprocess層の`create_project`に任せる。

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::process::new_project::{NewProjectOutcome, NewProjectRequest, create_project};
use crate::process::transition_guard::TransitionDecision;
use crate::project_session::ProjectBackingKind;

use super::discard_flow::DiscardNext;
use super::file_actions::{FileDialog, block_key};
use super::{CsvDocument, RowlyApp};

impl RowlyApp {
    // {
    //   "責務": { "current_source": "新しいProjectのsourceにできる現在のCSVを返す" },
    //   "処理": ["保存先未割当は除く", "rowlyxの一時workspace内のCSVはsessionと共に消えるため除く"],
    //   "引数": { "self": "画面状態" },
    //   "戻り値": { "path": "追加できるCSV。無ければNone" }
    // }
    fn current_source(&self) -> Option<PathBuf> {
        if self
            .project_session
            .as_ref()
            .is_some_and(|session| session.backing_kind() == ProjectBackingKind::Package)
        {
            return None;
        }
        self.document
            .as_ref()
            .and_then(CsvDocument::backing_path)
            .map(Path::to_path_buf)
    }

    // {
    //   "責務": { "open_new_project_dialog": "New Projectの入力画面を開く" },
    //   "処理": ["空の入力欄で開く"],
    //   "引数": { "self": "画面状態", "confirmed": "利用者が現在のsessionの破棄を確認したか" },
    //   "戻り値": []
    // }
    pub(super) fn open_new_project_dialog(&mut self, confirmed: bool) {
        self.file_dialog = Some(FileDialog::NewProject {
            parent: String::new(),
            name: String::new(),
            add_current: false,
            confirmed,
            error: None,
        });
    }

    // {
    //   "責務": { "new_project_fields": "置き先・名前・CSV追加の入力と作成previewを描画する" },
    //   "処理": ["追加できるCSVが無ければcheckboxを無効にする", "作成する項目を列挙し、直前のerrorがあれば表示する"],
    //   "引数": { "self": "画面状態", "ui": "描画先", "parent": "置き先の入力", "name": "project名の入力", "add_current": "現在のCSVを追加するか", "error": "直前の作成error" },
    //   "戻り値": { "submitted": "入力欄でEnterが押されたらtrue" }
    // }
    pub(super) fn new_project_fields(
        &self,
        ui: &mut egui::Ui,
        parent: &mut String,
        name: &mut String,
        add_current: &mut bool,
        error: Option<&str>,
    ) -> bool {
        ui.heading(self.t("file_dialog.new_project.title"));
        ui.label(self.t("file_dialog.new_project.parent"));
        let parent_field = ui.add(egui::TextEdit::singleline(parent).desired_width(360.0));
        if ui.memory(|memory| memory.focused().is_none()) {
            parent_field.request_focus();
        }
        ui.label(self.t("file_dialog.new_project.name"));
        let name_field = ui.add(egui::TextEdit::singleline(name).desired_width(360.0));
        let source = self.current_source();
        ui.add_enabled(
            source.is_some(),
            egui::Checkbox::new(add_current, self.t("file_dialog.new_project.add_current")),
        );
        if !parent.trim().is_empty() && !name.is_empty() {
            let root = Path::new(parent.trim()).join(name.as_str());
            ui.label(self.t("file_dialog.new_project.preview"));
            ui.monospace(root.join("project.rwprj").display().to_string());
            for entry in ["init.rly", "init/generated.rly", "init/user.rly", "macros/"] {
                ui.monospace(
                    root.join("data/scripts/rowlydsl")
                        .join(entry)
                        .display()
                        .to_string(),
                );
            }
            if let Some(source) = source.filter(|_| *add_current) {
                ui.monospace(format!("source: {}", source.display()));
            }
        }
        if let Some(error) = error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                self.t_args("error.new_project_failed", &[("error", error)]),
            );
        }
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        enter && (parent_field.lost_focus() || name_field.lost_focus())
    }

    // {
    //   "責務": { "submit_new_project": "入力内容でprocess層のNew Projectを実行する" },
    //   "処理": ["sourceを追加した場合は作成したprojectを開く", "sourceが無いprojectは開けないため現在のsessionを保ち、作成先だけを表示する", "失敗時は入力を残して画面を開き直す"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "parent": "置き先", "name": "project名", "add_current": "現在のCSVを追加するか", "confirmed": "破棄を確認済みか" },
    //   "戻り値": [],
    //   "副作用": { "filesystem": "project folderを作る", "session": "作成に失敗した場合は変えない" }
    // }
    pub(super) fn submit_new_project(
        &mut self,
        ctx: &egui::Context,
        parent: String,
        name: String,
        add_current: bool,
        confirmed: bool,
    ) {
        let source = self.current_source().filter(|_| add_current);
        let result = create_project(
            self.document.as_ref(),
            self.session_flags(),
            NewProjectRequest {
                parent: Path::new(parent.trim()),
                name: &name,
                source: source.as_deref(),
                discard_confirmed: confirmed,
            },
        );
        match result {
            Ok(NewProjectOutcome::Created(manifest)) => {
                if source.is_some() {
                    self.open_project(manifest, ctx);
                } else {
                    self.set_status(
                        "project.created",
                        &[("path", &manifest.display().to_string())],
                    );
                }
            }
            // 入力中に状態が変わった場合は、Guardの判定に従い直す
            Ok(NewProjectOutcome::NotCreated(TransitionDecision::NeedsConfirmation(items))) => {
                self.file_dialog = Some(FileDialog::Discard {
                    items,
                    next: DiscardNext::NewProject,
                });
            }
            Ok(NewProjectOutcome::NotCreated(TransitionDecision::Blocked(reason))) => {
                self.set_status(block_key(reason), &[]);
            }
            Ok(NewProjectOutcome::NotCreated(TransitionDecision::Clean)) => {}
            Err(error) => {
                self.file_dialog = Some(FileDialog::NewProject {
                    parent,
                    name,
                    add_current,
                    confirmed,
                    error: Some(error.to_string()),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui_commands::CoreCommand;

    // {
    //   "責務": { "creates_project_with_current_csv_and_keeps_session_on_collision": "作成して開くことと、衝突時にsessionを保つことを確かめる" },
    //   "処理": ["CSVを開いた状態でcommandから画面を開いて作成する", "同じ名前で再実行してerrorと現在のprojectを確認する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn creates_project_with_current_csv_and_keeps_session_on_collision() {
        let ctx = egui::Context::default();
        let directory = tempfile::tempdir().expect("tempdir");
        let csv = directory.path().join("a.csv");
        std::fs::write(&csv, "x,y\n1,2\n").expect("write");
        let parent = directory.path().display().to_string();
        let mut app = RowlyApp {
            document: Some(CsvDocument::open(&csv).expect("open")),
            ..RowlyApp::default()
        };

        app.run_file_command(&ctx, CoreCommand::NewProject);
        assert!(matches!(
            app.file_dialog,
            Some(FileDialog::NewProject { .. })
        ));
        app.file_dialog = None;
        app.submit_new_project(&ctx, parent.clone(), "p".to_owned(), true, false);
        assert!(app.file_dialog.is_none());
        assert!(app.project_session.is_some());
        assert!(directory.path().join("p/project.rwprj").is_file());

        app.submit_new_project(&ctx, parent, "p".to_owned(), false, false);
        assert!(matches!(
            app.file_dialog,
            Some(FileDialog::NewProject { error: Some(_), .. })
        ));
        assert!(app.project_session.is_some());
    }

    // {
    //   "責務": { "unsaved_session_requires_confirmation": "未保存の作業があれば確認画面を挟むことを確かめる" },
    //   "処理": ["未保存の新規CSVでcommandを実行する", "sourceなしで作成してもsessionが残ることを確認する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn unsaved_session_requires_confirmation() {
        let ctx = egui::Context::default();
        let directory = tempfile::tempdir().expect("tempdir");
        let mut document = CsvDocument::new_blank(1, 1, None).expect("blank");
        document.set_cell(0, 0, "x".to_owned()).expect("edit");
        let mut app = RowlyApp {
            document: Some(document),
            ..RowlyApp::default()
        };

        app.run_file_command(&ctx, CoreCommand::NewProject);
        assert!(matches!(app.file_dialog, Some(FileDialog::Discard { .. })));
        app.file_dialog = None;
        let parent = directory.path().display().to_string();
        app.submit_new_project(&ctx, parent, "p".to_owned(), true, true);
        assert!(directory.path().join("p/project.rwprj").is_file());
        assert!(app.project_session.is_none());
        assert!(app.document.as_ref().is_some_and(CsvDocument::is_dirty));
    }
}
