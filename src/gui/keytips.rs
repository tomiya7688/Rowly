//! Alt KeyTipsの入力解釈と実行。経路は`core_command_definitions`の`keytips_path`だけを参照する。

use eframe::egui;

use crate::gui_commands::{
    CommandRegistry, CoreCommand, core_command_definitions, core_command_text,
};

use super::search_panel::is_search_command;
use super::{RowlyApp, WorkspaceMode};

// {
//   "責務": { "KeyTips": "Alt KeyTipsの入力途中の状態を保持する" },
//   "フィールド": { "path": "KeyTips mode中に入力したlabel列。Noneはmode外", "alt_was_down": "直前frameでAltが押されていたか", "tap_candidate": "Altの単独押下がまだ成立しうるか" }
// }
#[derive(Default)]
pub(super) struct KeyTips {
    path: Option<String>,
    alt_was_down: bool,
    tap_candidate: bool,
}

// {
//   "責務": { "KeyTipResult": "1 frame分のKeyTips入力の結果を表す" },
//   "フィールド": { "Run": "経路が確定した操作", "Unassigned": "割り当ての無いキーが押された" }
// }
#[derive(Debug, PartialEq, Eq)]
enum KeyTipResult {
    Run(CoreCommand),
    Unassigned,
}

// {
//   "責務": { "command_paths": "操作ごとのKeyTips経路を連結した文字列にする" },
//   "処理": ["Registry登録情報のkeytips_pathを連結する"],
//   "引数": {},
//   "戻り値": { "paths": "経路と操作の組" }
// }
fn command_paths() -> Vec<(String, CoreCommand)> {
    core_command_definitions()
        .iter()
        .map(|definition| (definition.keytips_path.concat(), definition.action))
        .collect()
}

impl KeyTips {
    // {
    //   "責務": { "is_active": "KeyTips modeかを返す" },
    //   "処理": ["入力途中の経路の有無を調べる"],
    //   "引数": { "self": "KeyTips状態" },
    //   "戻り値": { "active": "mode中ならtrue" }
    // }
    pub(super) fn is_active(&self) -> bool {
        self.path.is_some()
    }

    // {
    //   "責務": { "close": "KeyTips modeを終了する" },
    //   "処理": ["入力途中の経路と単独押下の候補を捨てる"],
    //   "引数": { "self": "KeyTips状態" },
    //   "戻り値": []
    // }
    fn close(&mut self) {
        self.path = None;
        self.tap_candidate = false;
    }

    // {
    //   "責務": { "process": "Altの単独押下と経路のキー入力を解釈し、使った入力を取り除く" },
    //   "処理": ["focusを失ったら終了する", "Alt押下中の経路先頭キー、またはmode中のキーを取り込む", "Escは1階層戻し、rootでは終了する", "Altを他の入力なしで離したらmodeを開始または終了する"],
    //   "引数": { "self": "KeyTips状態", "input": "このframeの入力。取り込んだkeyと文字eventは削除する" },
    //   "戻り値": { "result": "確定した操作または未割り当て。無ければNone" }
    // }
    fn process(&mut self, input: &mut egui::InputState) -> Option<KeyTipResult> {
        let modifiers = input.modifiers;
        let alt = modifiers.alt;
        let combined = modifiers.ctrl || modifiers.command || modifiers.shift;
        let lost_focus = input
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::WindowFocused(false)));
        if alt && !self.alt_was_down {
            self.tap_candidate = true;
        }
        let pointer_used = input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerButton { pressed: true, .. } | egui::Event::MouseWheel { .. }
            )
        });
        if pointer_used {
            self.close();
        }
        if alt && combined {
            self.tap_candidate = false;
        }

        let paths = command_paths();
        let mut result = None;
        let mut consumed = false;
        input.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            if !*pressed {
                return true;
            }
            self.tap_candidate = false;
            // Ctrl併用（AltGrを含む）は既存のshortcutや文字入力へ渡す
            if modifiers.ctrl || modifiers.command {
                self.path = None;
                return true;
            }
            if *key == egui::Key::Escape {
                let Some(path) = self.path.as_mut() else {
                    return true;
                };
                if path.pop().is_none() {
                    self.path = None;
                }
                consumed = true;
                return false;
            }
            let label = Some(key.name())
                .filter(|name| name.len() == 1 && name.chars().all(|c| c.is_ascii_alphanumeric()));
            let next = label.map(|label| {
                let mut next = self.path.clone().unwrap_or_default();
                next.push_str(label);
                next
            });
            let known = next
                .as_ref()
                .is_some_and(|next| paths.iter().any(|(path, _)| path.starts_with(next)));
            // mode外ではAlt併用の経路先頭キーだけを取り込む
            if self.path.is_none() && !(modifiers.alt && known) {
                return true;
            }
            consumed = true;
            match next.filter(|_| known) {
                Some(next) => {
                    if let Some((_, command)) = paths.iter().find(|(path, _)| *path == next) {
                        result = Some(KeyTipResult::Run(*command));
                        self.path = None;
                    } else {
                        self.path = Some(next);
                    }
                }
                None => result = Some(KeyTipResult::Unassigned),
            }
            false
        });

        if !alt && self.alt_was_down && std::mem::take(&mut self.tap_candidate) {
            self.path = match self.path {
                Some(_) => None,
                None => Some(String::new()),
            };
        }
        self.alt_was_down = alt;
        if lost_focus {
            self.close();
        }
        // mode中と取り込んだframeの文字入力は、入力欄へ渡さない
        if consumed || self.is_active() {
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Text(_)
                        | egui::Event::Ime(_)
                        | egui::Event::Key { pressed: true, .. }
                )
            });
        }
        result
    }
}

impl RowlyApp {
    // {
    //   "責務": { "handle_keytips": "KeyTips入力を処理し、確定した操作を実行する" },
    //   "処理": ["確認画面の表示中は無効にする", "他の入力処理より先にkeyを取り込む", "確定した操作を実行する"],
    //   "引数": { "self": "画面状態", "ctx": "入力元" },
    //   "戻り値": [],
    //   "副作用": { "input": "取り込んだeventを削除する", "session": "確定した操作を実行する" }
    // }
    pub(super) fn handle_keytips(&mut self, ctx: &egui::Context) {
        if self.file_dialog.is_some()
            || self.paste_format_dialog.is_some()
            || self.transform_panel.is_some()
            || self.view_layout.has_dialog()
        {
            self.keytips.close();
            return;
        }
        match ctx.input_mut(|input| self.keytips.process(input)) {
            Some(KeyTipResult::Run(command)) => self.run_command(ctx, command),
            Some(KeyTipResult::Unassigned) => self.set_status("keytips.unassigned", &[]),
            None => {}
        }
    }

    // {
    //   "責務": { "run_command": "全CoreCommandをRegistryの検査を通して実行する" },
    //   "処理": ["file系はrun_file_commandへ渡す", "その他はRegistryで有効性を検査してから対応する操作を呼ぶ"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "command": "実行する操作" },
    //   "戻り値": []
    // }
    pub(super) fn run_command(&mut self, ctx: &egui::Context, command: CoreCommand) {
        if !matches!(
            command,
            CoreCommand::Undo
                | CoreCommand::Redo
                | CoreCommand::History
                | CoreCommand::PasteFormat
                | CoreCommand::WrapAll
                | CoreCommand::ApplyViewOrder
                | CoreCommand::TrimText
                | CoreCommand::ChangeCase
                | CoreCommand::SplitColumn
                | CoreCommand::CombineColumns
                | CoreCommand::RemoveDuplicates
                | CoreCommand::Layout(_)
        ) && !is_search_command(command)
        {
            return self.run_file_command(ctx, command);
        }
        // Viewモード以外のレイアウト操作は、理由を利用者の言葉で示す
        if matches!(command, CoreCommand::Layout(_)) && self.mode != WorkspaceMode::Viewer {
            return self.set_status("view.layout.only_view", &[]);
        }
        let registry = match CommandRegistry::new(core_command_definitions()) {
            Ok(registry) => registry,
            Err(error) => return self.set_status_raw(error.to_string()),
        };
        match registry.dispatch(command.id(), &self.command_context(ctx), |action| *action) {
            Ok(CoreCommand::Undo) => self.undo(),
            Ok(CoreCommand::Redo) => self.redo(),
            Ok(CoreCommand::History) => self.history_panel_open = !self.history_panel_open,
            Ok(CoreCommand::PasteFormat) => self.request_paste_format(ctx),
            Ok(CoreCommand::WrapAll) => self.view.layout_mut().toggle_all(),
            Ok(command) if is_search_command(command) => self.run_search_command(ctx, command),
            Ok(
                command @ (CoreCommand::ApplyViewOrder
                | CoreCommand::TrimText
                | CoreCommand::ChangeCase
                | CoreCommand::SplitColumn
                | CoreCommand::CombineColumns
                | CoreCommand::RemoveDuplicates),
            ) => self.open_transform_panel(command),
            Ok(CoreCommand::Layout(command)) => self.run_layout_command(command),
            Ok(_) => {}
            Err(error) => self.set_status_raw(error.to_string()),
        }
    }

    // {
    //   "責務": { "show_keytips": "KeyTips mode中に次に押せるlabelを重ねて表示する" },
    //   "処理": ["入力済み経路に続く操作を集める", "途中の階層はmenu名、末端は操作名を表示し、実行できない操作は淡くする"],
    //   "引数": { "self": "画面状態", "ctx": "描画先" },
    //   "戻り値": []
    // }
    pub(super) fn show_keytips(&self, ctx: &egui::Context) {
        let Some(typed) = self.keytips.path.as_deref() else {
            return;
        };
        let Ok(registry) = CommandRegistry::new(core_command_definitions()) else {
            return;
        };
        let context = self.command_context(ctx);
        let mut entries = std::collections::BTreeMap::new();
        for (path, command) in command_paths() {
            let Some(rest) = path.strip_prefix(typed) else {
                continue;
            };
            let mut rest_chars = rest.chars();
            let Some(label) = rest_chars.next() else {
                continue;
            };
            let entry = if rest_chars.next().is_none() {
                (
                    core_command_text(self.language, command).name,
                    registry.dispatch(command.id(), &context, |_| ()).is_ok(),
                )
            } else {
                let group = match label {
                    'D' if typed == "E" => self.t("menu.edit.data"),
                    'F' => self.t("menu.file"),
                    'E' => self.t("menu.edit"),
                    'V' => self.t("menu.view"),
                    'L' => self.t("view.layout.group"),
                    other => other.to_string(),
                };
                (group, true)
            };
            entries.insert(label, entry);
        }
        egui::Area::new(egui::Id::new("keytips"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::LEFT_TOP, [8.0, 28.0])
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    for (label, (name, enabled)) in entries {
                        ui.add_enabled_ui(enabled, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(label.to_string()).monospace().strong(),
                                );
                                ui.label(name);
                            });
                        });
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::CsvDocument;

    // {
    //   "責務": { "frame": "指定した入力で1 frame分のKeyTips処理を行う" },
    //   "処理": ["Altの状態とeventを入力にしてhandle_keytipsを呼ぶ"],
    //   "引数": { "app": "画面状態", "ctx": "egui context", "alt": "Altが押されているか", "keys": "押すkey" },
    //   "戻り値": []
    // }
    fn frame(app: &mut RowlyApp, ctx: &egui::Context, alt: bool, keys: &[egui::Key]) {
        let modifiers = egui::Modifiers {
            alt,
            ..Default::default()
        };
        let events = keys
            .iter()
            .map(|key| egui::Event::Key {
                key: *key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            })
            .collect();
        let input = egui::RawInput {
            modifiers,
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.handle_keytips(ctx));
    }

    // {
    //   "責務": { "every_path_runs": "Alt単独押下後の経路入力で全操作が確定することを確認する" },
    //   "処理": ["全定義の経路をmode中に1文字ずつ入力し、結果を比べる"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn every_path_runs() {
        for definition in core_command_definitions() {
            let mut tips = KeyTips {
                path: Some(String::new()),
                ..KeyTips::default()
            };
            let ctx = egui::Context::default();
            let events = definition
                .keytips_path
                .iter()
                .map(|label| egui::Event::Key {
                    key: egui::Key::from_name(label).expect("key"),
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect();
            let mut result = None;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                result = ctx.input_mut(|input| tips.process(input));
            });
            assert_eq!(result, Some(KeyTipResult::Run(definition.action)));
            assert!(!tips.is_active());
        }
    }

    // {
    //   "責務": { "tap_and_held_alt_execute_commands": "単独押下と押したままの両方で実行でき、Escで戻れることを確認する" },
    //   "処理": ["Alt単独押下でmodeを開始する", "F Pで新規Project画面を開く", "Altを押したままE Hで履歴を開く", "Escで階層を戻って終了する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn tap_and_held_alt_execute_commands() {
        let ctx = egui::Context::default();
        let directory = tempfile::tempdir().expect("tempdir");
        let csv = directory.path().join("a.csv");
        std::fs::write(&csv, "x,y\n1,2\n").expect("write");
        let mut app = RowlyApp {
            document: Some(CsvDocument::open(&csv).expect("open")),
            ..RowlyApp::default()
        };

        frame(&mut app, &ctx, true, &[]);
        frame(&mut app, &ctx, false, &[]);
        assert!(app.keytips.is_active());
        frame(&mut app, &ctx, false, &[egui::Key::F]);
        frame(&mut app, &ctx, false, &[egui::Key::Escape]);
        frame(&mut app, &ctx, false, &[egui::Key::Escape]);
        assert!(!app.keytips.is_active());

        frame(&mut app, &ctx, true, &[egui::Key::E]);
        frame(&mut app, &ctx, true, &[egui::Key::H]);
        frame(&mut app, &ctx, false, &[]);
        assert!(app.history_panel_open);
        assert!(!app.keytips.is_active());

        frame(&mut app, &ctx, true, &[]);
        frame(&mut app, &ctx, false, &[]);
        frame(&mut app, &ctx, false, &[egui::Key::F]);
        frame(&mut app, &ctx, false, &[egui::Key::P]);
        assert!(app.file_dialog.is_some());
    }
}
