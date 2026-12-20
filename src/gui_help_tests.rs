use super::markdown::{is_help_document_link, resolve_link};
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
