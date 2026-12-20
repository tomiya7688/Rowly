use eframe::egui;

use super::{Language, tr};

#[path = "gui_help_landing.rs"]
mod landing;
#[path = "gui_help_markdown.rs"]
mod markdown;
#[path = "gui_help_parse.rs"]
mod parse;
#[path = "gui_help_shortcuts.rs"]
mod shortcuts;

use landing::{
    HelpAction, render_document_view, render_landing, render_search_results, render_shortcuts_view,
    render_topic_nav, section_matches,
};
use parse::{build_pages, parse_sections, slugify};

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
//   責務: [NAVIGATION_WIDTH: 左列（見出しツリー）の固定幅をpxで定める。]
// }
const NAVIGATION_WIDTH: f32 = 240.0;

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
    ///   責務: [open_home: ヘルプの入口画面またはショートカット一覧をそのまま開く。]
    ///   処理: [検索入力を消し、shortcutsが真ならショートカット一覧、偽なら「よくある作業」の入口画面へ切り替える。]
    ///   引数: [self: 更新対象のviewer。 shortcuts: trueでショートカット一覧、falseで入口画面。]
    ///   戻り値: [(): 表示種別を更新する。]
    /// }
    pub fn open_home(&mut self, shortcuts: bool) {
        self.query.clear();
        self.pending_scroll = None;
        self.view = if shortcuts {
            HelpView::Shortcuts
        } else {
            HelpView::Landing
        };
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
    //   処理: [文書表示では下端へ戻るボタンと関連文書（最大2件）を置き、残りに選択文書の見出しだけをツリーで出す。検索入力で一致した見出しへ絞り、選択見出しが画面内に入るようscrollする。一覧表示中は render_topic_nav に描画を任せ、ツリーは出さない。]
    //   引数: [self: viewer。 ctx: egui context。 language: 表示言語。 pending: 画面内へ移したいanchor。]
    //   戻り値: [bool: ワークシートへ戻る操作が選ばれたらtrue。]
    // }
    fn show_navigation(
        &mut self,
        ctx: &egui::Context,
        language: Language,
        pending: Option<&str>,
    ) -> bool {
        let mut close_flag = false;
        let mut requested_document = None;
        let mut requested_anchor = None;
        let mut topic_action = None;
        let (view, current_document) = (self.view, self.active_document);
        let selected_anchor = self.selected_anchor.clone();
        let sections = &self.page(current_document).sections;
        egui::SidePanel::left("help_navigation")
            .exact_width(NAVIGATION_WIDTH)
            .resizable(false)
            .show(ctx, |ui| {
                if view != HelpView::Document {
                    (topic_action, close_flag) = render_topic_nav(ui, &self.pages, language, view);
                    return;
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    if ui.button(tr(language, "help.back_to_worksheet")).clicked() {
                        close_flag = true;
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
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("help_heading_list")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for section in sections {
                                    if !section_matches(section, &self.query.to_lowercase()) {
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
        if let Some(HelpAction::Open(target)) = topic_action {
            self.open(target);
        } else if let Some(HelpAction::Shortcuts) = topic_action {
            self.view = HelpView::Shortcuts;
        }
        if let Some(document) = requested_document {
            self.open(HelpTarget::new(document, ""));
        } else if let Some(anchor) = requested_anchor {
            self.open(HelpTarget::new(current_document, anchor));
        }
        close_flag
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

#[cfg(test)]
#[path = "gui_help_tests.rs"]
mod tests;
