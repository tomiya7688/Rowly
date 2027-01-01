//! 表の直上に開く検索・置換パネル（docs/SEARCH_REPLACE.md「GUI（#259）」）。
//! 照合・置換はprocessの`search`と`plan_transform`を使い、ここでは状態と操作だけを扱う。

use eframe::egui;

use crate::gui_commands::{
    CommandRegistry, CoreCommand, core_command_definitions, core_command_text, core_key_hint,
};
use crate::process::calculation::CalculationEngine;
use crate::process::search::{
    SearchPattern, SearchQuery, SearchResult, SearchResults, SearchScope, SearchValueKind,
};
use crate::process::transform_plan::{TransformOperation, TransformPlan};
use crate::process::{CellRange, CellRef, DocumentError, MatchMode, ReplaceRequest, ReplaceScope};

use super::{RowlyApp, WorkspaceMode, column_label, validation_status};

/* {
  "責務": {"ScopeChoice": "パネルで選んだ検索・置換の範囲"},
  "フィールド": {"Sheet": "シート全体", "Selection": "選んだ時点の矩形", "Visible": "表示中の行(実行の直前に物理行へ解決)"}
} */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ScopeChoice {
    #[default]
    Sheet,
    Selection(CellRange),
    Visible,
}

/* {
  "責務": {"Conditions": "利用者が指定した検索・置換条件。変化の検出に使う"},
  "フィールド": {"find": "検索語", "replacement": "置換後の文字列", "mode": "一致方式", "case_sensitive": "大文字小文字の区別", "scope": "範囲", "column": "対象列。Noneは全列", "include_header": "見出し行も対象にするか"}
} */
#[derive(Clone, Debug, PartialEq, Eq)]
struct Conditions {
    find: String,
    replacement: String,
    mode: MatchMode,
    case_sensitive: bool,
    scope: ScopeChoice,
    column: Option<usize>,
    include_header: bool,
}

impl Default for Conditions {
    /* {
      "責務": {"default": "設計の既定値(部分一致・区別しない・全列・シート全体)を返す"},
      "処理": ["各項目を既定値にする"],
      "引数": {},
      "戻り値": {"Conditions": "既定の条件"}
    } */
    fn default() -> Self {
        Self {
            find: String::new(),
            replacement: String::new(),
            mode: MatchMode::Contains,
            case_sensitive: false,
            scope: ScopeChoice::Sheet,
            column: None,
            include_header: false,
        }
    }
}

/* {
  "責務": {"Found": "直近の検索結果と現在位置"},
  "フィールド": {"conditions": "検索した条件", "scope": "解決済みの範囲", "results": "coreの検索結果", "current": "現在の結果の添字", "cursor": "再検索後に続きを選ぶための位置"}
} */
#[derive(Debug)]
struct Found {
    conditions: Conditions,
    scope: SearchScope,
    results: SearchResults,
    current: Option<usize>,
    cursor: Option<(usize, usize, usize)>,
}

/* {
  "責務": {"Preview": "すべて置換の確定前の内容"},
  "フィールド": {"conditions": "計画した条件", "plan": "確定に使う計画", "note": "作り直しや失敗の理由"}
} */
#[derive(Debug)]
struct Preview {
    conditions: Conditions,
    plan: TransformPlan,
    note: Option<super::StatusMessage>,
}

/* {
  "責務": {"FocusTarget": "次にfocusする部品"},
  "フィールド": {"Find": "検索語(全文選択)", "Replacement": "置換後の文字列", "Cancel": "previewの取り消し", "ReplaceAll": "すべて置換ボタン"}
} */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FocusTarget {
    Find,
    Replacement,
    Cancel,
    ReplaceAll,
}

/* {
  "責務": {"SearchPanel": "検索・置換パネルのセッション内状態"},
  "フィールド": {"open": "表示中か", "replace_open": "置換行を出すか", "conditions": "入力中の条件", "found": "直近の検索結果", "preview": "すべて置換のpreview", "focus": "次にfocusする部品", "panel_focus": "直前frameでfocusしていたパネル内の部品", "return_focus": "開く直前のfocus", "composing": "IME変換中か", "ime_busy": "このframeのEnter/EscをIMEが使うか", "scroll_pending": "結果cellへscrollするか", "instance": "条件を作ったdocumentの識別子"}
} */
#[derive(Default)]
pub(super) struct SearchPanel {
    open: bool,
    replace_open: bool,
    conditions: Conditions,
    found: Option<Found>,
    preview: Option<Preview>,
    focus: Option<FocusTarget>,
    panel_focus: Option<egui::Id>,
    return_focus: Option<egui::Id>,
    composing: bool,
    ime_busy: bool,
    pub(super) scroll_pending: bool,
    instance: Option<u64>,
}

impl SearchPanel {
    /* {
      "責務": {"current_cell": "現在の検索結果のcellを返す"},
      "処理": ["パネルが開いていて現在位置があれば結果のcellを返す"],
      "引数": {},
      "戻り値": {"cell": "現在の結果cell。無ければNone"}
    } */
    pub(super) fn current_cell(&self) -> Option<CellRef> {
        let found = self.found.as_ref().filter(|_| self.open)?;
        Some(found.results.hits().get(found.current?)?.cell)
    }
}

/* {
  "責務": {"is_search_command": "検索パネルが受け持つ操作かを返す"},
  "処理": ["variantを照合する"],
  "引数": {"command": "操作"},
  "戻り値": {"bool": "検索・置換の操作ならtrue"}
} */
pub(super) fn is_search_command(command: CoreCommand) -> bool {
    matches!(
        command,
        CoreCommand::SearchOpen
            | CoreCommand::SearchNext
            | CoreCommand::SearchPrevious
            | CoreCommand::ReplaceOpen
            | CoreCommand::ReplaceOne
            | CoreCommand::ReplaceAll
    )
}

/* {
  "責務": {"hit_key": "検索順で比較できる結果の位置を返す"},
  "処理": ["View位置(無ければ物理行)、列、一致開始位置を組にする"],
  "引数": {"hit": "検索結果"},
  "戻り値": {"key": "順序比較用の組"}
} */
fn hit_key(hit: &SearchResult) -> (usize, usize, usize) {
    (
        hit.view_position.unwrap_or(hit.cell.row()),
        hit.cell.column(),
        hit.span.start,
    )
}

/* {
  "責務": {"one_line": "previewの1行に収まる表示へ変える"},
  "処理": ["空は指定の文字にし、改行は記号にする"],
  "引数": {"value": "raw値", "empty": "空を示す文字"},
  "戻り値": {"text": "表示文字列"}
} */
fn one_line(value: &str, empty: &str) -> String {
    if value.is_empty() {
        empty.to_owned()
    } else {
        value.replace("\r\n", "⏎").replace(['\r', '\n'], "⏎")
    }
}

impl RowlyApp {
    /* {
      "責務": {"handle_search_keys": "検索のshortcut、Esc、IMEの状態をwidgetより先に処理する"},
      "処理": ["IMEの変換状態を追う", "パネル内のEscはpreview、パネルの順に閉じる", "検索のshortcutをRegistryで照合して取り込み実行する"],
      "引数": {"ctx": "入力元"},
      "戻り値": [],
      "副作用": {"input": "使ったeventを削除する"}
    } */
    pub(super) fn handle_search_keys(&mut self, ctx: &egui::Context) {
        let mut composing = self.search.composing;
        let was_composing = composing;
        ctx.input(|input| {
            for event in &input.events {
                if let egui::Event::Ime(event) = event {
                    match event {
                        egui::ImeEvent::Preedit(text) => composing = !text.is_empty(),
                        egui::ImeEvent::Commit(_) | egui::ImeEvent::Disabled => composing = false,
                        egui::ImeEvent::Enabled => {}
                    }
                }
            }
        });
        self.search.composing = composing;
        self.search.ime_busy = was_composing || composing;

        if self.file_dialog.is_some() || self.paste_format_dialog.is_some() {
            return;
        }
        let visible = matches!(
            self.mode,
            WorkspaceMode::TableEditor | WorkspaceMode::Viewer
        );
        if let (true, true, Some(focused)) = (visible, self.search.open, self.search.panel_focus) {
            let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
            // 一覧が開いている時のEscは、その一覧を閉じる操作に使う
            if escape && !ctx.memory(|memory| memory.any_popup_open()) {
                if self.search.ime_busy {
                    ctx.memory_mut(|memory| memory.request_focus(focused));
                } else {
                    ctx.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                    });
                    if self.search.preview.take().is_some() {
                        self.search.focus = Some(FocusTarget::ReplaceAll);
                    } else {
                        self.close_search(ctx);
                    }
                }
            }
        }

        let Ok(registry) = CommandRegistry::new(core_command_definitions()) else {
            return;
        };
        let context = self.command_context(ctx);
        let mut commands = Vec::new();
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                let shortcut = egui::KeyboardShortcut::new(*modifiers, *key);
                match registry.dispatch_shortcut(shortcut, &context, |action| *action) {
                    Some(Ok(command)) if is_search_command(command) => {
                        commands.push(command);
                        false
                    }
                    _ => true,
                }
            });
        });
        for command in commands {
            self.run_search_command(ctx, command);
        }
    }

    /* {
      "責務": {"run_search_command": "Registryの検査を通った検索・置換操作を実行する"},
      "処理": ["操作ごとの処理を呼び、再描画を要求する"],
      "引数": {"ctx": "egui context", "command": "検索・置換の操作"},
      "戻り値": []
    } */
    pub(super) fn run_search_command(&mut self, ctx: &egui::Context, command: CoreCommand) {
        self.sync_search_document();
        match command {
            CoreCommand::SearchOpen => self.open_search(ctx, false),
            CoreCommand::ReplaceOpen => self.open_search(ctx, true),
            CoreCommand::SearchNext => self.search_step(ctx, true),
            CoreCommand::SearchPrevious => self.search_step(ctx, false),
            CoreCommand::ReplaceOne => self.replace_one(ctx),
            CoreCommand::ReplaceAll => self.preview_replace_all(ctx),
            _ => {}
        }
        ctx.request_repaint();
    }

    /* {
      "責務": {"sync_search_document": "documentが替わったら古い結果・preview・矩形を捨てる"},
      "処理": ["documentの識別子を比べる"],
      "引数": {},
      "戻り値": []
    } */
    fn sync_search_document(&mut self) {
        let instance = self
            .document
            .as_ref()
            .map(|document| document.transform_stamp().source_instance);
        if self.search.instance != instance {
            self.search.instance = instance;
            self.search.found = None;
            self.search.preview = None;
            self.search.conditions.column = None;
            if matches!(self.search.conditions.scope, ScopeChoice::Selection(_)) {
                self.search.conditions.scope = ScopeChoice::Sheet;
            }
        }
    }

    /* {
      "責務": {"commit_pending_edit": "編集中のcellを確定してからパネルへ移る"},
      "処理": ["値が変わっていれば書き込む", "拒否された場合は編集を続ける"],
      "引数": {},
      "戻り値": {"bool": "編集中でなくなればtrue"}
    } */
    fn commit_pending_edit(&mut self) -> bool {
        if !self.editing {
            return true;
        }
        let (row, column) = (self.selection.row(), self.selection.column());
        let unchanged = self
            .document
            .as_ref()
            .and_then(|document| document.cell(row, column))
            .is_none_or(|value| value == self.edit_value);
        if unchanged || self.set_cell(row, column, self.edit_value.clone()) {
            self.editing = false;
        }
        !self.editing
    }

    /* {
      "責務": {"open_search": "検索行、または検索行と置換行を開いてfocusを決める"},
      "処理": ["編集を確定する", "閉じていれば戻り先を記録する", "設計のfocus規則を予約する"],
      "引数": {"ctx": "egui context", "replace": "置換行を出すか"},
      "戻り値": []
    } */
    fn open_search(&mut self, ctx: &egui::Context, replace: bool) {
        if !self.commit_pending_edit() {
            return;
        }
        if !self.search.open {
            self.search.return_focus = ctx.memory(|memory| memory.focused());
        }
        self.search.open = true;
        self.search.replace_open = replace;
        self.search.preview = None;
        self.search.focus = Some(if replace && !self.search.conditions.find.is_empty() {
            FocusTarget::Replacement
        } else {
            FocusTarget::Find
        });
    }

    /* {
      "責務": {"close_search": "パネルを閉じてfocusを戻す"},
      "処理": ["previewを捨てる", "開く直前のfocusへ戻し、無ければfocusを外して表の操作に戻す"],
      "引数": {"ctx": "egui context"},
      "戻り値": []
    } */
    fn close_search(&mut self, ctx: &egui::Context) {
        self.search.open = false;
        self.search.preview = None;
        self.search.focus = None;
        let focused = self.search.panel_focus.take();
        let back = self.search.return_focus.take();
        ctx.memory_mut(|memory| {
            if let Some(id) = focused {
                memory.surrender_focus(id);
            }
            if let Some(id) = back {
                memory.request_focus(id);
            }
        });
    }

    /* {
      "責務": {"visible_rows": "表示中の行を表示順の物理行へ解決する"},
      "処理": ["表ではViewの対応表を使い、閲覧では全行を返す"],
      "引数": {},
      "戻り値": {"rows": "物理行番号の一覧"}
    } */
    fn visible_rows(&mut self) -> Vec<usize> {
        let Some(document) = self.document.as_ref() else {
            return Vec::new();
        };
        let count = document.row_count();
        if self.mode != WorkspaceMode::TableEditor {
            return (0..count).collect();
        }
        self.view.refresh(document);
        (0..self.view.display_row_count(count))
            .map(|row| self.view.document_row(row))
            .filter(|row| *row < count)
            .collect()
    }

    /* {
      "責務": {"search_scope": "条件の範囲を検索coreの範囲へ変換する"},
      "処理": ["表示中の行は実行の直前に解決する"],
      "引数": {},
      "戻り値": {"SearchScope": "検索範囲"}
    } */
    fn search_scope(&mut self) -> SearchScope {
        match self.search.conditions.scope {
            ScopeChoice::Sheet => SearchScope::Source,
            ScopeChoice::Selection(range) => SearchScope::Selection(range),
            ScopeChoice::Visible => SearchScope::VisibleRows(self.visible_rows()),
        }
    }

    /* {
      "責務": {"replace_request": "入力中の条件を置換coreの要求へ変換する"},
      "処理": ["範囲と列を解決する"],
      "引数": {},
      "戻り値": {"ReplaceRequest": "置換条件"}
    } */
    fn replace_request(&mut self) -> ReplaceRequest {
        let scope = match self.search.conditions.scope {
            ScopeChoice::Sheet => ReplaceScope::Source,
            ScopeChoice::Selection(range) => ReplaceScope::Range(range),
            ScopeChoice::Visible => ReplaceScope::Rows(self.visible_rows()),
        };
        let conditions = &self.search.conditions;
        ReplaceRequest {
            find: conditions.find.clone(),
            replacement: conditions.replacement.clone(),
            mode: conditions.mode,
            case_sensitive: conditions.case_sensitive,
            scope,
            columns: conditions.column.map(|column| vec![column]),
            include_header: conditions.include_header,
        }
    }

    /* {
      "責務": {"run_search": "現在の条件でRaw値を検索する"},
      "処理": ["coreの検索を呼び、失敗は状態表示へ出す"],
      "引数": {"scope": "解決済みの範囲"},
      "戻り値": {"results": "検索結果。失敗ならNone"}
    } */
    fn run_search(&mut self, scope: &SearchScope) -> Option<SearchResults> {
        let conditions = &self.search.conditions;
        let query = SearchQuery {
            pattern: SearchPattern::Text {
                find: conditions.find.clone(),
                mode: conditions.mode,
            },
            case_sensitive: conditions.case_sensitive,
            value_kind: SearchValueKind::Raw,
            columns: conditions.column.map(|column| vec![column]),
            include_header: conditions.include_header,
        };
        match self.document.as_ref()?.search(&query, scope, 0) {
            Ok(results) => Some(results),
            Err(error) => {
                self.set_status_raw(error.to_string());
                None
            }
        }
    }

    /* {
      "責務": {"search_ready": "検索を実行できる検索語があるか確認する"},
      "処理": ["完全一致以外の空の検索語は理由を示す"],
      "引数": {},
      "戻り値": {"bool": "実行できればtrue"}
    } */
    fn search_ready(&mut self) -> bool {
        let conditions = &self.search.conditions;
        if conditions.find.is_empty() && conditions.mode != MatchMode::Exact {
            self.set_status("search.empty", &[]);
            return false;
        }
        true
    }

    /* {
      "責務": {"search_step": "次または前の結果へ移動する"},
      "処理": ["検索語が無く閉じていればパネルを開く", "条件・範囲・documentが変わっていれば再検索する", "端では折り返さない", "結果cellを選択してscrollを予約する"],
      "引数": {"ctx": "egui context", "forward": "次へ進むか"},
      "戻り値": []
    } */
    fn search_step(&mut self, ctx: &egui::Context, forward: bool) {
        if !self.search.open && self.search.conditions.find.is_empty() {
            return self.open_search(ctx, false);
        }
        if !self.commit_pending_edit() || !self.search_ready() {
            return;
        }
        let scope = self.search_scope();
        let Some(stamp) = self
            .document
            .as_ref()
            .map(|document| document.search_stamp(0))
        else {
            return;
        };
        let previous = self.search.found.take();
        let same = previous
            .as_ref()
            .is_some_and(|found| found.conditions == self.search.conditions);
        let fresh = same
            && previous.as_ref().is_some_and(|found| {
                found.scope == scope && found.results.check_fresh(stamp).is_ok()
            });
        let mut found = match previous {
            Some(found) if fresh => found,
            previous => {
                let Some(results) = self.run_search(&scope) else {
                    return;
                };
                Found {
                    conditions: self.search.conditions.clone(),
                    scope,
                    results,
                    current: None,
                    cursor: previous.filter(|_| same).and_then(|found| found.cursor),
                }
            }
        };
        let hits = found.results.hits();
        let index = match (found.current, found.cursor) {
            (Some(current), _) if forward => {
                found.results.next(stamp, Some(current)).ok().flatten()
            }
            (Some(current), _) => found.results.previous(stamp, Some(current)).ok().flatten(),
            (None, Some(cursor)) if forward => hits.iter().position(|hit| hit_key(hit) > cursor),
            (None, Some(cursor)) => hits.iter().rposition(|hit| hit_key(hit) < cursor),
            (None, None) if forward => found.results.next(stamp, None).ok().flatten(),
            (None, None) => found.results.previous(stamp, None).ok().flatten(),
        };
        let total = hits.len();
        if let Some(index) = index {
            found.current = Some(index);
        }
        let current = found.current;
        if let Some(hit) = index.and_then(|index| found.results.hits().get(index)) {
            found.cursor = Some(hit_key(hit));
            let cell = hit.cell;
            self.show_result_cell(cell);
        }
        self.search.found = Some(found);
        if total == 0 {
            self.set_status("search.none", &[]);
        } else if index.is_none() {
            self.set_status("search.end", &[]);
        } else {
            let position = current.map_or(0, |index| index + 1).to_string();
            self.set_status(
                "search.count",
                &[("current", &position), ("total", &total.to_string())],
            );
        }
    }

    /* {
      "責務": {"show_result_cell": "結果cellをactiveにしてscrollを予約する"},
      "処理": ["選択を移す"],
      "引数": {"cell": "結果cell"},
      "戻り値": []
    } */
    fn show_result_cell(&mut self, cell: CellRef) {
        self.set_selection(cell, false);
        self.search.scroll_pending = true;
    }

    /* {
      "責務": {"commit_replace": "計画した置換を1回のUndoとして確定し再計算する"},
      "処理": ["commit_transformを呼ぶ", "見出しを変えた場合は全体を、他は変更cellを再計算する"],
      "引数": {"plan": "置換の計画"},
      "戻り値": {"result": "失敗時は理由の状態表示"}
    } */
    fn commit_replace(&mut self, plan: &TransformPlan) -> Result<(), super::StatusMessage> {
        let Some(replace) = plan.replace_plan() else {
            return Ok(());
        };
        let cells: Vec<CellRef> = replace
            .changes()
            .iter()
            .map(|change| change.reference)
            .collect();
        let header = replace.changes_header();
        if cells.is_empty() {
            return Ok(());
        }
        let Some(document) = self.document.as_mut() else {
            return Ok(());
        };
        match document.commit_transform(plan) {
            Ok(()) => {}
            Err(DocumentError::ValidationRejected { violations }) => {
                return Err(validation_status(&violations));
            }
            Err(error) => return Err(super::StatusMessage::raw(error.to_string())),
        }
        self.editing = false;
        let count = cells.len().to_string();
        let engine: &mut CalculationEngine = &mut self.calculation_engine;
        let recalculated = if header {
            engine.recalculate_all(document).map(|_| ())
        } else {
            engine.recalculate_for_changes(document, cells).map(|_| ())
        };
        match recalculated {
            Ok(()) => self.set_status("search.replaced", &[("count", &count)]),
            Err(error) => self.set_status_raw(error.to_string()),
        }
        Ok(())
    }

    /* {
      "責務": {"replace_one": "現在の結果cell内の一致を置き換えて次の結果へ進む"},
      "処理": ["閉じていれば開くだけにする", "有効な現在の結果が無ければ次へ移動するだけにする", "置換後に再検索し、置換前に次だったcellを選ぶ"],
      "引数": {"ctx": "egui context"},
      "戻り値": []
    } */
    fn replace_one(&mut self, ctx: &egui::Context) {
        if !self.search.open {
            return self.open_search(ctx, true);
        }
        self.search.replace_open = true;
        self.search.preview = None;
        if !self.commit_pending_edit() || !self.search_ready() {
            return;
        }
        let scope = self.search_scope();
        let Some(stamp) = self
            .document
            .as_ref()
            .map(|document| document.search_stamp(0))
        else {
            return;
        };
        // 置換後の文字列は検索結果に影響しないため、比較の前にそろえる
        if let Some(found) = self.search.found.as_mut() {
            found.conditions.replacement = self.search.conditions.replacement.clone();
        }
        let current = self.search.found.as_ref().and_then(|found| {
            let valid = found.conditions == self.search.conditions
                && found.scope == scope
                && found.results.check_fresh(stamp).is_ok();
            let index = found.current.filter(|_| valid)?;
            let hits = found.results.hits();
            let cell = hits.get(index)?.cell;
            let next = hits[index..]
                .iter()
                .find(|hit| hit.cell != cell)
                .map(|hit| hit.cell);
            Some((cell, hit_key(&hits[index]), next))
        });
        let Some((cell, key, next_cell)) = current else {
            return self.search_step(ctx, true);
        };
        let mut request = self.replace_request();
        request.scope = ReplaceScope::Cell(cell);
        request.columns = None;
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let plan = match document.plan_transform(TransformOperation::Replace(request)) {
            Ok(plan) => plan,
            Err(error) => return self.set_status_raw(error.to_string()),
        };
        if let Err(message) = self.commit_replace(&plan) {
            self.status = message;
            return;
        }
        let scope = self.search_scope();
        let Some(results) = self.run_search(&scope) else {
            return;
        };
        let index = next_cell.and_then(|next| results.hits().iter().position(|h| h.cell == next));
        let cursor = match index {
            Some(index) => hit_key(&results.hits()[index]),
            None => (key.0, key.1, usize::MAX),
        };
        if let Some(next) = next_cell.filter(|_| index.is_some()) {
            self.show_result_cell(next);
        }
        self.search.found = Some(Found {
            conditions: self.search.conditions.clone(),
            scope,
            results,
            current: index,
            cursor: Some(cursor),
        });
    }

    /* {
      "責務": {"plan_replace_all": "現在の条件で書き込まずに計画を作る"},
      "処理": ["plan_transformを呼び、失敗は状態表示へ出す"],
      "引数": {},
      "戻り値": {"plan": "計画。失敗ならNone"}
    } */
    fn plan_replace_all(&mut self) -> Option<TransformPlan> {
        let request = self.replace_request();
        match self
            .document
            .as_ref()?
            .plan_transform(TransformOperation::Replace(request))
        {
            Ok(plan) => Some(plan),
            Err(error) => {
                self.set_status_raw(error.to_string());
                None
            }
        }
    }

    /* {
      "責務": {"preview_replace_all": "すべて置換のpreviewを開く。確定はしない"},
      "処理": ["閉じていれば置換行を開く", "計画を作り、取り消しへfocusする"],
      "引数": {"ctx": "egui context"},
      "戻り値": []
    } */
    fn preview_replace_all(&mut self, ctx: &egui::Context) {
        if !self.search.open {
            self.open_search(ctx, true);
        }
        self.search.replace_open = true;
        if !self.search.open || !self.commit_pending_edit() || !self.search_ready() {
            return;
        }
        if let Some(plan) = self.plan_replace_all() {
            self.search.preview = Some(Preview {
                conditions: self.search.conditions.clone(),
                plan,
                note: None,
            });
            self.search.focus = Some(FocusTarget::Cancel);
        }
    }

    /* {
      "責務": {"confirm_replace_all": "previewの内容を確定する"},
      "処理": ["現在の状態で再計画し、違えば書き込まずに新しいpreviewを示す", "検証に失敗した場合は理由を示して何も書かない", "成功したらpreviewを閉じる"],
      "引数": {},
      "戻り値": []
    } */
    fn confirm_replace_all(&mut self) {
        let Some(mut preview) = self.search.preview.take() else {
            return;
        };
        let Some(plan) = self.plan_replace_all() else {
            return;
        };
        if plan != preview.plan {
            preview.plan = plan;
            preview.note = Some(super::StatusMessage::new("search.preview.replanned", &[]));
            self.search.focus = Some(FocusTarget::Cancel);
            self.search.preview = Some(preview);
            return;
        }
        match self.commit_replace(&plan) {
            Ok(()) => {
                self.search.found = None;
                self.search.focus = Some(FocusTarget::ReplaceAll);
            }
            Err(message) => {
                self.status = message.clone();
                preview.note = Some(message);
                self.search.preview = Some(preview);
            }
        }
    }

    /* {
      "責務": {"show_search_panel": "表の直上に検索行・置換行・previewを描画し、操作を実行する"},
      "処理": ["開いていなければ何もしない", "部品を描画してfocus予約を適用する", "描画後に操作を同じcommand IDで実行する"],
      "引数": {"ui": "表の直上の領域"},
      "戻り値": []
    } */
    pub(super) fn show_search_panel(&mut self, ui: &mut egui::Ui) {
        self.sync_search_document();
        if !self.search.open || self.document.is_none() {
            self.search.panel_focus = None;
            return;
        }
        let editor = self.mode == WorkspaceMode::TableEditor;
        let mut panel = std::mem::take(&mut self.search);
        if !editor
            || panel
                .preview
                .as_ref()
                .is_some_and(|preview| preview.conditions != panel.conditions)
        {
            panel.preview = None;
        }
        let mut ids = Vec::new();
        let mut command = None;
        let mut close = false;
        let mut confirm = false;
        let mut cancel = false;
        let mut clicked = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            self.search_row(ui, &mut panel, &mut ids, &mut command, &mut close);
            if editor && panel.replace_open {
                self.replace_row(ui, &mut panel, &mut ids, &mut command);
                self.preview_rows(ui, &mut panel, &mut ids, &mut confirm, &mut cancel);
            }
        });
        for id in &ids {
            if ui.ctx().read_response(*id).is_some_and(|r| r.clicked()) {
                clicked = Some(*id);
            }
        }
        panel.panel_focus = ui
            .ctx()
            .memory(|memory| memory.focused())
            .filter(|id| ids.contains(id));
        self.search = panel;
        let ctx = ui.ctx().clone();
        // 編集中のcellがfocusを奪い続けないように、パネルの操作では先に確定する
        if let Some(id) = clicked.filter(|_| self.editing) {
            if self.commit_pending_edit() {
                ctx.memory_mut(|memory| memory.request_focus(id));
            }
        }
        if close {
            self.close_search(&ctx);
        } else if cancel {
            self.search.preview = None;
            self.search.focus = Some(FocusTarget::ReplaceAll);
        } else if confirm {
            self.confirm_replace_all();
        } else if let Some(command) = command {
            self.run_command(&ctx, command);
        }
        if self.search.focus.is_some() {
            ctx.request_repaint();
        }
    }

    /* {
      "責務": {"search_row": "検索行の部品を描画する"},
      "処理": ["検索語・範囲・列・一致方式・大文字小文字・対象・前へ・次へ・件数・閉じるを並べる"],
      "引数": {"ui": "描画先", "panel": "パネル状態", "ids": "部品IDの収集先", "command": "押された操作", "close": "閉じる要求"},
      "戻り値": []
    } */
    fn search_row(
        &self,
        ui: &mut egui::Ui,
        panel: &mut SearchPanel,
        ids: &mut Vec<egui::Id>,
        command: &mut Option<CoreCommand>,
        close: &mut bool,
    ) {
        let column_count = self.document.as_ref().map_or(0, |d| d.column_count());
        ui.horizontal_wrapped(|ui| {
            ui.label(self.t("search.label"));
            let find = ui.add(
                egui::TextEdit::singleline(&mut panel.conditions.find)
                    .id_salt("search_find")
                    .desired_width(180.0),
            );
            ids.push(find.id);
            if panel.focus == Some(FocusTarget::Find) {
                panel.focus = None;
                find.request_focus();
                select_all(ui.ctx(), find.id, &panel.conditions.find);
            }
            if find.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                find.request_focus();
                if !panel.ime_busy {
                    *command = Some(if ui.input(|input| input.modifiers.shift) {
                        CoreCommand::SearchPrevious
                    } else {
                        CoreCommand::SearchNext
                    });
                }
            }

            let scope_text = |scope: ScopeChoice| {
                self.t(match scope {
                    ScopeChoice::Sheet => "search.scope.sheet",
                    ScopeChoice::Selection(_) => "search.scope.selection",
                    ScopeChoice::Visible => "search.scope.visible",
                })
            };
            ui.label(self.t("search.scope"));
            let selection = CellRange::new(self.selection_anchor, self.selection);
            let scope = egui::ComboBox::from_id_salt("search_scope")
                .selected_text(scope_text(panel.conditions.scope))
                .show_ui(ui, |ui| {
                    for choice in [
                        ScopeChoice::Sheet,
                        ScopeChoice::Selection(selection),
                        ScopeChoice::Visible,
                    ] {
                        let selected = std::mem::discriminant(&choice)
                            == std::mem::discriminant(&panel.conditions.scope);
                        if ui.selectable_label(selected, scope_text(choice)).clicked() {
                            panel.conditions.scope = choice;
                        }
                    }
                });
            ids.push(scope.response.id);

            let column_text =
                |column: Option<usize>| column.map_or(self.t("search.column.all"), column_label);
            ui.label(self.t("search.column"));
            let column = egui::ComboBox::from_id_salt("search_column")
                .selected_text(column_text(panel.conditions.column))
                .show_ui(ui, |ui| {
                    for choice in std::iter::once(None).chain((0..column_count).map(Some)) {
                        ui.selectable_value(
                            &mut panel.conditions.column,
                            choice,
                            column_text(choice),
                        );
                    }
                });
            ids.push(column.response.id);

            let mode_text = |mode: MatchMode| {
                self.t(match mode {
                    MatchMode::Contains => "search.match.contains",
                    MatchMode::Exact => "search.match.exact",
                    MatchMode::Prefix => "search.match.prefix",
                    MatchMode::Suffix => "search.match.suffix",
                })
            };
            ui.label(self.t("search.match"));
            let mode = egui::ComboBox::from_id_salt("search_mode")
                .selected_text(mode_text(panel.conditions.mode))
                .show_ui(ui, |ui| {
                    for choice in [
                        MatchMode::Contains,
                        MatchMode::Exact,
                        MatchMode::Prefix,
                        MatchMode::Suffix,
                    ] {
                        ui.selectable_value(&mut panel.conditions.mode, choice, mode_text(choice));
                    }
                });
            ids.push(mode.response.id);
            ids.push(
                ui.checkbox(&mut panel.conditions.case_sensitive, self.t("search.case"))
                    .id,
            );
            ui.label(self.t("search.target_raw"));

            for (choice, key) in [
                (CoreCommand::SearchPrevious, "search.previous_button"),
                (CoreCommand::SearchNext, "search.next_button"),
            ] {
                let button = ui
                    .button(self.t(key))
                    .on_hover_text(core_key_hint(choice, false));
                ids.push(button.id);
                if button.clicked() {
                    *command = Some(choice);
                }
            }
            if let Some(text) = self.count_text(panel) {
                ui.label(text);
            }
            let button = ui.button(self.t("search.close"));
            ids.push(button.id);
            *close = button.clicked();
        });
    }

    /* {
      "責務": {"count_text": "現在の条件と状態に有効な件数表示を作る"},
      "処理": ["古い結果は表示しない"],
      "引数": {"panel": "パネル状態"},
      "戻り値": {"text": "件数、見つからない旨、またはNone"}
    } */
    fn count_text(&self, panel: &SearchPanel) -> Option<String> {
        let found = panel.found.as_ref()?;
        let stamp = self.document.as_ref()?.search_stamp(0);
        let mut conditions = found.conditions.clone();
        conditions.replacement = panel.conditions.replacement.clone();
        if conditions != panel.conditions || found.results.check_fresh(stamp).is_err() {
            return None;
        }
        let total = found.results.hits().len();
        Some(if total == 0 {
            self.t("search.none")
        } else {
            self.t_args(
                "search.count",
                &[
                    (
                        "current",
                        &found.current.map_or(0, |index| index + 1).to_string(),
                    ),
                    ("total", &total.to_string()),
                ],
            )
        })
    }

    /* {
      "責務": {"replace_row": "置換行の部品を描画する"},
      "処理": ["置換後の文字列・見出し行も置換・置換・すべて置換を並べる"],
      "引数": {"ui": "描画先", "panel": "パネル状態", "ids": "部品IDの収集先", "command": "押された操作"},
      "戻り値": []
    } */
    fn replace_row(
        &self,
        ui: &mut egui::Ui,
        panel: &mut SearchPanel,
        ids: &mut Vec<egui::Id>,
        command: &mut Option<CoreCommand>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.label(self.t("search.replace_label"));
            let field = ui.add(
                egui::TextEdit::singleline(&mut panel.conditions.replacement)
                    .id_salt("search_replacement")
                    .desired_width(180.0),
            );
            ids.push(field.id);
            if panel.focus == Some(FocusTarget::Replacement) {
                panel.focus = None;
                field.request_focus();
            }
            if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                field.request_focus();
                if !panel.ime_busy {
                    *command = Some(CoreCommand::ReplaceOne);
                }
            }
            ids.push(
                ui.checkbox(
                    &mut panel.conditions.include_header,
                    self.t("search.include_header"),
                )
                .id,
            );
            let enabled = !self.code_buffer_dirty;
            for (choice, key) in [
                (CoreCommand::ReplaceOne, "search.replace_button"),
                (CoreCommand::ReplaceAll, "search.replace_all_button"),
            ] {
                let button = ui.add_enabled(enabled, egui::Button::new(self.t(key)));
                ids.push(button.id);
                if choice == CoreCommand::ReplaceAll && panel.focus == Some(FocusTarget::ReplaceAll)
                {
                    panel.focus = None;
                    button.request_focus();
                }
                if button.clicked() {
                    *command = Some(choice);
                }
            }
        });
    }

    /* {
      "責務": {"preview_rows": "件数・差分・確定と取り消しを描画する"},
      "処理": ["可視の行だけを生成する", "0件は確定を無効にする"],
      "引数": {"ui": "描画先", "panel": "パネル状態", "ids": "部品IDの収集先", "confirm": "確定要求", "cancel": "取り消し要求"},
      "戻り値": []
    } */
    fn preview_rows(
        &self,
        ui: &mut egui::Ui,
        panel: &mut SearchPanel,
        ids: &mut Vec<egui::Id>,
        confirm: &mut bool,
        cancel: &mut bool,
    ) {
        let Some(preview) = panel.preview.as_ref() else {
            return;
        };
        let Some(plan) = preview.plan.replace_plan() else {
            return;
        };
        let changes = plan.changes();
        let count = changes.len().to_string();
        ui.separator();
        ui.strong(self.t_args("search.preview.title", &[("count", &count)]));
        if let Some(note) = &preview.note {
            ui.colored_label(ui.visuals().warn_fg_color, note.text(self.language));
        }
        if plan.changes_header() {
            ui.label(self.t("search.preview.header"));
        }
        let empty = self.t("search.preview.empty_value");
        let height = ui.text_style_height(&egui::TextStyle::Body);
        egui::ScrollArea::vertical()
            .id_salt("search_preview")
            .max_height(140.0)
            .show_rows(ui, height, changes.len(), |ui, rows| {
                for change in &changes[rows] {
                    ui.add(
                        egui::Label::new(format!(
                            "{}  {} → {}",
                            change.reference,
                            one_line(&change.before, &empty),
                            one_line(&change.after, &empty)
                        ))
                        .truncate(),
                    );
                }
            });
        ui.horizontal(|ui| {
            let apply = ui.add_enabled(
                !changes.is_empty(),
                egui::Button::new(self.t_args("search.preview.confirm", &[("count", &count)])),
            );
            let back = ui.button(self.t("search.preview.cancel"));
            ids.extend([apply.id, back.id]);
            if panel.focus == Some(FocusTarget::Cancel) {
                panel.focus = None;
                back.request_focus();
            }
            *confirm = apply.clicked();
            *cancel = back.clicked();
        });
    }

    /* {
      "責務": {"search_menu_items": "編集menuに検索・置換の6操作を並べる"},
      "処理": ["Registryの有効条件で有効化し、押された操作を返す"],
      "引数": {"ui": "menuの描画先", "ctx": "egui context", "alt_held": "Alt KeyTipsを出すか"},
      "戻り値": {"command": "押された操作。無ければNone"}
    } */
    pub(super) fn search_menu_items(
        &self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        alt_held: bool,
    ) -> Option<CoreCommand> {
        let registry = CommandRegistry::new(core_command_definitions()).ok()?;
        let context = self.command_context(ctx);
        let mut chosen = None;
        ui.separator();
        for command in [
            CoreCommand::SearchOpen,
            CoreCommand::SearchNext,
            CoreCommand::SearchPrevious,
            CoreCommand::ReplaceOpen,
            CoreCommand::ReplaceOne,
            CoreCommand::ReplaceAll,
        ] {
            let enabled = registry.dispatch(command.id(), &context, |_| ()).is_ok();
            let button = egui::Button::new(core_command_text(self.language, command).name)
                .shortcut_text(core_key_hint(command, alt_held));
            if ui.add_enabled(enabled, button).clicked() {
                chosen = Some(command);
                ui.close_menu();
            }
        }
        chosen
    }
}

/* {
  "責務": {"select_all": "入力欄の全文を選択する"},
  "処理": ["TextEditの状態へ選択範囲を保存する"],
  "引数": {"ctx": "egui context", "id": "入力欄のID", "text": "入力中の文字列"},
  "戻り値": []
} */
fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(text.chars().count()),
        )));
    state.store(ctx, id);
}

#[cfg(test)]
#[path = "search_panel_tests.rs"]
mod tests;
