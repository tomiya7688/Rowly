use eframe::egui;

use super::{HelpDocument, HelpPage, HelpTarget, Language};

// {
//   責務: [render_markdown_body: Markdown bodyの対応要素をegui widgetへ変換する。]
//   処理: [code fence・空行・table line・list・quote・inline textを識別し、code blockとinline rendererへ委譲する。]
//   引数: [ui: 描画先。 body: sectionのMarkdown本文。 current_document: relative linkの基準文書。 language: link解決に使う表示言語。 linked_target: 選択されたhelp linkの出力先。]
//   戻り値: [(): bodyを描画し、選択linkがあればtargetを記録する。]
// }
pub(super) fn render_markdown_body(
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
pub(super) fn render_code_block(ui: &mut egui::Ui, code: &str) {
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
pub(super) fn render_inline(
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
pub(super) fn is_help_document_link(destination: &str) -> bool {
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
pub(super) fn resolve_link(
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
pub(super) fn clean_inline_markup(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}
