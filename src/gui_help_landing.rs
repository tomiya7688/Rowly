use eframe::egui;

use super::shortcuts;
use super::{
    HelpDocument, HelpPage, HelpSection, HelpTarget, Language, markdown::render_markdown_body, tr,
};

// {
//   責務: [READING_WIDTH: 本文・一覧の最大幅（約72文字相当）をpxで定める。]
// }
pub(super) const READING_WIDTH: f32 = 640.0;

// {
//   責務: [SEARCH_RESULT_LIMIT: 検索結果として一度に並べる見出しの最大件数を定める。]
// }
pub(super) const SEARCH_RESULT_LIMIT: usize = 50;

// {
//   責務: [COMMON_TASKS: 「よくある作業」の6件を、作業名の翻訳キー・文書・移動先anchor（先頭が遷移先）で定義する。]
//   補足: [anchorが空文字の場合は文書の先頭見出しへ移動する。]
// }
pub(super) const COMMON_TASKS: [(&str, HelpDocument, &[&str]); 6] = [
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
//   責務: [HelpAction: 本文領域の操作がviewerへ要求する状態変更を表す。]
//   選択肢: [Open: 文書の見出しへ移動。 Shortcuts: ショートカット一覧を開く。]
// }
pub(super) enum HelpAction {
    Open(HelpTarget),
    Shortcuts,
}

// {
//   責務: [SearchHit: 検索に一致した見出し1件の文書・anchor・表示名を保持する。]
//   フィールド: [document: 文書種別。 anchor: 見出しanchor。 title: 見出し名。]
// }
pub(super) struct SearchHit {
    document: HelpDocument,
    anchor: String,
    title: String,
}

// {
//   責務: [section_matches: 見出し名・anchor・本文のいずれかが検索語を含むか判定する。]
//   引数: [section: 判定対象。 query_lower: 小文字化済みの検索語。空なら常に一致。]
//   戻り値: [bool: 一致すればtrue。]
// }
pub(super) fn section_matches(section: &HelpSection, query_lower: &str) -> bool {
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
pub(super) fn search_hits(pages: &[HelpPage], query: &str) -> Vec<SearchHit> {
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
pub(super) fn with_reading_width(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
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
pub(super) fn render_shortcuts_view(ui: &mut egui::Ui, language: Language, query: &str) {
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
pub(super) fn render_landing(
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
pub(super) fn render_task_row(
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
pub(super) fn render_search_results(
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
pub(super) fn render_document_view(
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
//   責務: [render_topic_nav: 左列へ、上から「ショートカット一覧」「よくある作業」、下端へDSL項目と戻るボタンを描画する。]
//   処理: [下端の固定パネルにDSL項目（選ぶと文書の先頭へ移動）と戻るボタンを置き、残りの領域に一覧（ショートカット一覧・見出し・COMMON_TASKSの作業名6件）をscroll領域として上から並べる。作業名のクリックで先頭の移動先を返す。]
//   引数: [ui: 描画先。 pages: 解析済み文書。 language: 表示言語。 view: 現在の表示種別（ショートカット一覧の強調に使う）。]
//   戻り値: [(Option<HelpAction>, bool): 選ばれた操作（文書見出しへの移動・文書を開く・ショートカット一覧を開く）と、ワークシートへ戻るが押されたらtrue。]
// }
pub(super) fn render_topic_nav(
    ui: &mut egui::Ui,
    pages: &[HelpPage],
    language: Language,
    view: super::HelpView,
) -> (Option<HelpAction>, bool) {
    let mut action = None;
    let mut back_requested = false;
    // 下端パネルを先に確保し、残りの高さを一覧のscroll領域へ渡す。
    egui::TopBottomPanel::bottom("help_topic_footer")
        .resizable(false)
        .show_inside(ui, |ui| {
            ui.separator();
            for document in [HelpDocument::StandardLibrary, HelpDocument::Bindings] {
                if ui
                    .selectable_label(false, document.title(language))
                    .clicked()
                {
                    action = Some(HelpAction::Open(HelpTarget::new(document, "")));
                }
            }
            if ui.button(tr(language, "help.back_to_worksheet")).clicked() {
                back_requested = true;
            }
        });
    egui::ScrollArea::vertical()
        .id_salt("help_topic_list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let selected = view == super::HelpView::Shortcuts;
            if ui
                .selectable_label(selected, tr(language, "help.doc.shortcuts"))
                .clicked()
            {
                action = Some(HelpAction::Shortcuts);
            }
            ui.separator();
            ui.strong(tr(language, "help.tasks.title"));
            for (key, document, anchors) in COMMON_TASKS {
                if pages.iter().all(|page| page.document != document) {
                    continue;
                }
                if ui.selectable_label(false, tr(language, key)).clicked() {
                    let anchor = anchors.first().copied().unwrap_or("");
                    action = Some(HelpAction::Open(HelpTarget::new(document, anchor)));
                }
            }
        });
    (action, back_requested)
}
