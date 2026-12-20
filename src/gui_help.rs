use eframe::egui;

use super::{Language, tr};

#[path = "gui_help_shortcuts.rs"]
mod shortcuts;

/// {
///   責務: [HelpDocument: viewerで表示できる文書の種類を識別し、対応する見出し・file・sourceを返す。]
///   選択肢: [Reference: DSL文法。 Tutorial: DSL手順。 Bindings: 変数・定数規則。 StandardLibrary: 標準関数。]
/// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpDocument {
    Reference,
    Tutorial,
    Bindings,
    StandardLibrary,
}

impl HelpDocument {
    // {
    //   責務: [ALL: viewerへ読み込む全HelpDocumentを列挙する。]
    // }
    const ALL: [Self; 4] = [
        Self::Reference,
        Self::Tutorial,
        Self::Bindings,
        Self::StandardLibrary,
    ];

    // {
    //   責務: [PRIMARY: navigationの主tabへ表示するhelp文書を列挙する。]
    // }
    const PRIMARY: [Self; 2] = [Self::Reference, Self::Tutorial];

    // {
    //   責務: [title: help画面で使う文書表示名を現在言語で返す。]
    //   処理: [文書種別ごとの翻訳キーを選び、カタログから文を引く。]
    //   引数: [self: 表示名を求める文書種別。 language: 表示言語。]
    //   戻り値: [String: 翻訳済みの文書title。]
    // }
    fn title(self, language: Language) -> String {
        let key = match self {
            Self::Reference => "help.doc.reference",
            Self::Tutorial => "help.doc.tutorial",
            Self::Bindings => "help.doc.bindings",
            Self::StandardLibrary => "help.doc.standard_library",
        };
        tr(language, key)
    }

    // {
    //   責務: [file_name: 文書のlink解決とheader表示に使うfile名を返す。]
    //   引数: [self: file名を求める文書種別。]
    //   戻り値: [&'static str: docs配下のMarkdown file名。]
    // }
    fn file_name(self) -> &'static str {
        match self {
            Self::Reference => "DSL_REFERENCE.md",
            Self::Tutorial => "DSL_TUTORIAL.md",
            Self::Bindings => "DSL_BINDINGS.md",
            Self::StandardLibrary => "DSL_STANDARD_LIBRARY.md",
        }
    }

    // {
    //   責務: [source: compile時に埋め込んだMarkdown本文を返す。]
    //   処理: [日本語ならdocs直下、それ以外の言語ならdocs/en配下の埋め込み本文を選ぶ。]
    //   引数: [self: sourceを求める文書種別。 language: 表示言語。]
    //   戻り値: [&'static str: 対応するdocs Markdown本文。]
    // }
    fn source(self, language: Language) -> &'static str {
        if language == Language::Ja {
            match self {
                Self::Reference => include_str!("../docs/DSL_REFERENCE.md"),
                Self::Tutorial => include_str!("../docs/DSL_TUTORIAL.md"),
                Self::Bindings => include_str!("../docs/DSL_BINDINGS.md"),
                Self::StandardLibrary => include_str!("../docs/DSL_STANDARD_LIBRARY.md"),
            }
        } else {
            match self {
                Self::Reference => include_str!("../docs/en/DSL_REFERENCE.md"),
                Self::Tutorial => include_str!("../docs/en/DSL_TUTORIAL.md"),
                Self::Bindings => include_str!("../docs/en/DSL_BINDINGS.md"),
                Self::StandardLibrary => include_str!("../docs/en/DSL_STANDARD_LIBRARY.md"),
            }
        }
    }
}

/// {
///   責務: [HelpTarget: help viewerで開く文書と見出しanchorを指定する。]
///   フィールド: [document: 表示する文書種別。 anchor: 開始位置として解決するanchorまたはslug化した見出し名。]
/// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpTarget {
    pub document: HelpDocument,
    pub anchor: String,
}

impl HelpTarget {
    /// {
    ///   責務: [new: 文書とanchorからHelpTargetを作成する。]
    ///   処理: [anchor入力を所有Stringへ変換してfieldへ保存する。]
    ///   引数: [document: 開く文書。 anchor: 開始位置のanchorまたはslug化した見出し名。]
    ///   戻り値: [HelpTarget: 指定文書の開始位置。]
    /// }
    pub fn new(document: HelpDocument, anchor: impl Into<String>) -> Self {
        Self {
            document,
            anchor: anchor.into(),
        }
    }
}

// {
//   責務: [HelpSection: 解析済み見出しの識別子・表示名・階層・本文を保持する。]
//   フィールド: [anchor: link/scroll用id。 title: 表示heading。 level: Markdown heading階層。 body: 見出しから次見出しまでの本文。]
// }
#[derive(Debug)]
struct HelpSection {
    anchor: String,
    title: String,
    level: usize,
    body: String,
}

// {
//   責務: [HelpPage: HelpDocumentの見出しsectionを解析して保持する。]
//   フィールド: [document: 元文書種別。 sections: 順番を保った解析済みsection。]
// }
#[derive(Debug)]
struct HelpPage {
    document: HelpDocument,
    sections: Vec<HelpSection>,
}

impl HelpPage {
    // {
    //   責務: [new: HelpDocumentのsourceをsection一覧へ解析してHelpPageを作成する。]
    //   処理: [言語別のdocument.sourceをparse_sectionsへ渡してsectionを格納する。]
    //   引数: [document: 解析対象の文書種別。 language: 本文を選ぶ表示言語。]
    //   戻り値: [HelpPage: documentと解析済み見出し一覧。]
    // }
    fn new(document: HelpDocument, language: Language) -> Self {
        Self {
            document,
            sections: parse_sections(document.source(language)),
        }
    }

    // {
    //   責務: [first_anchor: 最初のsectionのanchorを返す。]
    //   引数: [self: anchor一覧を保持するpage。]
    //   戻り値: [&str: 先頭anchor。sectionがない場合は空文字列。]
    // }
    fn first_anchor(&self) -> &str {
        self.sections
            .first()
            .map_or("", |section| section.anchor.as_str())
    }

    // {
    //   責務: [anchor_for: requested valueに一致するsection anchorを解決する。]
    //   処理: [anchorの完全一致またはslug化したtitleとの大文字小文字を無視した一致を探す。]
    //   引数: [self: 検索対象section一覧。 requested: anchorまたはslug化したheading名。]
    //   戻り値: [Option<&str>: 一致したsection anchor。見つからなければNone。]
    // }
    fn anchor_for(&self, requested: &str) -> Option<&str> {
        self.sections
            .iter()
            .find(|section| {
                section.anchor == requested
                    || slugify(&section.title).eq_ignore_ascii_case(requested)
            })
            .map(|section| section.anchor.as_str())
    }
}

// {
//   責務: [READING_WIDTH: 本文・一覧の最大幅（約72文字相当）をpxで定める。]
// }
const READING_WIDTH: f32 = 640.0;

// {
//   責務: [NAVIGATION_WIDTH: 左列（見出しツリー）の固定幅をpxで定める。]
// }
const NAVIGATION_WIDTH: f32 = 240.0;

// {
//   責務: [SEARCH_RESULT_LIMIT: 検索結果として一度に並べる見出しの最大件数を定める。]
// }
const SEARCH_RESULT_LIMIT: usize = 50;

// {
//   責務: [COMMON_TASKS: 「よくある作業」の6件を、作業名の翻訳キー・文書・移動先anchor（先頭が遷移先）で定義する。]
//   補足: [anchorが空文字の場合は文書の先頭見出しへ移動する。]
// }
const COMMON_TASKS: [(&str, HelpDocument, &[&str]); 6] = [
    ("help.task.formula", HelpDocument::Reference, &["source"]),
    ("help.task.cells", HelpDocument::Reference, &["cells"]),
    ("help.task.size", HelpDocument::Reference, &["dimensions"]),
    ("help.task.flow", HelpDocument::Reference, &["if", "for"]),
    (
        "help.task.function",
        HelpDocument::Reference,
        &["functions", "classes"],
    ),
    ("help.task.tutorial", HelpDocument::Tutorial, &[""]),
];

// {
//   責務: [HelpView: ヘルプ本文領域に何を出すかを区別する。]
//   選択肢: [Landing: 検索が空の初期表示（ショートカット一覧への入口とよくある作業）。 Shortcuts: ショートカット一覧。 Document: 選択中のMarkdown文書。]
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HelpView {
    Landing,
    Shortcuts,
    Document,
}

// {
//   責務: [HelpAction: 本文領域の操作がviewerへ要求する状態変更を表す。]
//   選択肢: [Open: 文書の見出しへ移動。 Shortcuts: ショートカット一覧を開く。]
// }
enum HelpAction {
    Open(HelpTarget),
    Shortcuts,
}

// {
//   責務: [SearchHit: 検索に一致した見出し1件の文書・anchor・表示名を保持する。]
//   フィールド: [document: 文書種別。 anchor: 見出しanchor。 title: 見出し名。]
// }
struct SearchHit {
    document: HelpDocument,
    anchor: String,
    title: String,
}

/// {
///   責務: [HelpViewer: ヘルプの検索・文書切り替え・見出しツリー・本文表示・内部link移動状態を管理する。]
///   フィールド: [pages: 解析済み文書。 pages_language: pagesを構築した言語。 view: 本文領域の表示種別。 active_document: 表示中文書。 selected_anchor: 選択見出し。 query: 最上段の検索入力。 pending_scroll: 次回表示時に移動するanchor。]
/// }
#[derive(Debug)]
pub struct HelpViewer {
    pages: Vec<HelpPage>,
    pages_language: Language,
    view: HelpView,
    active_document: HelpDocument,
    selected_anchor: String,
    query: String,
    pending_scroll: Option<String>,
}

impl Default for HelpViewer {
    // {
    //   責務: [default: 全help文書を読み込み、初期表示（入口画面）のviewerを作る。]
    //   処理: [日本語でHelpDocument::ALLからpageを構築し、referenceの先頭sectionを選択状態にする。言語はshowで切り替わる。]
    //   引数: []
    //   戻り値: [HelpViewer: 入口画面を初期表示するviewer state。]
    // }
    fn default() -> Self {
        let pages = build_pages(Language::Ja);
        let active_document = HelpDocument::Reference;
        let selected_anchor = pages
            .iter()
            .find(|page| page.document == active_document)
            .map_or_else(String::new, |page| page.first_anchor().to_owned());
        Self {
            pages,
            pages_language: Language::Ja,
            view: HelpView::Landing,
            active_document,
            selected_anchor,
            query: String::new(),
            pending_scroll: None,
        }
    }
}

impl HelpViewer {
    // {
    //   責務: [set_language: 表示言語が変わった場合にpageを再構築し、選択anchorを有効に保つ。]
    //   処理: [保持言語と同じなら何もしない。異なれば全pageを作り直し、selected_anchorが新pageで無効なら先頭anchorへ戻す。active_documentは維持する。]
    //   引数: [self: 更新対象のviewer。 language: 現在の表示言語。]
    //   戻り値: [(): 必要時のみpagesとselected_anchorを更新する。]
    // }
    fn set_language(&mut self, language: Language) {
        if self.pages_language == language {
            return;
        }
        self.pages = build_pages(language);
        self.pages_language = language;
        let page = self.page(self.active_document);
        let anchor = page
            .anchor_for(&self.selected_anchor)
            .unwrap_or_else(|| page.first_anchor())
            .to_owned();
        self.selected_anchor = anchor;
        self.pending_scroll = None;
    }

    /// {
    ///   責務: [open: 指定targetへviewerのactive documentと見出し選択を移す。]
    ///   処理: [文書内でanchorまたはslug化したheading名を解決し、見つからない場合は先頭anchorを選ぶ。本文表示へ切り替え、どのtargetでも検索入力をclearする。]
    ///   引数: [self: 更新対象のviewer state。 target: 開く文書と開始位置。]
    ///   戻り値: [(): 選択位置と次回scroll先を更新する。]
    /// }
    pub fn open(&mut self, target: HelpTarget) {
        let page = self.page(target.document);
        let anchor = page
            .anchor_for(&target.anchor)
            .unwrap_or_else(|| page.first_anchor())
            .to_owned();
        self.active_document = target.document;
        self.selected_anchor.clone_from(&anchor);
        self.query.clear();
        self.view = HelpView::Document;
        self.pending_scroll = Some(anchor);
    }

    /// {
    ///   責務: [show: ヘルプ画面（検索欄・文書切り替え・見出しツリー・本文）をeguiへ描画する。]
    ///   処理: [最上段・左列・本文の順に描画し、操作に応じてviewer stateを更新する。]
    ///   引数: [self: 文書・選択・検索・scroll stateを保持するviewer。 ctx: 表示用egui context。 language: 固定文言の表示言語。]
    ///   戻り値: [bool: worksheetへ戻る操作が選択された場合true。]
    ///   副作用: [検索入力・文書選択・内部link操作に応じてviewer stateを更新する。]
    /// }
    pub fn show(&mut self, ctx: &egui::Context, language: Language) -> bool {
        self.set_language(language);
        let pending = self.pending_scroll.take();
        self.show_top_panel(ctx, language);
        if self.show_navigation(ctx, language, pending.as_deref()) {
            return true;
        }
        self.show_content(ctx, language, pending.as_deref());
        false
    }

    // {
    //   責務: [show_top_panel: 最上段の検索欄と、右側の文書分割ボタン（先頭がショートカット一覧）を描画する。]
    //   処理: [右から左の配置で分割ボタンを置き、残り幅すべてを検索欄に使う。]
    //   引数: [self: 検索入力と文書選択を更新するviewer。 ctx: egui context。 language: 表示言語。]
    //   戻り値: [(): 検索入力と文書選択を更新する。]
    // }
    fn show_top_panel(&mut self, ctx: &egui::Context, language: Language) {
        let mut requested_document = None;
        let mut shortcuts_requested = false;
        egui::TopBottomPanel::top("help_top").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for document in HelpDocument::PRIMARY.into_iter().rev() {
                        let selected =
                            self.view == HelpView::Document && self.active_document == document;
                        if ui
                            .selectable_label(selected, document.title(language))
                            .clicked()
                        {
                            requested_document = Some(document);
                        }
                    }
                    let selected = self.view == HelpView::Shortcuts;
                    if ui
                        .selectable_label(selected, tr(language, "help.doc.shortcuts"))
                        .clicked()
                    {
                        shortcuts_requested = true;
                    }
                    ui.add_space(8.0);
                    ui.add_sized(
                        [ui.available_width(), 26.0],
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text(tr(language, "help.search_hint")),
                    );
                });
            });
            ui.add_space(6.0);
        });
        if shortcuts_requested {
            self.view = HelpView::Shortcuts;
        } else if let Some(document) = requested_document {
            self.open(HelpTarget::new(document, ""));
        }
    }

    // {
    //   責務: [show_navigation: 左列（固定幅）に見出しツリー・関連文書・戻るボタンを描画する。]
    //   処理: [下端へ戻るボタンと関連文書（最大2件）を置き、残りに選択文書の見出しだけをツリーで出す。検索入力で一致した見出しへ絞り、選択見出しが画面内に入るようscrollする。ショートカット一覧の表示中はツリーを出さない。]
    //   引数: [self: viewer。 ctx: egui context。 language: 表示言語。 pending: 画面内へ移したいanchor。]
    //   戻り値: [bool: ワークシートへ戻る操作が選ばれたらtrue。]
    // }
    fn show_navigation(
        &mut self,
        ctx: &egui::Context,
        language: Language,
        pending: Option<&str>,
    ) -> bool {
        let mut close_requested = false;
        let mut requested_document = None;
        let mut requested_anchor = None;
        let view = self.view;
        let current_document = self.active_document;
        let selected_anchor = self.selected_anchor.clone();
        let sections = &self.page(current_document).sections;
        let query = self.query.to_lowercase();
        egui::SidePanel::left("help_navigation")
            .exact_width(NAVIGATION_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    if ui.button(tr(language, "help.back_to_worksheet")).clicked() {
                        close_requested = true;
                    }
                    ui.separator();
                    for document in [HelpDocument::StandardLibrary, HelpDocument::Bindings] {
                        let selected = view == HelpView::Document && current_document == document;
                        if ui
                            .selectable_label(selected, document.title(language))
                            .clicked()
                        {
                            requested_document = Some(document);
                        }
                    }
                    ui.separator();
                    if view == HelpView::Shortcuts {
                        return;
                    }
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("help_heading_list")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for section in sections {
                                    if !section_matches(section, &query) {
                                        continue;
                                    }
                                    let indent = " ".repeat(section.level.saturating_sub(1) * 2);
                                    let highlighted = view == HelpView::Document
                                        && selected_anchor == section.anchor;
                                    let response = ui.selectable_label(
                                        highlighted,
                                        format!("{indent}{}", section.title),
                                    );
                                    if pending == Some(section.anchor.as_str()) {
                                        response.scroll_to_me(None);
                                    }
                                    if response.clicked() {
                                        requested_anchor = Some(section.anchor.clone());
                                    }
                                }
                            });
                    });
                });
            });
        if let Some(document) = requested_document {
            self.open(HelpTarget::new(document, ""));
        } else if let Some(anchor) = requested_anchor {
            self.open(HelpTarget::new(current_document, anchor));
        }
        close_requested
    }

    // {
    //   責務: [show_content: 右列の本文領域を、表示種別に応じて描画する。]
    //   処理: [ショートカット一覧・入口画面・文書本文のいずれかを描画し、返された操作（見出し移動・一覧を開く）をviewerへ反映する。]
    //   引数: [self: viewer。 ctx: egui context。 language: 表示言語。 pending: 見出しへ移動するanchor。]
    //   戻り値: [(): 本文領域を描画し、操作を反映する。]
    // }
    fn show_content(&mut self, ctx: &egui::Context, language: Language, pending: Option<&str>) {
        let mut action = None;
        egui::CentralPanel::default().show(ctx, |ui| match self.view {
            HelpView::Shortcuts => render_shortcuts_view(ui, language, &self.query),
            HelpView::Landing => {
                action = render_landing(ui, &self.pages, language, &self.query);
            }
            HelpView::Document if !self.query.trim().is_empty() => {
                action = render_search_results(ui, &self.pages, language, &self.query);
            }
            HelpView::Document => {
                let page = self.page(self.active_document);
                action = render_document_view(ui, page, language, &self.selected_anchor, pending)
                    .map(HelpAction::Open);
            }
        });
        match action {
            Some(HelpAction::Open(target)) => self.open(target),
            Some(HelpAction::Shortcuts) => self.view = HelpView::Shortcuts,
            None => {}
        }
    }

    // {
    //   責務: [page: document種別に対応する読み込み済みHelpPageを取得する。]
    //   引数: [self: HelpPage一覧を保持するviewer。 document: 取得する文書種別。]
    //   戻り値: [&HelpPage: 対応する解析済みpage。]
    //   補足: [全HelpDocumentをdefault時に読み込むため、未登録は不変条件違反として扱う。]
    // }
    fn page(&self, document: HelpDocument) -> &HelpPage {
        self.pages
            .iter()
            .find(|page| page.document == document)
            .expect("all help documents are loaded")
    }
}

// {
//   責務: [section_matches: 見出し名・anchor・本文のいずれかが検索語を含むか判定する。]
//   引数: [section: 判定対象。 query_lower: 小文字化済みの検索語。空なら常に一致。]
//   戻り値: [bool: 一致すればtrue。]
// }
fn section_matches(section: &HelpSection, query_lower: &str) -> bool {
    let query = query_lower.trim();
    query.is_empty()
        || section.title.to_lowercase().contains(query)
        || section.anchor.to_lowercase().contains(query)
        || section.body.to_lowercase().contains(query)
}

// {
//   責務: [search_hits: 全文書から検索語に一致する見出しを集める。]
//   処理: [文書順・見出し順に走査し、SEARCH_RESULT_LIMIT件で打ち切る。]
//   引数: [pages: 解析済み文書。 query: 検索入力。]
//   戻り値: [Vec<SearchHit>: 一致した見出し。]
// }
fn search_hits(pages: &[HelpPage], query: &str) -> Vec<SearchHit> {
    let query = query.to_lowercase();
    pages
        .iter()
        .flat_map(|page| {
            page.sections
                .iter()
                .filter(|section| section_matches(section, &query))
                .map(|section| SearchHit {
                    document: page.document,
                    anchor: section.anchor.clone(),
                    title: section.title.clone(),
                })
        })
        .take(SEARCH_RESULT_LIMIT)
        .collect()
}

// {
//   責務: [with_reading_width: 子要素を最大READING_WIDTHの中央寄せ領域へ描画する。]
//   引数: [ui: 描画先。 add_contents: 領域内の描画処理。]
//   戻り値: [(): 左右均等の余白で読みやすい幅に収めて描画する。]
// }
fn with_reading_width(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.vertical_centered(|ui| {
        ui.set_max_width(ui.available_width().min(READING_WIDTH));
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), add_contents);
    });
}

// {
//   責務: [render_shortcuts_view: ショートカット一覧の題名と表を読みやすい幅で描画する。]
//   引数: [ui: 描画先。 language: 表示言語。 query: 検索入力（表の絞り込みに使う）。]
//   戻り値: [(): 一覧を描画する。]
// }
fn render_shortcuts_view(ui: &mut egui::Ui, language: Language, query: &str) {
    egui::ScrollArea::vertical()
        .id_salt("help_shortcuts_content")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            with_reading_width(ui, |ui| {
                ui.heading(tr(language, "help.doc.shortcuts"));
                ui.add_space(10.0);
                shortcuts::render_shortcut_table(ui, language, query);
            });
        });
}

// {
//   責務: [render_landing: 検索が空なら「ショートカット一覧を開く」と「よくある作業」を、入力があれば検索結果を描画する。]
//   引数: [ui: 描画先。 pages: 解析済み文書。 language: 表示言語。 query: 検索入力。]
//   戻り値: [Option<HelpAction>: 選ばれた操作。]
// }
fn render_landing(
    ui: &mut egui::Ui,
    pages: &[HelpPage],
    language: Language,
    query: &str,
) -> Option<HelpAction> {
    if !query.trim().is_empty() {
        return render_search_results(ui, pages, language, query);
    }
    let mut action = None;
    with_reading_width(ui, |ui| {
        ui.add_space(12.0);
        let open_shortcuts =
            egui::Button::new(egui::RichText::new(tr(language, "help.shortcuts.open")).size(20.0))
                .min_size(egui::vec2(ui.available_width(), 52.0));
        if ui.add(open_shortcuts).clicked() {
            action = Some(HelpAction::Shortcuts);
        }
        ui.add_space(20.0);
        ui.heading(tr(language, "help.tasks.title"));
        ui.add_space(6.0);
        for (key, document, anchors) in COMMON_TASKS {
            if let Some(target) = render_task_row(ui, pages, language, key, document, anchors) {
                action = Some(HelpAction::Open(target));
            }
        }
    });
    action
}

// {
//   責務: [render_task_row: 「よくある作業」の1行（作業名と移動先の見出し）を描画する。]
//   処理: [移動先anchorを文書内の見出し名へ解決して並べ、作業名のクリックで先頭の移動先を返す。]
//   引数: [ui: 描画先。 pages: 解析済み文書。 language: 表示言語。 key: 作業名の翻訳キー。 document: 移動先文書。 anchors: 移動先anchor（先頭が遷移先）。]
//   戻り値: [Option<HelpTarget>: クリックされた場合の移動先。]
// }
fn render_task_row(
    ui: &mut egui::Ui,
    pages: &[HelpPage],
    language: Language,
    key: &str,
    document: HelpDocument,
    anchors: &[&str],
) -> Option<HelpTarget> {
    let page = pages.iter().find(|page| page.document == document)?;
    let destinations = anchors
        .iter()
        .filter_map(|anchor| {
            let resolved = if anchor.is_empty() {
                page.first_anchor()
            } else {
                page.anchor_for(anchor)?
            };
            page.sections
                .iter()
                .find(|section| section.anchor == resolved)
        })
        .map(|section| section.title.as_str())
        .collect::<Vec<_>>()
        .join(" / ");
    let mut target = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .link(egui::RichText::new(tr(language, key)).size(16.0))
            .clicked()
        {
            target = Some(HelpTarget::new(
                document,
                anchors.first().copied().unwrap_or(""),
            ));
        }
        ui.weak(format!("› {destinations}"));
    });
    target
}

// {
//   責務: [render_search_results: 全文書から一致した見出しを「文書名 › 見出し名」の一覧で描画する。]
//   引数: [ui: 描画先。 pages: 解析済み文書。 language: 表示言語。 query: 検索入力。]
//   戻り値: [Option<HelpAction>: 選ばれた見出しへの移動。]
// }
fn render_search_results(
    ui: &mut egui::Ui,
    pages: &[HelpPage],
    language: Language,
    query: &str,
) -> Option<HelpAction> {
    let hits = search_hits(pages, query);
    let mut action = None;
    egui::ScrollArea::vertical()
        .id_salt("help_search_results")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            with_reading_width(ui, |ui| {
                if hits.is_empty() {
                    ui.weak(tr(language, "help.search_empty"));
                }
                for hit in hits {
                    let label = format!("{} › {}", hit.document.title(language), hit.title);
                    if ui.link(label).clicked() {
                        action = Some(HelpAction::Open(HelpTarget::new(hit.document, hit.anchor)));
                    }
                }
            });
        });
    action
}

// {
//   責務: [render_document_view: 「文書名 › 見出し名」のパンくずを固定表示し、その下に文書本文をscroll領域で描画する。]
//   引数: [ui: 描画先。 page: 表示する文書。 language: 表示言語。 selected_anchor: 選択中の見出し。 pending: 見出しへ移動するanchor。]
//   戻り値: [Option<HelpTarget>: 本文内のlinkがクリックされた場合の移動先。]
// }
fn render_document_view(
    ui: &mut egui::Ui,
    page: &HelpPage,
    language: Language,
    selected_anchor: &str,
    pending: Option<&str>,
) -> Option<HelpTarget> {
    let heading = page
        .sections
        .iter()
        .find(|section| section.anchor == selected_anchor)
        .map_or("", |section| section.title.as_str());
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{} › {heading}", page.document.title(language))).strong(),
        );
        ui.weak(format!("#{selected_anchor}"));
    });
    ui.separator();
    let mut linked_target = None;
    egui::ScrollArea::vertical()
        .id_salt("help_markdown_content")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            with_reading_width(ui, |ui| {
                for (index, section) in page.sections.iter().enumerate() {
                    ui.push_id(("help_section", index), |ui| {
                        let size = match section.level {
                            1 => 25.0,
                            2 => 21.0,
                            3 => 18.0,
                            _ => 16.0,
                        };
                        let title = egui::RichText::new(&section.title).size(size).strong();
                        let response = ui.add(egui::Label::new(title).selectable(false));
                        if pending == Some(section.anchor.as_str()) {
                            ui.scroll_to_rect(response.rect, Some(egui::Align::Min));
                        }
                        render_markdown_body(
                            ui,
                            &section.body,
                            page.document,
                            language,
                            &mut linked_target,
                        );
                        ui.add_space(14.0);
                    });
                }
            });
        });
    linked_target
}

// {
//   責務: [build_pages: 指定言語の全help文書をparseしてHelpPage一覧を作る。]
//   引数: [language: 本文を選ぶ表示言語。]
//   戻り値: [Vec<HelpPage>: HelpDocument::ALL順のpage一覧。]
// }
fn build_pages(language: Language) -> Vec<HelpPage> {
    HelpDocument::ALL
        .into_iter()
        .map(|document| HelpPage::new(document, language))
        .collect()
}

// {
//   責務: [parse_sections: Markdown sourceから見出し単位のHelpSection一覧を生成する。]
//   処理: [fenced code block外のexplicit anchorとheadingを認識し、本文を直前sectionへ蓄積する。重複anchorにはsuffixを付ける。]
//   引数: [source: 分割対象のMarkdown text。]
//   戻り値: [Vec<HelpSection>: 出現順の見出し・anchor・本文一覧。]
// }
fn parse_sections(source: &str) -> Vec<HelpSection> {
    let mut sections = Vec::new();
    let mut current: Option<HelpSection> = None;
    let mut pending_anchor = None;
    let mut in_code_block = false;
    let mut used_anchors = Vec::<String>::new();

    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_block = !in_code_block;
            if let Some(section) = current.as_mut() {
                section.body.push_str(line);
                section.body.push('\n');
            }
            continue;
        }
        if !in_code_block {
            if let Some(anchor) = parse_explicit_anchor(trimmed) {
                pending_anchor = Some(anchor.to_owned());
                continue;
            }
            if let Some((level, title)) = parse_heading(trimmed) {
                if let Some(section) = current.take() {
                    sections.push(section);
                }
                let mut anchor = pending_anchor.take().unwrap_or_else(|| slugify(title));
                let base = anchor.clone();
                let mut suffix = 2;
                while used_anchors.contains(&anchor) {
                    anchor = format!("{base}-{suffix}");
                    suffix += 1;
                }
                used_anchors.push(anchor.clone());
                current = Some(HelpSection {
                    anchor,
                    title: clean_inline_markup(title),
                    level,
                    body: String::new(),
                });
                continue;
            }
        }
        if let Some(section) = current.as_mut() {
            section.body.push_str(line);
            section.body.push('\n');
        }
    }
    if let Some(section) = current {
        sections.push(section);
    }
    sections
}

// {
//   責務: [parse_explicit_anchor: 対応するHTML anchor行からidを取り出す。]
//   引数: [line: trim済みのMarkdown line。]
//   戻り値: [Option<&str>: `<a id="..."`形式ならid部分、その他はNone。]
// }
fn parse_explicit_anchor(line: &str) -> Option<&str> {
    line.strip_prefix("<a id=\"")?.strip_suffix("\"></a>")
}

// {
//   責務: [parse_heading: Markdown ATX headingからlevelとtitleを解析する。]
//   処理: [先頭#の数と後続spaceを検証し、1〜6 levelのtitleをtrimして返す。]
//   引数: [line: trim済みの候補line。]
//   戻り値: [Option<(usize, &str)>: heading levelとtitle。heading形式でなければNone。]
// }
fn parse_heading(line: &str) -> Option<(usize, &str)> {
    let level = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    if level == 0 || level > 6 || line.as_bytes().get(level) != Some(&b' ') {
        return None;
    }
    Some((level, line[level + 1..].trim()))
}

// {
//   責務: [slugify: heading titleをURL風anchor textへ変換する。]
//   処理: [小文字化し、alphanumericとunderscoreを保持し、空白・hyphenの連続を単一dashへ畳む。]
//   引数: [title: anchor化するheading text。]
//   戻り値: [String: 生成したslug。]
// }
fn slugify(title: &str) -> String {
    let mut slug = String::new();
    let mut pending_dash = false;
    for character in title.trim().to_lowercase().chars() {
        if character.is_alphanumeric() || character == '_' {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            slug.push(character);
            pending_dash = false;
        } else if character.is_whitespace() || character == '-' {
            pending_dash = true;
        }
    }
    slug
}

// {
//   責務: [render_markdown_body: Markdown bodyの対応要素をegui widgetへ変換する。]
//   処理: [code fence・空行・table line・list・quote・inline textを識別し、code blockとinline rendererへ委譲する。]
//   引数: [ui: 描画先。 body: sectionのMarkdown本文。 current_document: relative linkの基準文書。 language: link解決に使う表示言語。 linked_target: 選択されたhelp linkの出力先。]
//   戻り値: [(): bodyを描画し、選択linkがあればtargetを記録する。]
// }
fn render_markdown_body(
    ui: &mut egui::Ui,
    body: &str,
    current_document: HelpDocument,
    language: Language,
    linked_target: &mut Option<HelpTarget>,
) {
    let mut in_code_block = false;
    let mut code = String::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_code_block {
                render_code_block(ui, &code);
                code.clear();
            }
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        if trimmed.is_empty() {
            ui.add_space(5.0);
        } else if trimmed.starts_with("| ") || trimmed.starts_with("|---") {
            if !trimmed.contains("---") || !trimmed.chars().all(|ch| "| :-".contains(ch)) {
                ui.label(egui::RichText::new(trimmed).monospace());
            }
        } else if let Some(item) = trimmed.strip_prefix("- ") {
            ui.horizontal_wrapped(|ui| {
                ui.label("•");
                render_inline(ui, item, current_document, language, linked_target);
            });
        } else if let Some(quote) = trimmed.strip_prefix("> ") {
            ui.horizontal_wrapped(|ui| {
                ui.weak("│");
                render_inline(ui, quote, current_document, language, linked_target);
            });
        } else {
            render_inline(ui, trimmed, current_document, language, linked_target);
        }
    }
    if in_code_block {
        render_code_block(ui, &code);
    }
}

// {
//   責務: [render_code_block: code textを横scroll可能なmonospace groupとして描画する。]
//   引数: [ui: 描画先。 code: 表示するfenced code本文。]
//   戻り値: [(): code block widgetを描画する。]
// }
fn render_code_block(ui: &mut egui::Ui, code: &str) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.label(egui::RichText::new(code).monospace());
        });
    });
}

// {
//   責務: [render_inline: inline textのMarkdown link表記を解析してlabelと通常textを描画する。]
//   処理: [link label・destinationを分割し、help文書linkをclick可能にして遷移targetを記録する。]
//   引数: [ui: 描画先。 text: inline Markdown text。 current_document: relative linkの基準文書。 language: link解決に使う表示言語。 linked_target: clickされた遷移先。]
//   戻り値: [(): linkと通常textを描画する。]
// }
fn render_inline(
    ui: &mut egui::Ui,
    text: &str,
    current_document: HelpDocument,
    language: Language,
    linked_target: &mut Option<HelpTarget>,
) {
    ui.horizontal_wrapped(|ui| {
        let mut remaining = text;
        loop {
            let Some(open) = remaining.find('[') else {
                ui.label(clean_inline_markup(remaining));
                break;
            };
            let after_open = &remaining[open + 1..];
            let Some(label_end) = after_open.find("](") else {
                ui.label(clean_inline_markup(remaining));
                break;
            };
            let destination_start = open + 1 + label_end + 2;
            let Some(destination_end_relative) = remaining[destination_start..].find(')') else {
                ui.label(clean_inline_markup(remaining));
                break;
            };
            let destination_end = destination_start + destination_end_relative;
            let label = &after_open[..label_end];
            let destination = &remaining[destination_start..destination_end];
            if open > 0 {
                ui.label(clean_inline_markup(&remaining[..open]));
            }
            if is_help_document_link(destination) {
                if ui.link(clean_inline_markup(label)).clicked() {
                    *linked_target = resolve_link(current_document, language, destination);
                }
            } else {
                ui.label(clean_inline_markup(label));
            }
            remaining = &remaining[destination_end + 1..];
            if remaining.is_empty() {
                break;
            }
        }
    });
}

// {
//   責務: [is_help_document_link: destinationのpathがviewer内help文書名として認識されるかを判定する。]
//   処理: [fragmentを除いたpathを空pathまたはHelpDocumentのfile name一覧と照合する。]
//   引数: [destination: Markdown linkのdestination。]
//   戻り値: [bool: 空pathまたは既知のhelp文書file名ならtrue。fragmentの有効性は検証しない。]
// }
fn is_help_document_link(destination: &str) -> bool {
    let path = destination
        .split_once('#')
        .map_or(destination, |(path, _)| path);
    path.is_empty()
        || HelpDocument::ALL
            .into_iter()
            .any(|document| document.file_name().eq_ignore_ascii_case(path))
}

// {
//   責務: [resolve_link: current document相対のMarkdown destinationをHelpTargetへ解決する。]
//   処理: [pathから文書を選び、fragmentまたは先頭sectionを既存anchorへ照合する。]
//   引数: [current_document: 空pathを解決する基準文書。 language: anchor照合に使う言語のpage。 destination: 文書pathと任意fragment。]
//   戻り値: [Option<HelpTarget>: 有効な文書・anchorのtarget。文書またはanchorが不明ならNone。]
// }
fn resolve_link(
    current_document: HelpDocument,
    language: Language,
    destination: &str,
) -> Option<HelpTarget> {
    let (path, requested_anchor) = destination
        .split_once('#')
        .map_or((destination, ""), |(path, anchor)| (path, anchor));
    let document = if path.is_empty() {
        current_document
    } else {
        HelpDocument::ALL
            .into_iter()
            .find(|document| document.file_name().eq_ignore_ascii_case(path))?
    };
    let page = HelpPage::new(document, language);
    let anchor = if requested_anchor.is_empty() {
        page.first_anchor()
    } else {
        page.anchor_for(requested_anchor)?
    };
    Some(HelpTarget::new(document, anchor))
}

// {
//   責務: [clean_inline_markup: 表示時に対応していないinline bold・code delimiterを除去する。]
//   引数: [text: 整形対象text。]
//   戻り値: [String: `**`とbacktickを取り除いた表示text。]
// }
fn clean_inline_markup(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    // {
    //   責務: [first_title: viewerが保持するReference先頭見出しを返す。]
    //   引数: [viewer: 参照するviewer。]
    //   戻り値: [String: 先頭sectionのtitle。]
    // }
    fn first_title(viewer: &HelpViewer) -> String {
        viewer.page(HelpDocument::Reference).sections[0]
            .title
            .clone()
    }

    #[test]
    fn japanese_pages_use_japanese_headings() {
        let viewer = HelpViewer::default();
        assert!(
            viewer.page(HelpDocument::Tutorial).sections[0]
                .title
                .contains("チュートリアル")
        );
    }

    #[test]
    fn english_pages_use_english_headings() {
        let pages = build_pages(Language::En);
        let tutorial = pages
            .iter()
            .find(|page| page.document == HelpDocument::Tutorial)
            .expect("tutorial page");
        assert_eq!(tutorial.sections[0].title, "Rowly DSL Tutorial");
    }

    #[test]
    fn switching_language_rebuilds_pages_and_keeps_document() {
        let mut viewer = HelpViewer::default();
        let japanese_title = first_title(&viewer);
        viewer.open(HelpTarget::new(HelpDocument::Bindings, ""));
        viewer.set_language(Language::De);
        assert_eq!(viewer.pages_language, Language::De);
        assert_eq!(viewer.active_document, HelpDocument::Bindings);
        assert_ne!(first_title(&viewer), japanese_title);
        let page = viewer.page(HelpDocument::Bindings);
        assert!(page.anchor_for(&viewer.selected_anchor).is_some());
    }

    #[test]
    fn english_link_targets_resolve() {
        for page in build_pages(Language::En) {
            for section in &page.sections {
                for line in section.body.lines() {
                    for part in line.split("](").skip(1) {
                        let Some((destination, _)) = part.split_once(')') else {
                            continue;
                        };
                        if is_help_document_link(destination) {
                            assert!(
                                resolve_link(page.document, Language::En, destination).is_some(),
                                "unresolved link: {destination}"
                            );
                        }
                    }
                }
            }
        }
    }
}
