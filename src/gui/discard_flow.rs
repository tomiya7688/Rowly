//! sessionを置き換える操作が共通で通る破棄確認の流れ。
//! 判定そのものはTransition Guardに任せ、ここでは状態の収集と確認後の続行だけを行う。

use eframe::egui;

use crate::process::transition_guard::{
    self, PendingItem, SessionFlags, TransitionDecision, TransitionRequest,
};

use super::file_actions::{FileDialog, block_key};
use super::{CsvDocument, ProjectSession, RowlyApp};

// {
//   "責務": { "DiscardNext": "破棄の確認後に続ける操作を表す" },
//   "フィールド": { "NewCsv": "新規作成画面を開く", "NewProject": "新規Project画面を開く", "Open": "path欄のfileを開く", "Source": "Projectの指定sourceへ切り替える", "Quit": "ウィンドウを閉じる" }
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DiscardNext {
    NewCsv,
    NewProject,
    Open,
    Source(String),
    Quit,
}

impl RowlyApp {
    // {
    //   "責務": { "session_flags": "Guardへ渡す作業状態を画面状態から集める" },
    //   "処理": ["未適用のtextとcell編集中の値を写す", "未保存の計算定義とProjectの未保存状態をまとめる"],
    //   "引数": { "self": "画面状態" },
    //   "戻り値": { "flags": "作業状態" }
    // }
    pub(super) fn session_flags(&self) -> SessionFlags {
        SessionFlags {
            unapplied_code: self.code_buffer_dirty || self.editing,
            unsaved_calculations: self.calculation_bindings_dirty
                || self
                    .project_session
                    .as_ref()
                    .is_some_and(ProjectSession::is_dirty),
        }
    }

    // {
    //   "責務": { "discard_decision": "現在のsessionを捨ててよいかGuardへ問い合わせる" },
    //   "処理": ["Discard要求でtransition_guardを呼ぶ"],
    //   "引数": { "self": "画面状態" },
    //   "戻り値": { "decision": "判定結果" }
    // }
    pub(super) fn discard_decision(&self) -> TransitionDecision {
        transition_guard::transition_guard(
            self.document.as_ref(),
            self.session_flags(),
            TransitionRequest::Discard,
        )
    }

    // {
    //   "責務": { "request_discard": "sessionを捨てる操作の入口でGuardを1回だけ呼ぶ" },
    //   "処理": ["Cleanなら続け、確認が必要なら確認画面を開き、拒否なら理由を表示する"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "next": "続ける操作" },
    //   "戻り値": []
    // }
    pub(super) fn request_discard(&mut self, ctx: &egui::Context, next: DiscardNext) {
        match self.discard_decision() {
            TransitionDecision::Clean => self.continue_after_discard(ctx, next, false),
            TransitionDecision::NeedsConfirmation(items) => {
                if matches!(next, DiscardNext::Source(_)) {
                    self.set_status("project.save_before_switch", &[]);
                }
                self.file_dialog = Some(FileDialog::Discard { items, next });
            }
            TransitionDecision::Blocked(reason) => self.set_status(block_key(reason), &[]),
        }
    }

    // {
    //   "責務": { "request_close": "ウィンドウを閉じる要求をGuardで判定し、作業を失う場合は閉じさせない" },
    //   "処理": ["閉じる要求がないか、閉じることを許可済みなら何もしない", "Cleanならそのまま閉じる", "確認が必要なら要求を取り消して確認画面を開き、拒否なら要求を取り消して理由を表示する"],
    //   "引数": { "self": "画面状態", "ctx": "egui context" },
    //   "戻り値": []
    // }
    pub(super) fn request_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|input| input.viewport().close_requested()) || self.allow_close {
            return;
        }
        match self.discard_decision() {
            TransitionDecision::Clean => {}
            TransitionDecision::NeedsConfirmation(items) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.file_dialog = Some(FileDialog::Discard {
                    items,
                    next: DiscardNext::Quit,
                });
            }
            TransitionDecision::Blocked(reason) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.set_status(block_key(reason), &[]);
            }
        }
    }

    // {
    //   "責務": { "continue_after_discard": "破棄してよいと決まった後の操作を実行する" },
    //   "処理": ["新規作成画面か新規Project画面を開くか、path欄のfileやProjectのsourceを開く", "Quitなら閉じることを許可してウィンドウへ閉じる命令を送る"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "next": "続ける操作", "confirmed": "破棄を利用者が確認したか" },
    //   "戻り値": []
    // }
    pub(super) fn continue_after_discard(
        &mut self,
        ctx: &egui::Context,
        next: DiscardNext,
        confirmed: bool,
    ) {
        match next {
            DiscardNext::NewCsv => {
                self.file_dialog = Some(FileDialog::NewCsv {
                    rows: 10,
                    columns: 5,
                    header: false,
                });
            }
            DiscardNext::NewProject => self.open_new_project_dialog(confirmed),
            DiscardNext::Open => self.open_csv(ctx),
            DiscardNext::Source(source_id) => self.load_project_source(&source_id, ctx),
            DiscardNext::Quit => {
                // 次のframeの閉じる要求を通すため、命令より先に許可する
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    // {
    //   "責務": { "can_save_before_discard": "確認画面で保存してから続ける選択肢を出せるか判定する" },
    //   "処理": ["未適用の作業があれば保存に含められないので不可にする", "保存先が未割当なら不可にする", "計算定義はProjectでだけ保存できる"],
    //   "引数": { "self": "画面状態", "items": "確認が必要な項目" },
    //   "戻り値": { "can_save": "保存で全項目を解消できる見込みがあるか" }
    // }
    pub(super) fn can_save_before_discard(&self, items: &[PendingItem]) -> bool {
        self.document
            .as_ref()
            .and_then(CsvDocument::backing_path)
            .is_some()
            && items.iter().all(|item| match item {
                PendingItem::UnsavedCsv => true,
                PendingItem::UnsavedCalculations => self.project_session.is_some(),
                PendingItem::UnappliedCode | PendingItem::ExistingDestination(_) => false,
            })
    }

    // {
    //   "責務": { "save_and_continue": "保存に成功した場合だけ切り替えを続ける" },
    //   "処理": ["現在のsessionを保存する", "Guardが未保存なしと判定した場合だけ次の操作を実行する"],
    //   "引数": { "self": "画面状態", "ctx": "egui context", "next": "続ける操作" },
    //   "戻り値": [],
    //   "エラー": { "save_failed": "保存に失敗した場合はstatusへ理由を残し、sessionを変えない" }
    // }
    pub(super) fn save_and_continue(&mut self, ctx: &egui::Context, next: DiscardNext) {
        self.save_csv();
        if self.discard_decision() == TransitionDecision::Clean {
            self.continue_after_discard(ctx, next, false);
        }
    }
}

#[cfg(test)]
#[path = "discard_flow_tests.rs"]
mod tests;
