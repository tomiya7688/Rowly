//! View用の列レイアウト操作(#263)のCommand定義。適用範囲はViewerのWorkspace focus。

use super::{CommandDefinition, CommandFocus, CommandMode, CommandScope, CoreCommand};

// {
//   "責務": { "LayoutCommand": "列レイアウトのGUI操作を識別する" },
//   "フィールド": {
//     "Hide": "対象列を非表示", "Show": "列の表示の一覧", "ShowAll": "全列を表示",
//     "MoveLeft": "対象列を左へ", "MoveRight": "対象列を右へ", "Width": "列幅の指定",
//     "FreezeRows": "固定行数の指定", "FreezeColumns": "固定列数の指定",
//     "Reset": "レイアウトを既定に戻す", "Undo": "直前のレイアウト操作を戻す"
//   }
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutCommand {
    Hide,
    Show,
    ShowAll,
    MoveLeft,
    MoveRight,
    Width,
    FreezeRows,
    FreezeColumns,
    Reset,
    Undo,
}

impl LayoutCommand {
    /// メニューに並べる順の全操作。
    pub const ALL: [Self; 10] = [
        Self::Hide,
        Self::Show,
        Self::ShowAll,
        Self::MoveLeft,
        Self::MoveRight,
        Self::Width,
        Self::FreezeRows,
        Self::FreezeColumns,
        Self::Reset,
        Self::Undo,
    ];

    // {
    //   "責務": { "id": "操作のstable IDを返す" },
    //   "処理": ["variantを固定文字列へ対応付ける"],
    //   "引数": { "self": "対象操作" },
    //   "戻り値": { "id": "stable command ID" }
    // }
    pub const fn id(self) -> &'static str {
        match self {
            Self::Hide => "view.column.hide",
            Self::Show => "view.column.show",
            Self::ShowAll => "view.column.show_all",
            Self::MoveLeft => "view.column.move_left",
            Self::MoveRight => "view.column.move_right",
            Self::Width => "view.column.width.set",
            Self::FreezeRows => "view.freeze.rows.set",
            Self::FreezeColumns => "view.freeze.columns.set",
            Self::Reset => "view.layout.reset",
            Self::Undo => "view.layout.undo",
        }
    }

    // {
    //   "責務": { "text_keys": "表示名・説明・分類の翻訳キーを返す" },
    //   "処理": ["variantごとのキーを選ぶ"],
    //   "引数": { "self": "対象操作" },
    //   "戻り値": ["表示名キー", "説明キー", "分類キー"]
    // }
    pub(super) const fn text_keys(self) -> (&'static str, &'static str, &'static str) {
        let (name, description) = match self {
            Self::Hide => (
                "command.column_hide.name",
                "command.column_hide.description",
            ),
            Self::Show => (
                "command.column_show.name",
                "command.column_show.description",
            ),
            Self::ShowAll => (
                "command.column_show_all.name",
                "command.column_show_all.description",
            ),
            Self::MoveLeft => (
                "command.column_move_left.name",
                "command.column_move_left.description",
            ),
            Self::MoveRight => (
                "command.column_move_right.name",
                "command.column_move_right.description",
            ),
            Self::Width => (
                "command.column_width.name",
                "command.column_width.description",
            ),
            Self::FreezeRows => (
                "command.freeze_rows.name",
                "command.freeze_rows.description",
            ),
            Self::FreezeColumns => (
                "command.freeze_columns.name",
                "command.freeze_columns.description",
            ),
            Self::Reset => (
                "command.layout_reset.name",
                "command.layout_reset.description",
            ),
            Self::Undo => (
                "command.layout_undo.name",
                "command.layout_undo.description",
            ),
        };
        (name, description, "command.category.view")
    }
}

// {
//   "責務": { "layout_command_definitions": "列レイアウト操作のRegistry定義を作る" },
//   "処理": ["ViewerのWorkspace focusに限るscopeとAlt経路V→L→keyを設定する"],
//   "引数": {},
//   "戻り値": { "definitions": "全LayoutCommandの定義。専用shortcutは持たない" }
// }
pub fn layout_command_definitions() -> Vec<CommandDefinition<CoreCommand>> {
    LayoutCommand::ALL
        .into_iter()
        .map(|command| {
            let (name, description, keytips_path): (_, _, &'static [&'static str]) = match command {
                LayoutCommand::Hide => {
                    ("列を非表示", "選んだ列を非表示にします。", &["V", "L", "H"])
                }
                LayoutCommand::Show => (
                    "列の表示",
                    "非表示の列を選んで表示します。",
                    &["V", "L", "S"],
                ),
                LayoutCommand::ShowAll => (
                    "全ての列を表示",
                    "非表示の列を全て表示します。",
                    &["V", "L", "A"],
                ),
                LayoutCommand::MoveLeft => (
                    "列を左へ移動",
                    "選んだ列を左へ移動します。",
                    &["V", "L", "B"],
                ),
                LayoutCommand::MoveRight => (
                    "列を右へ移動",
                    "選んだ列を右へ移動します。",
                    &["V", "L", "F"],
                ),
                LayoutCommand::Width => {
                    ("列幅の指定", "選んだ列の幅を指定します。", &["V", "L", "W"])
                }
                LayoutCommand::FreezeRows => (
                    "固定する行数",
                    "上端に固定するデータ行数を指定します。",
                    &["V", "L", "R"],
                ),
                LayoutCommand::FreezeColumns => (
                    "固定する列数",
                    "左端に固定する列数を指定します。",
                    &["V", "L", "C"],
                ),
                LayoutCommand::Reset => (
                    "レイアウトをリセット",
                    "列の表示・順序・幅・固定を既定に戻します。",
                    &["V", "L", "X"],
                ),
                LayoutCommand::Undo => (
                    "レイアウトを元に戻す",
                    "直前のレイアウト操作を取り消します。",
                    &["V", "L", "Z"],
                ),
            };
            CommandDefinition {
                id: command.id(),
                name,
                description,
                category: "表示",
                scope: CommandScope {
                    modes: &[CommandMode::Viewer],
                    focuses: &[CommandFocus::Workspace],
                },
                enabled: |context| context.has_document,
                shortcuts: vec![],
                keytips_path,
                action: CoreCommand::Layout(command),
            }
        })
        .collect()
}
