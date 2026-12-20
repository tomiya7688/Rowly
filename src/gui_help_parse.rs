use super::markdown::clean_inline_markup;
use super::{HelpDocument, HelpPage, HelpSection, Language};

// {
//   責務: [build_pages: 指定言語の全help文書をparseしてHelpPage一覧を作る。]
//   引数: [language: 本文を選ぶ表示言語。]
//   戻り値: [Vec<HelpPage>: HelpDocument::ALL順のpage一覧。]
// }
pub(super) fn build_pages(language: Language) -> Vec<HelpPage> {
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
pub(super) fn parse_sections(source: &str) -> Vec<HelpSection> {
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
pub(super) fn parse_explicit_anchor(line: &str) -> Option<&str> {
    line.strip_prefix("<a id=\"")?.strip_suffix("\"></a>")
}

// {
//   責務: [parse_heading: Markdown ATX headingからlevelとtitleを解析する。]
//   処理: [先頭#の数と後続spaceを検証し、1〜6 levelのtitleをtrimして返す。]
//   引数: [line: trim済みの候補line。]
//   戻り値: [Option<(usize, &str)>: heading levelとtitle。heading形式でなければNone。]
// }
pub(super) fn parse_heading(line: &str) -> Option<(usize, &str)> {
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
pub(super) fn slugify(title: &str) -> String {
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
