use crate::{
    process::{
        CellRef, CsvDocument, CsvFileWatcher, ValidationViolation,
        calculation::{CalculationEngine, CalculationStatus, CalculationTrigger},
    },
    project_session::ProjectSession,
};
use eframe::egui;

#[path = "gui/calculation_panel.rs"]
mod calculation_panel;
#[path = "gui/clipboard.rs"]
mod clipboard;
#[path = "gui/command_bar.rs"]
mod command_bar;
#[path = "gui/document_actions.rs"]
mod document_actions;
#[path = "gui/document_editor.rs"]
mod document_editor;
#[path = "gui/external_changes.rs"]
mod external_changes;
#[path = "gui/file_actions.rs"]
mod file_actions;
#[path = "gui/fonts.rs"]
mod fonts;

#[path = "gui/column_layout.rs"]
mod column_layout;
#[path = "gui_help.rs"]
mod help;
#[path = "gui/history_panel.rs"]
mod history_panel;
#[path = "gui/i18n.rs"]
mod i18n;
#[path = "gui/keytips.rs"]
mod keytips;
#[path = "gui/new_project.rs"]
mod new_project;
#[path = "gui/paste_format.rs"]
mod paste_format;
#[path = "gui/search_panel.rs"]
mod search_panel;
#[path = "gui/table_editor.rs"]
mod table_editor;
#[path = "gui/table_style.rs"]
mod table_style;
#[path = "gui/theme.rs"]
mod theme;
#[path = "gui/view_order.rs"]
mod view_order;
pub use fonts::install_japanese_font;
pub use help::{HelpDocument, HelpTarget};
pub use i18n::{ALL_LANGUAGES, Language, tr, tr_args};
pub use theme::apply as apply_theme;

// {
//   責務: [CELL_WIDTH: grid cell・column headerの表示幅をpixel単位で定義する。]
// }
const CELL_WIDTH: f32 = 184.0;
// {
//   責務: [ROW_HEIGHT: grid row・headerの表示高をpixel単位で定義する。]
// }
const ROW_HEIGHT: f32 = 26.0;
// {
//   責務: [GUTTER_WIDTH: row number gutterの表示幅をpixel単位で定義する。]
// }
const GUTTER_WIDTH: f32 = 56.0;

// {
//   責務: [CalculationCommand: GUIから実行できるCalculation操作を識別する。]
//   選択肢: [Bind: binding登録。 Unbind: binding解除。 Recalculate: 再計算。 Show: editor表示。]
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalculationCommand {
    Bind,
    Unbind,
    Recalculate,
    Show,
}

impl CalculationCommand {
    // {
    //   責務: [id: CalculationCommandを外部利用向けのstable command IDへ変換する。]
    //   処理: [variantごとに固定したID文字列を返す。]
    //   引数: [self: IDへ変換するCalculationCommand。]
    //   戻り値: [&'static str: 登録済みのstable command ID。]
    // }
    pub const fn id(self) -> &'static str {
        match self {
            Self::Bind => "calculation.bind",
            Self::Unbind => "calculation.unbind",
            Self::Recalculate => "calculation.recalculate",
            Self::Show => "calculation.show",
        }
    }

    // {
    //   責務: [from_id: 登録済みcommand IDを対応するCalculationCommandへ変換する。]
    //   処理: [登録一覧を検索し、一致するIDのcommandを返す。]
    //   引数: [command_id: 検索するstable command ID。]
    //   戻り値: [Option<Self>: 一致時はcommand、不一致時はNone。]
    // }
    pub fn from_id(command_id: &str) -> Option<Self> {
        CALCULATION_COMMANDS
            .into_iter()
            .find(|command| command.id() == command_id)
    }
}

// {
//   責務: [CALCULATION_COMMANDS: stable IDを持つCalculation commandを登録する。]
//   内容: [Bind: calculation.bind。 Unbind: calculation.unbind。 Recalculate: calculation.recalculate。 Show: calculation.show。]
// }
pub const CALCULATION_COMMANDS: [CalculationCommand; 4] = [
    CalculationCommand::Bind,
    CalculationCommand::Unbind,
    CalculationCommand::Recalculate,
    CalculationCommand::Show,
];

// {
//   責務: [WorkspaceMode: RowlyAppが表示する編集・閲覧画面を識別する。]
//   選択肢: [TableEditor: セルと行列を編集。 TextEditor: CSVテキストを編集。 Viewer: 表を閲覧。 Help: ヘルプを表示。]
// }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WorkspaceMode {
    #[default]
    TableEditor,
    TextEditor,
    Viewer,
    Help,
}

// {
//   責務: [StatusMessage: 状態表示をカタログのキーと引数で保持し、言語切替時に組み直せるようにする。]
//   フィールド: [key: カタログのキー。空文字なら翻訳しない文面。 args: （引数名, 値）の一覧。値はコアやOSの技術的な文面を含むため翻訳しない。 suffixes: 本文の後ろへ連結する追記。 details: status.joinで後ろへ繋ぐ詳細。]
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StatusMessage {
    key: &'static str,
    args: Vec<(&'static str, String)>,
    suffixes: Vec<StatusMessage>,
    details: Option<Box<StatusMessage>>,
}

impl StatusMessage {
    // {
    //   責務: [new: キーと引数から状態表示を作る。]
    //   処理: [引数の値を所有する文字列へ複製して保持する。]
    //   引数: [key: カタログのキー。 args: （引数名, 値）の一覧。]
    //   戻り値: [StatusMessage: 追記・詳細なしの状態表示。]
    // }
    pub(super) fn new(key: &'static str, args: &[(&'static str, &str)]) -> Self {
        Self {
            key,
            args: args
                .iter()
                .map(|(name, value)| (*name, (*value).to_owned()))
                .collect(),
            suffixes: Vec::new(),
            details: None,
        }
    }

    // {
    //   責務: [raw: 翻訳しない文面の状態表示を作る。]
    //   処理: [空キーと文面1つの引数で保持する。]
    //   引数: [text: そのまま表示する文。]
    //   戻り値: [StatusMessage: 言語切替でも変わらない状態表示。]
    // }
    pub(super) fn raw(text: impl Into<String>) -> Self {
        Self {
            key: "",
            args: vec![("text", text.into())],
            suffixes: Vec::new(),
            details: None,
        }
    }

    // {
    //   責務: [with_suffix: 本文の後ろへ連結する追記を加える。]
    //   処理: [追記を末尾へ積む。]
    //   引数: [self: 元の状態表示。 suffix: 追記する状態表示。]
    //   戻り値: [StatusMessage: 追記を加えた状態表示。]
    // }
    pub(super) fn with_suffix(mut self, suffix: StatusMessage) -> Self {
        self.suffixes.push(suffix);
        self
    }

    // {
    //   責務: [with_details: status.joinで繋ぐ詳細を加える。]
    //   処理: [詳細を保持し、表示時に本文と詳細を言語別の区切りで繋ぐ。]
    //   引数: [self: 元の状態表示。 details: 後ろへ繋ぐ詳細。]
    //   戻り値: [StatusMessage: 詳細を加えた状態表示。]
    // }
    pub(super) fn with_details(mut self, details: StatusMessage) -> Self {
        self.details = Some(Box::new(details));
        self
    }

    // {
    //   責務: [text: 指定言語で状態表示の文を組み立てる。]
    //   処理: [キーが空なら文面をそのまま、引数なしならtr、引数ありならtr_argsで変換し、追記と詳細を繋ぐ。]
    //   引数: [self: 状態表示。 language: 表示言語。]
    //   戻り値: [String: 画面に出す文。]
    // }
    pub(super) fn text(&self, language: Language) -> String {
        let mut text = if self.key.is_empty() {
            self.args
                .first()
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        } else if self.args.is_empty() {
            tr(language, self.key)
        } else {
            let args: Vec<(&str, &str)> = self
                .args
                .iter()
                .map(|(name, value)| (*name, value.as_str()))
                .collect();
            tr_args(language, self.key, &args)
        };
        for suffix in &self.suffixes {
            text.push_str(&suffix.text(language));
        }
        match &self.details {
            Some(details) => tr_args(
                language,
                "status.join",
                &[("status", &text), ("details", &details.text(language))],
            ),
            None => text,
        }
    }
}

// {
//   責務: [RowlyApp: CSV documentとGUI各画面の状態を保持し、ユーザー操作をprocess APIへ仲介する。]
//   フィールド: [mode/help_return_mode: 現在画面とhelpからの復帰先。 path_input/reference_input: pathとcell address入力。 code_buffer/code_buffer_dirty: CSV text編集値と未適用状態。 document/file_watcher: 開いたCSVと外部変更監視。 status/zoom: 表示messageと拡大率。 selection/selection_anchor: 選択cellと範囲起点。 editing/edit_value: inline edit状態と入力text。 validation_candidates_open/validation_candidate_index: 入力候補popup状態。 help: help viewer。 view: 表示だけの並べ替え状態と表示行から文書行への対応表。 history_panel_open: 操作履歴パネルの開閉。 keytips: Alt KeyTipsの入力途中の状態。 paste_format_dialog/paste_format_waiting: 形式を選んで貼り付ける確認画面と、貼り付けイベント待ちの印。 file_dialog: 新規作成・別名保存・コピー保存・破棄確認の画面状態。 search: 検索・置換パネルの状態。 language: 画面の表示言語。]
// }
pub struct RowlyApp {
    mode: WorkspaceMode,
    help_return_mode: WorkspaceMode,
    path_input: String,
    reference_input: String,
    code_buffer: String,
    code_buffer_dirty: bool,
    document: Option<CsvDocument>,
    calculation_engine: CalculationEngine,
    project_session: Option<ProjectSession>,
    project_source_id: Option<String>,
    calculation_bindings_dirty: bool,
    calculation_expression: String,
    calculation_panel_expanded: bool,
    calculation_trigger: CalculationTrigger,
    calculation_editor_target: Option<CellRef>,
    file_watcher: Option<CsvFileWatcher>,
    status: StatusMessage,
    zoom: f32,
    selection: CellRef,
    selection_anchor: CellRef,
    editing: bool,
    edit_value: String,
    validation_candidates_open: bool,
    validation_candidate_index: usize,
    help: help::HelpViewer,
    view: view_order::ViewOrderState,
    history_panel_open: bool,
    keytips: keytips::KeyTips,
    paste_format_dialog: Option<paste_format::PasteFormatDialog>,
    paste_format_waiting: bool,
    file_dialog: Option<file_actions::FileDialog>,
    search: search_panel::SearchPanel,
    language: Language,
}

impl Default for RowlyApp {
    // {
    //   責務: [default: 初期画面に必要なGUI状態を作る。]
    //   処理: [table editor、空入力、A1選択、既定zoom、空documentとhelp viewerを設定する。]
    //   引数: []
    //   戻り値: [RowlyApp: CSV未読込の初期GUI状態。]
    // }
    fn default() -> Self {
        let language = i18n::initial_language();
        Self {
            mode: WorkspaceMode::TableEditor,
            help_return_mode: WorkspaceMode::TableEditor,
            path_input: String::new(),
            reference_input: "A1".to_owned(),
            code_buffer: String::new(),
            code_buffer_dirty: false,
            document: None,
            calculation_engine: CalculationEngine::default(),
            project_session: None,
            project_source_id: None,
            calculation_bindings_dirty: false,
            calculation_expression: String::new(),
            calculation_panel_expanded: false,
            calculation_trigger: CalculationTrigger::DependencyChange,
            calculation_editor_target: None,
            file_watcher: None,
            status: StatusMessage::new("status.open_csv", &[]),
            zoom: 100.0,
            selection: CellRef::new(0, 0),
            selection_anchor: CellRef::new(0, 0),
            editing: false,
            edit_value: String::new(),
            validation_candidates_open: false,
            validation_candidate_index: 0,
            help: help::HelpViewer::default(),
            view: view_order::ViewOrderState::default(),
            history_panel_open: false,
            keytips: keytips::KeyTips::default(),
            paste_format_dialog: None,
            paste_format_waiting: false,
            file_dialog: None,
            search: search_panel::SearchPanel::default(),
            language,
        }
    }
}

impl RowlyApp {
    // {
    //   責務: [t: 現在の表示言語でカタログのキーを文字へ変換する。]
    //   処理: [i18n::trへ現在のlanguageとキーを渡す。]
    //   引数: [self: 表示言語を持つ画面状態。 key: カタログのキー。]
    //   戻り値: [String: 画面に出す文。]
    // }
    pub(super) fn t(&self, key: &str) -> String {
        tr(self.language, key)
    }

    // {
    //   責務: [t_args: 名前付き引数を含む文を現在の表示言語で組み立てる。]
    //   処理: [i18n::tr_argsへ現在のlanguageとキーと引数を渡す。]
    //   引数: [self: 表示言語を持つ画面状態。 key: カタログのキー。 args: （引数名, 値）の一覧。]
    //   戻り値: [String: 引数を埋めた文。]
    // }
    pub(super) fn t_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        tr_args(self.language, key, args)
    }

    // {
    //   責務: [set_language: 表示言語を切り替えて利用者の設定へ保存する。]
    //   処理: [languageを更新し（状態表示は表示時に新言語で組み直される）、保存を試みる（失敗しても画面は動かす）。]
    //   引数: [self: 表示言語を持つ画面状態。 language: 新しい表示言語。]
    //   戻り値: [(): 無し。]
    //   副作用: [利用者の設定ファイルを更新する。]
    // }
    pub(super) fn set_language(&mut self, language: Language) {
        if self.language != language {
            self.language = language;
            i18n::persist_language(language);
        }
    }

    // {
    //   責務: [set_status: キーと引数を保持した状態表示を設定する。]
    //   処理: [StatusMessage::newでキーと引数を保存し、statusを置き換える。表示時に現在の言語で文へ変換する。]
    //   引数: [self: statusを持つ画面状態。 key: カタログのキー。 args: （引数名, 値）の一覧。]
    //   戻り値: [(): 無し。]
    //   副作用: [statusを更新する。]
    // }
    pub(super) fn set_status(&mut self, key: &'static str, args: &[(&'static str, &str)]) {
        self.status = StatusMessage::new(key, args);
    }

    // {
    //   責務: [set_status_raw: 翻訳しない文面（コアやOSが返した技術的なエラー文）を状態表示へ設定する。]
    //   処理: [StatusMessage::rawで文面をそのまま保存する。言語を切り替えても変わらない。]
    //   引数: [self: statusを持つ画面状態。 text: そのまま表示する文。]
    //   戻り値: [(): 無し。]
    //   副作用: [statusを更新する。]
    // }
    pub(super) fn set_status_raw(&mut self, text: impl Into<String>) {
        self.status = StatusMessage::raw(text);
    }

    // {
    //   責務: [show_workspace: 選択中modeに対応するhelp・table・text・viewer画面を描画する。]
    //   処理: [document未読込表示、mode別widget、text buffer変更状態を更新する。]
    //   引数: [self: workspace・document・buffer状態。 ctx: workspace描画先。]
    //   戻り値: [(): 選択modeの画面を描画する。]
    // }
    fn show_workspace(&mut self, ctx: &egui::Context) {
        if self.mode == WorkspaceMode::Help {
            if self.help.show(ctx, self.language) {
                self.mode = self.help_return_mode;
            }
            return;
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.document.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    ui.add_space(theme::SPACE_4);
                    ui.heading("Rowly");
                    ui.label(
                        egui::RichText::new(self.t("workspace.empty"))
                            .size(theme::FONT_BODY)
                            .color(theme::palette_for(ctx.theme()).subtext),
                    );
                });
                return;
            }

            match self.mode {
                WorkspaceMode::TableEditor => {
                    self.show_table_toolbar(ui);
                    self.show_calculation_panel(ui);
                    self.show_search_panel(ui);
                    self.show_editor_grid(ui);
                }
                WorkspaceMode::TextEditor => {
                    ui.heading(self.t("toolbar.text_editor"));
                    ui.label(self.t("text_editor.guidance"));
                    if self.code_buffer_dirty {
                        ui.weak(self.t("text_editor.unapplied"));
                    }
                    let mut changed = false;
                    egui::ScrollArea::both().show(ui, |ui| {
                        changed = ui
                            .add(
                                egui::TextEdit::multiline(&mut self.code_buffer)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(20),
                            )
                            .changed();
                    });
                    if changed {
                        self.code_buffer_dirty = true;
                    }
                }
                WorkspaceMode::Viewer => {
                    self.show_search_panel(ui);
                    let scroll = std::mem::take(&mut self.search.scroll_pending);
                    let current = self.search.current_cell();
                    let document = self.document.as_ref().expect("document checked above");
                    self.show_table_preview(
                        ui,
                        document,
                        &self.calculation_engine,
                        true,
                        (current, scroll),
                    );
                }
                WorkspaceMode::Help => unreachable!("handled before workspace rendering"),
            }
        });
    }

    /// {
    ///   責務: [open_help_home: ヘルプの入口画面またはショートカット一覧を開き、元画面への復帰先を保持する。]
    ///   処理: [初回遷移時のmodeを保存してviewerを指定の入口へ切り替え、modeをHelpにする。]
    ///   引数: [self: modeとhelp viewerを持つ画面状態。 shortcuts: trueでショートカット一覧、falseで入口画面。]
    ///   戻り値: [(): help画面へ遷移する。]
    /// }
    pub fn open_help_home(&mut self, shortcuts: bool) {
        if self.mode != WorkspaceMode::Help {
            self.help_return_mode = self.mode;
        }
        self.help.open_home(shortcuts);
        self.mode = WorkspaceMode::Help;
    }

    /// {
    ///   責務: [open_help_target: 指定されたhelp targetを開き、元画面への復帰先を保持する。]
    ///   処理: [初回遷移時のmodeを保存してhelp viewerを開き、modeをHelpにする。]
    ///   引数: [self: modeとhelp viewerを持つ画面状態。 target: 表示するhelp文書とanchor。]
    ///   戻り値: [(): help画面へ遷移する。]
    /// }
    pub fn open_help_target(&mut self, target: help::HelpTarget) {
        if self.mode != WorkspaceMode::Help {
            self.help_return_mode = self.mode;
        }
        self.help.open(target);
        self.mode = WorkspaceMode::Help;
    }

    // {
    //   責務: [show_table_preview: documentの全rowをread-only gridとして表示する。]
    //   処理: [row numberとcell valueを描画し、binding targetはderived resultを表示する。]
    //   引数: [self: GUI状態。 ui: preview描画先。 document: canonical CSV。 calculation_engine: derived result source。 header: 先頭rowを見出し扱いするか。 search: 現在の検索結果cellと、そこへscrollするか。]
    //   戻り値: [(): document内容を閲覧表示する。]
    // }
    fn show_table_preview(
        &self,
        ui: &mut egui::Ui,
        document: &CsvDocument,
        calculation_engine: &CalculationEngine,
        header: bool,
        search: (Option<CellRef>, bool),
    ) {
        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("csv_preview")
                .striped(true)
                .min_col_width(80.0)
                .show(ui, |ui| {
                    for (row_index, row) in document.rows().enumerate() {
                        ui.weak((row_index + 1).to_string());
                        for (column_index, value) in row.iter().enumerate() {
                            let derived_result = calculation_engine
                                .bindings()
                                .find(|binding| {
                                    binding.target().single_cell()
                                        == Some(CellRef::new(row_index, column_index))
                                })
                                .and_then(|binding| calculation_engine.result(binding.id()));
                            let display_value = derived_result
                                .and_then(|result| result.value.as_deref())
                                .unwrap_or(value);
                            let cell = ui.scope(|ui| {
                                if header && row_index == 0 {
                                    ui.strong(display_value);
                                } else if let Some(result) = derived_result {
                                    match &result.status {
                                        CalculationStatus::Evaluated => {
                                            ui.colored_label(
                                                egui::Color32::LIGHT_BLUE,
                                                display_value,
                                            );
                                        }
                                        CalculationStatus::Stale => {
                                            ui.colored_label(
                                                egui::Color32::YELLOW,
                                                format!("{display_value} (stale)"),
                                            );
                                        }
                                        CalculationStatus::Error(error) => {
                                            ui.colored_label(
                                                egui::Color32::LIGHT_RED,
                                                format!("#ERROR: {error}"),
                                            );
                                        }
                                        CalculationStatus::Pending => {
                                            ui.weak(self.t("calc.status.pending"));
                                        }
                                    }
                                } else {
                                    ui.label(display_value);
                                }
                            });
                            if search.0 == Some(CellRef::new(row_index, column_index)) {
                                // 現在の検索結果を枠で示す
                                ui.painter().rect_stroke(
                                    cell.response.rect,
                                    0.0,
                                    ui.visuals().selection.stroke,
                                    egui::StrokeKind::Outside,
                                );
                                if search.1 {
                                    cell.response.scroll_to_me(None);
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    }

    // {
    //   責務: [show_status: status・table dimensions・dirty state・zoom controlを下部panelへ表示する。]
    //   処理: [documentの有無とbuffer/document dirty stateを確認し、help以外でzoom sliderを描画する。]
    //   引数: [self: status・document・mode・zoomを保持する画面状態。 ctx: status panel描画先。]
    //   戻り値: [(): status panelを描画し、zoom入力を更新する。]
    // }
    fn show_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.status.text(self.language));
                if let Some(document) = self.document.as_ref() {
                    ui.separator();
                    ui.label(self.t_args(
                        "status.dimensions",
                        &[
                            ("rows", &document.row_count().to_string()),
                            ("columns", &document.column_count().to_string()),
                        ],
                    ));
                    ui.label(self.t(if self.code_buffer_dirty {
                        "status.code_modified"
                    } else if document.is_unassigned() {
                        "status.unassigned"
                    } else if document.is_dirty() {
                        "status.modified"
                    } else {
                        "status.saved"
                    }));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.mode != WorkspaceMode::Help {
                        ui.add(egui::Slider::new(&mut self.zoom, 50.0..=200.0).suffix("%"));
                    }
                });
            });
        });
    }
}

impl eframe::App for RowlyApp {
    // {
    //   責務: [update: egui frameごとに外部変更とGUI操作を処理し各panelを描画する。]
    //   処理: [change polling・KeyTips・検索key・grid keyboard・menu・toolbar・conflict・status・workspaceの順に実行する。]
    //   引数: [self: frame間で保持するRowlyApp状態。 ctx: 現在のegui context。 _frame: eframe frame handle。]
    //   戻り値: [(): 1 frame分のGUIを更新する。]
    // }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_external_changes();
        self.handle_keytips(ctx);
        self.handle_search_keys(ctx);
        self.handle_file_shortcuts(ctx);
        self.handle_grid_keys(ctx);
        self.handle_calculation_shortcuts(ctx);
        self.show_menu(ctx);
        self.show_toolbar(ctx);
        self.show_external_conflicts(ctx);
        self.show_status(ctx);
        self.show_history_panel(ctx);
        self.show_paste_format_dialog(ctx);
        self.show_file_dialog(ctx);
        self.show_workspace(ctx);
        self.show_keytips(ctx);
    }
}

// {
//   責務: [column_label: 0-based column indexをspreadsheet形式のcolumn labelへ変換する。]
//   処理: [indexを26進相当で分解し、A始まりの大文字列に組み立てる。]
//   引数: [column: 0-based column index。]
//   戻り値: [String: A・Z・AA形式のcolumn label。]
// }
fn column_label(mut column: usize) -> String {
    column += 1;
    let mut letters = Vec::new();
    while column > 0 {
        let remainder = (column - 1) % 26;
        letters.push((b'A' + remainder as u8) as char);
        column = (column - 1) / 26;
    }
    letters.iter().rev().collect()
}

// {
//   責務: [validation_status: 入力規則違反をstatus表示用のStatusMessageへ整形する。]
//   処理: [先頭3件のrow・column・value・ruleを技術的な文面として列挙し、残件数があれば別キーで表す。]
//   引数: [violations: documentが返した入力規則違反一覧。]
//   戻り値: [StatusMessage: 最大3件の詳細と残件数を含む状態表示。]
// }
fn validation_status(violations: &[ValidationViolation]) -> StatusMessage {
    let details = violations
        .iter()
        .take(3)
        .map(|violation| {
            format!(
                "record {}, {} value {:?} rejected by {:?}",
                violation.cell().row(),
                column_label(violation.cell().column()),
                violation.value(),
                violation.rule()
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let remaining = violations.len().saturating_sub(3);
    if remaining == 0 {
        StatusMessage::new("validation.rejected", &[("details", &details)])
    } else {
        StatusMessage::new(
            "validation.rejected_more",
            &[("details", &details), ("remaining", &remaining.to_string())],
        )
    }
}

// {
//   責務: [cell_range: 2つのcell referenceから包含範囲のrow・column境界を求める。]
//   処理: [各dimensionの小さい方と大きい方を選ぶ。]
//   引数: [first: 範囲端のcell。 second: もう一方の範囲端。]
//   戻り値: [(usize, usize, usize, usize): 最小row・最大row・最小column・最大column。]
// }
fn cell_range(first: CellRef, second: CellRef) -> (usize, usize, usize, usize) {
    (
        first.row().min(second.row()),
        first.row().max(second.row()),
        first.column().min(second.column()),
        first.column().max(second.column()),
    )
}

// {
//   責務: [update_selection: grid selection・anchor・address input・editing stateを同期する。]
//   処理: [referenceをbounds内へclampし、extendでanchor維持を選び、selectionと入力欄を更新する。]
//   引数: [selection: 選択中cell。 anchor: 範囲選択起点。 reference_input: address text。 editing: inline edit状態。 reference: 移動先。 extend: 範囲選択を継続するか。 bounds: row・column count。]
//   戻り値: [(): 4つの画面stateを選択先に同期する。]
// }
fn update_selection(
    selection: &mut CellRef,
    anchor: &mut CellRef,
    reference_input: &mut String,
    editing: &mut bool,
    reference: CellRef,
    extend: bool,
    bounds: (usize, usize),
) {
    let reference = CellRef::new(
        reference.row().min(bounds.0.saturating_sub(1)),
        reference.column().min(bounds.1.saturating_sub(1)),
    );
    if !extend {
        *anchor = reference;
    }
    *selection = reference;
    *reference_input = reference.to_string();
    *editing = false;
}

impl RowlyApp {}

#[cfg(test)]
mod status_language_tests {
    use super::*;

    // {
    //   責務: [status_follows_language_switch: 定型の状態表示が言語切替で追従することを確かめる。]
    //   処理: [定型文と翻訳しない文面を保持し、言語ごとの表示が変わるか、文面が変わらないかを確認する。]
    //   引数: []
    //   戻り値: [(): 失敗時はpanicする。]
    // }
    #[test]
    fn status_follows_language_switch() {
        let mut app = RowlyApp::default();
        app.set_status("status.open_csv", &[]);
        assert_eq!(
            app.status.text(Language::En),
            tr(Language::En, "status.open_csv")
        );
        assert_eq!(
            app.status.text(Language::Ja),
            tr(Language::Ja, "status.open_csv")
        );
        app.set_status_raw("custom message");
        assert_eq!(app.status.text(Language::En), "custom message");
        assert_eq!(app.status.text(Language::Ja), "custom message");
    }

    // {
    //   責務: [status_with_args_follows_language_switch: 引数付きの状態表示が言語切替で組み直され、引数が保たれることを確かめる。]
    //   処理: [pathつきの保存文を言語ごとに組み立て、文面が変わりpathが残ることを確認する。]
    //   引数: []
    //   戻り値: [(): 失敗時はpanicする。]
    // }
    #[test]
    fn status_with_args_follows_language_switch() {
        let mut app = RowlyApp::default();
        app.set_status("file.saved", &[("path", "/tmp/data.csv")]);
        let ja = app.status.text(Language::Ja);
        let en = app.status.text(Language::En);
        assert_ne!(ja, en);
        assert!(ja.contains("/tmp/data.csv"));
        assert!(en.contains("/tmp/data.csv"));
        assert_eq!(
            en,
            tr_args(Language::En, "file.saved", &[("path", "/tmp/data.csv")])
        );
    }
}
