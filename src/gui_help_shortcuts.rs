use eframe::egui;

use super::{Language, tr};
use crate::gui_commands::{core_command_definitions, core_command_text, format_key_hint};

// {
//   責務: [ShortcutRow: ショートカット一覧の1行（操作名・ショートカット・KeyTip）を保持する。]
//   フィールド: [name: 翻訳済みの操作名。 shortcut: 先頭ショートカットの表記。割り当てなしは空。 keytip: Alt KeyTipsの経路表記。]
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ShortcutRow {
    pub(super) name: String,
    pub(super) shortcut: String,
    pub(super) keytip: String,
}

// {
//   責務: [shortcut_rows: Command Registryの定義からショートカット一覧の行を実行時に生成する。]
//   処理: [core_command_definitionsの各定義について、翻訳済み操作名とformat_key_hintで整形した表記を行にする。手書きの一覧は持たない。]
//   引数: [language: 操作名を翻訳する表示言語。]
//   戻り値: [Vec<ShortcutRow>: 登録順の行。]
// }
pub(super) fn shortcut_rows(language: Language) -> Vec<ShortcutRow> {
    core_command_definitions()
        .iter()
        .map(|definition| ShortcutRow {
            name: core_command_text(language, definition.action).name,
            shortcut: format_key_hint(&definition.shortcuts, &[], false),
            keytip: format_key_hint(&[], definition.keytips_path, true),
        })
        .collect()
}

// {
//   責務: [filter_shortcut_rows: 検索語に一致する行だけへ絞り込む。]
//   処理: [検索語を小文字化し、操作名・ショートカット・KeyTipのいずれかに含まれる行を残す。空語なら全行を残す。]
//   引数: [rows: 絞り込み前の行。 query: 検索欄の入力。]
//   戻り値: [Vec<ShortcutRow>: 一致した行。]
// }
pub(super) fn filter_shortcut_rows(rows: Vec<ShortcutRow>, query: &str) -> Vec<ShortcutRow> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return rows;
    }
    rows.into_iter()
        .filter(|row| {
            [&row.name, &row.shortcut, &row.keytip]
                .iter()
                .any(|cell| cell.to_lowercase().contains(&query))
        })
        .collect()
}

// {
//   責務: [render_shortcut_table: ショートカット一覧を「操作名 / ショートカット / KeyTip」の表として描画する。]
//   処理: [検索語で絞り込んだ行をGridへ並べる。一致が無ければ案内文を出す。]
//   引数: [ui: 描画先。 language: 見出しの表示言語。 query: 検索欄の入力。]
//   戻り値: [(): 表を描画する。]
// }
pub(super) fn render_shortcut_table(ui: &mut egui::Ui, language: Language, query: &str) {
    let rows = filter_shortcut_rows(shortcut_rows(language), query);
    if rows.is_empty() {
        ui.weak(tr(language, "help.shortcuts.empty"));
        return;
    }
    egui::Grid::new("help_shortcut_table")
        .num_columns(3)
        .striped(true)
        .spacing([24.0, 8.0])
        .show(ui, |ui| {
            for key in [
                "help.shortcuts.col_name",
                "help.shortcuts.col_shortcut",
                "help.shortcuts.col_keytip",
            ] {
                ui.label(egui::RichText::new(tr(language, key)).strong());
            }
            ui.end_row();
            for row in rows {
                ui.label(row.name);
                ui.label(egui::RichText::new(row.shortcut).monospace());
                ui.label(egui::RichText::new(row.keytip).monospace());
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_cover_every_registered_command() {
        let rows = shortcut_rows(Language::Ja);
        assert_eq!(rows.len(), core_command_definitions().len());
        let save = rows
            .iter()
            .find(|row| row.name == "CSVを保存")
            .expect("save");
        assert!(save.shortcut.ends_with('S'));
        assert_eq!(save.keytip, "Alt, F, S");
    }

    #[test]
    fn unassigned_shortcut_is_empty() {
        let rows = shortcut_rows(Language::Ja);
        let history = rows
            .iter()
            .find(|row| row.keytip == "Alt, E, H")
            .expect("history");
        assert!(history.shortcut.is_empty());
    }

    #[test]
    fn filter_matches_name_shortcut_and_keytip() {
        let rows = shortcut_rows(Language::Ja);
        assert_eq!(filter_shortcut_rows(rows.clone(), "保存").len(), 1);
        assert!(!filter_shortcut_rows(rows.clone(), "ctrl+s").is_empty());
        assert_eq!(filter_shortcut_rows(rows.clone(), "alt, e, h").len(), 1);
        assert!(filter_shortcut_rows(rows.clone(), "zzzz").is_empty());
        assert_eq!(filter_shortcut_rows(rows.clone(), "  ").len(), rows.len());
    }
}
