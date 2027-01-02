use eframe::egui::{Key, KeyboardShortcut, Modifiers};

use crate::gui::{Language, tr};

use super::{
    CommandDefinition, CommandFocus, CommandMode, CommandScope, LayoutCommand,
    layout_command_definitions,
};

// {
//   責務: [CoreCommand: Registryの最初のadapter接続対象となる既存GUI操作を識別する。],
//   フィールド: [NewCsv: 保存先未割当のCSVを作る, Open: path欄のCSVを開く, Save: CSVを保存, SaveAs: 保存先を付け替えて保存, SaveCopy: コピーだけを保存, Undo/Redo: CSV編集履歴の移動, History: 操作履歴パネルの開閉, PasteFormat: 形式を選んで貼り付ける, WrapAll: 全列の折り返し表示を切り替える, NewProject: 新しいProjectを作る, SearchOpen/SearchNext/SearchPrevious: 検索パネルと結果の移動, ReplaceOpen/ReplaceOne/ReplaceAll: 置換行・1件置換・一括置換のpreview, ApplyViewOrder/TrimText/ChangeCase/SplitColumn/CombineColumns/RemoveDuplicates: previewを経由するデータ整形。]
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreCommand {
    NewCsv,
    Open,
    Save,
    SaveAs,
    SaveCopy,
    Undo,
    Redo,
    History,
    PasteFormat,
    WrapAll,
    NewProject,
    SearchOpen,
    SearchNext,
    SearchPrevious,
    ReplaceOpen,
    ReplaceOne,
    ReplaceAll,
    ApplyViewOrder,
    TrimText,
    ChangeCase,
    SplitColumn,
    CombineColumns,
    RemoveDuplicates,
    Layout(LayoutCommand),
}

impl CoreCommand {
    // {
    //   責務: [id: 基本GUI操作のstable IDを返す。],
    //   処理: [操作variantを固定文字列へ対応付ける。],
    //   引数: [self: 対象操作。],
    //   戻り値: [&'static str: 外部入口が共通に利用するID。]
    // }
    pub const fn id(self) -> &'static str {
        match self {
            Self::NewCsv => "file.new_csv",
            Self::Open => "file.open",
            Self::Save => "file.save",
            Self::SaveAs => "file.save_as",
            Self::SaveCopy => "file.save_copy",
            Self::Undo => "edit.undo",
            Self::Redo => "edit.redo",
            Self::History => "edit.history",
            Self::PasteFormat => "edit.paste_format",
            Self::WrapAll => "view.wrap_all",
            Self::NewProject => "project.new",
            Self::SearchOpen => "search.open",
            Self::SearchNext => "search.next",
            Self::SearchPrevious => "search.previous",
            Self::ReplaceOpen => "replace.open",
            Self::ReplaceOne => "replace.one",
            Self::ReplaceAll => "replace.all",
            Self::ApplyViewOrder => "data.order.apply_view",
            Self::TrimText => "data.text.trim",
            Self::ChangeCase => "data.text.case",
            Self::SplitColumn => "data.column.split",
            Self::CombineColumns => "data.column.combine",
            Self::RemoveDuplicates => "data.rows.remove_duplicates",
            Self::Layout(command) => command.id(),
        }
    }
}

// {
//   責務: [core_command_definitions: NewCsv/Open/Save/SaveAs/SaveCopy/Undo/Redo/History/PasteFormat/WrapAll/NewProject/検索・置換/データ整形6操作と列レイアウト操作の共通metadataを作る。],
//   処理: [scope・動的enabled条件・shortcut・Alt階層を各操作へ設定する。],
//   引数: [],
//   戻り値: [Vec<CommandDefinition<CoreCommand>>: Registryへ登録する全定義。],
//   補足: [実GUIへ接続する前の契約。text widgetのUndo/RedoはCSV履歴へ渡さない。]
// }
pub fn core_command_definitions() -> Vec<CommandDefinition<CoreCommand>> {
    let file_scope = CommandScope {
        modes: CommandScope::ALL.modes,
        focuses: &[CommandFocus::Workspace, CommandFocus::TextInput],
    };
    let history_scope = CommandScope {
        modes: &[CommandMode::TableEditor, CommandMode::Viewer],
        focuses: &[CommandFocus::Workspace],
    };
    let mut definitions = vec![
        CommandDefinition {
            id: CoreCommand::Open.id(),
            name: "CSVを開く",
            description: "path欄に指定したCSVを開きます。",
            category: "ファイル",
            scope: file_scope,
            enabled: |_| true,
            shortcuts: vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::O)],
            keytips_path: &["F", "O"],
            action: CoreCommand::Open,
        },
        CommandDefinition {
            id: CoreCommand::Save.id(),
            name: "CSVを保存",
            description: "開いているCSVを保存します。未適用のCSV text変更がある場合は無効です。",
            category: "ファイル",
            scope: file_scope,
            enabled: |context| context.has_document && !context.has_unapplied_csv_text,
            shortcuts: vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::S)],
            keytips_path: &["F", "S"],
            action: CoreCommand::Save,
        },
        CommandDefinition {
            id: CoreCommand::Undo.id(),
            name: "CSV編集を元に戻す",
            description: "CSVに対する直前の編集を取り消します。",
            category: "編集",
            scope: history_scope,
            enabled: |context| context.has_document && context.can_undo,
            shortcuts: vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::Z)],
            keytips_path: &["E", "U"],
            action: CoreCommand::Undo,
        },
        CommandDefinition {
            id: CoreCommand::Redo.id(),
            name: "CSV編集をやり直す",
            description: "取り消したCSV編集を再適用します。",
            category: "編集",
            scope: history_scope,
            enabled: |context| context.has_document && context.can_redo,
            shortcuts: vec![
                KeyboardShortcut::new(Modifiers::COMMAND, Key::Y),
                KeyboardShortcut::new(
                    Modifiers {
                        shift: true,
                        ..Modifiers::COMMAND
                    },
                    Key::Z,
                ),
            ],
            keytips_path: &["E", "R"],
            action: CoreCommand::Redo,
        },
        CommandDefinition {
            id: CoreCommand::History.id(),
            name: "操作履歴を開く",
            description: "操作履歴の一覧を開き、選んだ時点まで既存のUndoで戻します。",
            category: "編集",
            scope: history_scope,
            enabled: |context| context.has_document,
            shortcuts: vec![],
            keytips_path: &["E", "H"],
            action: CoreCommand::History,
        },
        CommandDefinition {
            id: CoreCommand::PasteFormat.id(),
            name: "形式を選んで貼り付け",
            description: "貼り付ける形式（生の値・表示どおり）を選び、書き込む件数を確認してから貼り付けます。",
            category: "編集",
            scope: history_scope,
            enabled: |context| context.has_document && !context.has_unapplied_csv_text,
            shortcuts: vec![KeyboardShortcut::new(
                Modifiers {
                    shift: true,
                    ..Modifiers::COMMAND
                },
                Key::V,
            )],
            keytips_path: &["E", "P"],
            action: CoreCommand::PasteFormat,
        },
        CommandDefinition {
            id: CoreCommand::WrapAll.id(),
            name: "全列を折り返す",
            description: "全列の折り返し表示を切り替えます。",
            category: "表示",
            scope: history_scope,
            enabled: |context| context.has_document,
            shortcuts: vec![],
            keytips_path: &["V", "W"],
            action: CoreCommand::WrapAll,
        },
        CommandDefinition {
            id: CoreCommand::NewCsv.id(),
            name: "新しいCSVを作る",
            description: "行数と列数を指定して、保存先が未定のCSVを作ります。",
            category: "ファイル",
            scope: file_scope,
            enabled: |_| true,
            shortcuts: vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::N)],
            keytips_path: &["F", "N"],
            action: CoreCommand::NewCsv,
        },
        CommandDefinition {
            id: CoreCommand::SaveAs.id(),
            name: "名前を付けて保存",
            description: "選んだpathへ保存し、以後の保存先にします。",
            category: "ファイル",
            scope: file_scope,
            enabled: |context| context.has_document && !context.has_unapplied_csv_text,
            shortcuts: vec![KeyboardShortcut::new(
                Modifiers {
                    shift: true,
                    ..Modifiers::COMMAND
                },
                Key::S,
            )],
            keytips_path: &["F", "A"],
            action: CoreCommand::SaveAs,
        },
        CommandDefinition {
            id: CoreCommand::SaveCopy.id(),
            name: "コピーを保存",
            description: "コピーだけを保存します。現在の保存先は変わりません。",
            category: "ファイル",
            scope: file_scope,
            enabled: |context| context.has_document && !context.has_unapplied_csv_text,
            shortcuts: vec![],
            keytips_path: &["F", "C"],
            action: CoreCommand::SaveCopy,
        },
        CommandDefinition {
            id: CoreCommand::NewProject.id(),
            name: "新しいProjectを作る",
            description: "置き先と名前を指定して、新しいProject folderを作ります。",
            category: "ファイル",
            scope: file_scope,
            enabled: |_| true,
            shortcuts: vec![KeyboardShortcut::new(
                Modifiers {
                    shift: true,
                    ..Modifiers::COMMAND
                },
                Key::N,
            )],
            keytips_path: &["F", "P"],
            action: CoreCommand::NewProject,
        },
    ];
    definitions.extend(search_command_definitions());
    definitions.extend(data_command_definitions());
    definitions.extend(layout_command_definitions());
    definitions
}

// {
//   "責務": { "data_command_definitions": "編集→データ整形の6操作のmetadataを作る" },
//   "処理": ["Table Editorの通常focusだけを許し、CSVがあり未適用textが無い場合に有効にする", "Alt経路をE, Dの下へ割り当てる"],
//   "引数": {},
//   "戻り値": { "definitions": "6定義" }
// }
fn data_command_definitions() -> Vec<CommandDefinition<CoreCommand>> {
    let scope = CommandScope {
        modes: &[CommandMode::TableEditor],
        focuses: &[CommandFocus::Workspace],
    };
    let entries: [(CoreCommand, &str, &str, &'static [&'static str]); 6] = [
        (
            CoreCommand::ApplyViewOrder,
            "現在の並べ順をCSVに反映",
            "画面の並べ替えの順にCSVの行を書き換えます。",
            &["E", "D", "O"],
        ),
        (
            CoreCommand::TrimText,
            "空白を除去",
            "選んだ列や範囲の前後の空白を除きます。",
            &["E", "D", "T"],
        ),
        (
            CoreCommand::ChangeCase,
            "大文字・小文字を変換",
            "選んだ列や範囲の大文字・小文字を変換します。",
            &["E", "D", "C"],
        ),
        (
            CoreCommand::SplitColumn,
            "列を分割",
            "区切り文字で1列を複数の列へ分けます。",
            &["E", "D", "S"],
        ),
        (
            CoreCommand::CombineColumns,
            "列を結合",
            "複数の列を区切り文字でつないで1列にします。",
            &["E", "D", "J"],
        ),
        (
            CoreCommand::RemoveDuplicates,
            "重複行を削除",
            "指定した列の値が同じ行を削除します。",
            &["E", "D", "D"],
        ),
    ];
    entries
        .into_iter()
        .map(
            |(action, name, description, keytips_path)| CommandDefinition {
                id: action.id(),
                name,
                description,
                category: "編集",
                scope,
                enabled: |context| context.has_document && !context.has_unapplied_csv_text,
                shortcuts: vec![],
                keytips_path,
                action,
            },
        )
        .collect()
}

// {
//   責務: [search_command_definitions: 検索・置換の6操作の共通metadataを作る。],
//   処理: [検索はTable EditorとViewer、置換はTable Editorだけに限り、shortcutとAlt経路を設定する。],
//   引数: [],
//   戻り値: [Vec<CommandDefinition<CoreCommand>>: 6定義。],
//   補足: [macOSの置換shortcutはCmd+Option+Fに割り当てる。Windows・LinuxはCtrl+Hのまま。]
// }
fn search_command_definitions() -> Vec<CommandDefinition<CoreCommand>> {
    let focuses: &[CommandFocus] = &[CommandFocus::Workspace, CommandFocus::TextInput];
    let search_scope = CommandScope {
        modes: &[CommandMode::TableEditor, CommandMode::Viewer],
        focuses,
    };
    let replace_scope = CommandScope {
        modes: &[CommandMode::TableEditor],
        focuses,
    };
    let definition = |command: CoreCommand, name, description, shortcuts, keytips_path| {
        let replace = matches!(
            command,
            CoreCommand::ReplaceOpen | CoreCommand::ReplaceOne | CoreCommand::ReplaceAll
        );
        CommandDefinition {
            id: command.id(),
            name,
            description,
            category: "編集",
            scope: if replace { replace_scope } else { search_scope },
            enabled: if replace {
                |context| context.has_document && !context.has_unapplied_csv_text
            } else {
                |context| context.has_document
            },
            shortcuts,
            keytips_path,
            action: command,
        }
    };
    let replace_shortcuts = if cfg!(target_os = "macos") {
        vec![KeyboardShortcut::new(
            Modifiers::COMMAND | Modifiers::ALT,
            Key::F,
        )]
    } else {
        vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::H)]
    };
    vec![
        definition(
            CoreCommand::SearchOpen,
            "検索",
            "表の直上に検索パネルを開きます。",
            vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::F)],
            &["E", "F"],
        ),
        definition(
            CoreCommand::SearchNext,
            "次を検索",
            "次の検索結果へ移動します。",
            vec![KeyboardShortcut::new(Modifiers::NONE, Key::F3)],
            &["E", "N"],
        ),
        definition(
            CoreCommand::SearchPrevious,
            "前を検索",
            "前の検索結果へ移動します。",
            vec![KeyboardShortcut::new(Modifiers::SHIFT, Key::F3)],
            &["E", "B"],
        ),
        definition(
            CoreCommand::ReplaceOpen,
            "置換",
            "表の直上に検索と置換のパネルを開きます。",
            replace_shortcuts,
            &["E", "C"],
        ),
        definition(
            CoreCommand::ReplaceOne,
            "1件を置換",
            "現在の検索結果のcellを置換して次へ進みます。",
            vec![],
            &["E", "O"],
        ),
        definition(
            CoreCommand::ReplaceAll,
            "すべて置換",
            "件数と差分を確認してから、まとめて置換します。",
            vec![],
            &["E", "A"],
        ),
    ]
}

// {
//   責務: [CoreCommandText: 基本GUI操作の翻訳済み表示名・説明・分類を束ねる。],
//   フィールド: [name: 表示名。 description: 説明。 category: 分類名。],
//   補足: [表示専用。識別と照合にはCoreCommand::idを使う。]
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreCommandText {
    pub name: String,
    pub description: String,
    pub category: String,
}

// {
//   責務: [core_command_text: 基本GUI操作の表示名・説明・分類を現在言語で取り出す。],
//   処理: [操作ごとの翻訳キーを選び、カタログから文を引く。],
//   引数: [language: 表示言語。 command: 対象操作。],
//   戻り値: [CoreCommandText: 翻訳済みの表示用text。],
//   補足: [Registry定義のname/description/categoryは検証用の日本語既定値として残し、ID・shortcut・KeyTipsは変えない。]
// }
pub fn core_command_text(language: Language, command: CoreCommand) -> CoreCommandText {
    let (name, description, category) = match command {
        CoreCommand::NewCsv => (
            "command.new_csv.name",
            "command.new_csv.description",
            "command.category.file",
        ),
        CoreCommand::SaveAs => (
            "command.save_as.name",
            "command.save_as.description",
            "command.category.file",
        ),
        CoreCommand::SaveCopy => (
            "command.save_copy.name",
            "command.save_copy.description",
            "command.category.file",
        ),
        CoreCommand::Open => (
            "command.open.name",
            "command.open.description",
            "command.category.file",
        ),
        CoreCommand::Save => (
            "command.save.name",
            "command.save.description",
            "command.category.file",
        ),
        CoreCommand::Undo => (
            "command.undo.name",
            "command.undo.description",
            "command.category.edit",
        ),
        CoreCommand::Redo => (
            "command.redo.name",
            "command.redo.description",
            "command.category.edit",
        ),
        CoreCommand::History => (
            "command.history.name",
            "command.history.description",
            "command.category.edit",
        ),
        CoreCommand::PasteFormat => (
            "command.paste_format.name",
            "command.paste_format.description",
            "command.category.edit",
        ),
        CoreCommand::WrapAll => (
            "table.wrap.all",
            "command.wrap_all.description",
            "command.category.view",
        ),
        CoreCommand::NewProject => (
            "command.new_project.name",
            "command.new_project.description",
            "command.category.file",
        ),
        CoreCommand::SearchOpen => (
            "command.search_open.name",
            "command.search_open.description",
            "command.category.edit",
        ),
        CoreCommand::SearchNext => (
            "command.search_next.name",
            "command.search_next.description",
            "command.category.edit",
        ),
        CoreCommand::SearchPrevious => (
            "command.search_previous.name",
            "command.search_previous.description",
            "command.category.edit",
        ),
        CoreCommand::ReplaceOpen => (
            "command.replace_open.name",
            "command.replace_open.description",
            "command.category.edit",
        ),
        CoreCommand::ReplaceOne => (
            "command.replace_one.name",
            "command.replace_one.description",
            "command.category.edit",
        ),
        CoreCommand::ReplaceAll => (
            "command.replace_all.name",
            "command.replace_all.description",
            "command.category.edit",
        ),
        CoreCommand::ApplyViewOrder => (
            "command.apply_view_order.name",
            "command.apply_view_order.description",
            "command.category.edit",
        ),
        CoreCommand::TrimText => (
            "command.trim.name",
            "command.trim.description",
            "command.category.edit",
        ),
        CoreCommand::ChangeCase => (
            "command.change_case.name",
            "command.change_case.description",
            "command.category.edit",
        ),
        CoreCommand::SplitColumn => (
            "command.split_column.name",
            "command.split_column.description",
            "command.category.edit",
        ),
        CoreCommand::CombineColumns => (
            "command.combine_columns.name",
            "command.combine_columns.description",
            "command.category.edit",
        ),
        CoreCommand::RemoveDuplicates => (
            "command.remove_duplicates.name",
            "command.remove_duplicates.description",
            "command.category.edit",
        ),
        CoreCommand::Layout(command) => command.text_keys(),
    };
    CoreCommandText {
        name: tr(language, name),
        description: tr(language, description),
        category: tr(language, category),
    }
}

// {
//   責務: [format_shortcut_label: 登録済みshortcutを言語に依存しないkey表記へ整形する。],
//   処理: [修飾keyをCtrl(macOSはCmd)・Alt・Shiftの順に並べ、押下key名を'+'で連結する。],
//   引数: [shortcut: 表示対象のshortcut。],
//   戻り値: [String: 例としてCtrl+S。]
// }
fn format_shortcut_label(shortcut: &KeyboardShortcut) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if shortcut.modifiers.command || shortcut.modifiers.ctrl {
        parts.push(if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        });
    }
    if shortcut.modifiers.alt {
        parts.push("Alt");
    }
    if shortcut.modifiers.shift {
        parts.push("Shift");
    }
    parts.push(shortcut.logical_key.name());
    parts.join("+")
}

// {
//   責務: [format_key_hint: shortcutとAlt KeyTipsをmenuの右側へ出す1行の表記にする。],
//   処理: [先頭shortcutは常に出す。KeyTips経路はshow_keytipsが真の時だけ二つの空白で区切って連結する。],
//   引数: [shortcuts: 登録済みshortcut。 keytips_path: Alt階層。 show_keytips: Altキー押下中か。],
//   戻り値: [String: 例としてCtrl+S（Alt押下中はCtrl+S  Alt, F, S）。表示対象が無ければ空文字。],
//   補足: [key表記は翻訳しない。別名shortcutは先頭だけを表示する。]
// }
pub fn format_key_hint(
    shortcuts: &[KeyboardShortcut],
    keytips_path: &[&str],
    show_keytips: bool,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(shortcut) = shortcuts.first() {
        parts.push(format_shortcut_label(shortcut));
    }
    if show_keytips && !keytips_path.is_empty() {
        parts.push(format!("Alt, {}", keytips_path.join(", ")));
    }
    parts.join("  ")
}

// {
//   責務: [core_key_hint: 基本GUI操作の表示用key案内をRegistry定義から取り出す。],
//   処理: [core_command_definitions()から同じ操作を探し、format_key_hintへ渡す。],
//   引数: [command: 対象操作。 show_keytips: Altキー押下中ならAlt KeyTipsも含める。],
//   戻り値: [String: key案内。定義が無ければ空文字。]
// }
pub fn core_key_hint(command: CoreCommand, show_keytips: bool) -> String {
    core_command_definitions()
        .iter()
        .find(|definition| definition.action == command)
        .map(|definition| {
            format_key_hint(&definition.shortcuts, definition.keytips_path, show_keytips)
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod key_hint_tests {
    use super::*;

    #[test]
    fn shows_only_shortcut_without_alt() {
        let hint = core_key_hint(CoreCommand::Save, false);
        assert!(hint.ends_with('S') && !hint.contains("Alt"), "{hint}");
    }

    #[test]
    fn formats_shortcut_and_keytips_with_alt() {
        let hint = core_key_hint(CoreCommand::Save, true);
        assert!(hint.ends_with("S  Alt, F, S"), "{hint}");
    }

    #[test]
    fn command_text_follows_language() {
        let ja = core_command_text(Language::Ja, CoreCommand::Open);
        let en = core_command_text(Language::En, CoreCommand::Open);
        assert_eq!(ja.name, "CSVを開く");
        assert_ne!(ja.name, en.name);
        assert_eq!(ja.category, "ファイル");
    }

    // {
    //   責務: [replace.openのshortcutが実行環境のOSに応じた割り当てになることを確認する。],
    //   処理: [search_command_definitionsからreplace.openの定義を取り出し、cfgに応じた期待値と比較する。],
    //   引数: [],
    //   戻り値: [なし。],
    //   補足: [macOSはCmd+Option+F、それ以外はCtrl+H（Modifiers::COMMANDで表す）。]
    // }
    #[test]
    fn replace_open_shortcut_follows_os() {
        let definitions = search_command_definitions();
        let replace = definitions
            .iter()
            .find(|definition| definition.action == CoreCommand::ReplaceOpen)
            .expect("replace.open の定義が必要");
        let expected = if cfg!(target_os = "macos") {
            vec![KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::ALT,
                Key::F,
            )]
        } else {
            vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::H)]
        };
        assert_eq!(replace.shortcuts, expected);
    }

    #[test]
    fn omits_missing_shortcut() {
        assert_eq!(core_key_hint(CoreCommand::History, true), "Alt, E, H");
        assert_eq!(core_key_hint(CoreCommand::History, false), "");
        assert_eq!(format_key_hint(&[], &[], true), "");
    }
}
