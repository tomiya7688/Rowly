use std::collections::BTreeMap;

use super::calculation::CalculationFollow;
use super::{CellRef, ValidationRule, ValidationTarget};

const MAX_UNDO_COMMANDS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
// ```text
// 責務: [
// HistoryEntry: 操作履歴一覧の1行分（読み取り専用の要約）を表す
// ]
// フィールド: [
// position: この操作の直後の状態へ戻るのに必要なundo回数。0が現在の状態
// label: 操作の日本語名
// changed_count: 操作が触れたcell・行・列の数
// ]
// ```
pub struct HistoryEntry {
    pub position: usize,
    pub label: &'static str,
    pub changed_count: usize,
}

#[derive(Debug, Clone)]
// ```text
// 責務: [
// CellChange: 1 cellの変更前後の値をundo/redo用に保持する
// ]
// フィールド: [
// reference: 変更cellのzero-based位置
// before: 編集前の文字列値
// after: 編集後の文字列値
// ]
// ```
pub(super) struct CellChange {
    pub(super) reference: CellRef,
    pub(super) before: String,
    pub(super) after: String,
}

#[derive(Debug, Clone)]
// ```text
// 責務: [
// RowEdit: 行挿入・削除で除去または追加した行内容を保持する
// ]
// フィールド: [
// index: 編集位置
// removed: 編集前に除去した行
// inserted: 編集後に追加した行
// ]
// ```
pub(super) struct RowEdit {
    pub(super) index: usize,
    pub(super) removed: Vec<Vec<String>>,
    pub(super) inserted: Vec<Vec<String>>,
}

#[derive(Debug, Clone)]
// ```text
// 責務: [
// ColumnChange: 1 row内の列挿入・削除で除去または追加した値を保持する
// ]
// フィールド: [
// row: 編集対象zero-based row index
// index: 編集対象column index
// removed: 編集前に除去した値
// inserted: 編集後に追加した値
// ]
// ```
pub(super) struct ColumnChange {
    pub(super) row: usize,
    pub(super) index: usize,
    pub(super) removed: Vec<String>,
    pub(super) inserted: Vec<String>,
}

#[derive(Debug, Clone)]
// ```text
// 責務: [
// EditOperation: CSV内容・検証規則に対する編集をundo/redo可能な形で表す
// ]
// 補足: [
// Cells / Rows / Columns: 部分的なcell・構造変更
// Contents: CSV全体の置換
// ValidationRules: session内の検証規則変更
// Batch: transactionに集約した操作列
// ]
// ```
pub(super) enum EditOperation {
    Cells(Vec<CellChange>),
    Rows(RowEdit),
    Columns(Vec<ColumnChange>),
    Contents {
        before: Vec<Vec<String>>,
        after: Vec<Vec<String>>,
    },
    ValidationRules {
        before: BTreeMap<ValidationTarget, ValidationRule>,
        after: BTreeMap<ValidationTarget, ValidationRule>,
    },
    Batch(Vec<EditOperation>),
}

impl EditOperation {
    // ```text
    // 責務: [
    // is_empty: 操作payloadがvariantごとの空・同値条件を満たすか再帰的に判定する
    // ]
    // 処理: [
    // 1: variantごとにpayloadの空・同値条件を調べ、Batchは各操作を再帰確認する
    // ]
    // 補足: [
    // CellsとColumnsは変更vectorの空だけを見て、各要素のbefore/after等は比較しない
    // ]
    // 引数: [
    // self: 判定対象操作
    // ]
    // 戻り値: [
    // bool: 実質的な差分がなければtrue
    // ]
    // ```
    fn is_empty(&self) -> bool {
        match self {
            Self::Cells(changes) => changes.is_empty(),
            Self::Rows(edit) => edit.removed.is_empty() && edit.inserted.is_empty(),
            Self::Columns(changes) => changes.is_empty(),
            Self::Contents { before, after } => before == after,
            Self::ValidationRules { before, after } => before == after,
            Self::Batch(operations) => operations.iter().all(Self::is_empty),
        }
    }

    // ```text
    // 責務: [
    // affects_csv: 操作payloadをCSV変更として扱うか判定する
    // ]
    // 処理: [
    // 1: CSV変更variantのpayloadを調べ、Batchは各操作を再帰確認する
    // ]
    // 引数: [
    // self: 判定対象操作
    // ]
    // 戻り値: [
    // bool: CSVに差分を作る操作が含まれる場合true
    // ]
    // 補足: [
    // ValidationRulesはsession設定のためCSV dirty状態に含めない
    // CellsとColumnsは変更vectorが非空ならCSV変更として扱い、要素内の差分は再比較しない
    // ]
    // ```
    fn affects_csv(&self) -> bool {
        match self {
            Self::Cells(changes) => !changes.is_empty(),
            Self::Rows(edit) => !edit.removed.is_empty() || !edit.inserted.is_empty(),
            Self::Columns(changes) => !changes.is_empty(),
            Self::Contents { before, after } => before != after,
            Self::ValidationRules { .. } => false,
            Self::Batch(operations) => operations.iter().any(Self::affects_csv),
        }
    }

    // ```text
    // 責務: [
    // describe: 操作を履歴一覧用の日本語名と変更件数へ要約する
    // ]
    // 処理: [
    // 1: variantごとに名前を決める。行・列は挿入のみ・削除のみ・両方で名前を変える
    // 2: Batchは各操作の件数を合算し、名前は「まとめた操作」とする
    // ]
    // 引数: [
    // self: 要約対象操作
    // ]
    // 戻り値: [
    // (&'static str, usize): 日本語名と、触れたcell・行・列の数
    // ]
    // ```
    fn describe(&self) -> (&'static str, usize) {
        match self {
            Self::Cells(changes) => ("セルの編集", changes.len()),
            Self::Rows(edit) => match (edit.removed.is_empty(), edit.inserted.is_empty()) {
                (true, _) => ("行の挿入", edit.inserted.len()),
                (false, true) => ("行の削除", edit.removed.len()),
                (false, false) => ("行の置換", edit.inserted.len().max(edit.removed.len())),
            },
            Self::Columns(changes) => {
                // 列の挿入・削除は行ごとに1件ずつ記録されるため、先頭行の幅を列数とする
                let inserted = changes.iter().any(|change| !change.inserted.is_empty());
                let removed = changes.iter().any(|change| !change.removed.is_empty());
                let label = match (removed, inserted) {
                    (false, _) => "列の挿入",
                    (true, false) => "列の削除",
                    (true, true) => "列の置換",
                };
                let width = changes
                    .first()
                    .map_or(0, |change| change.inserted.len().max(change.removed.len()));
                (label, width)
            }
            Self::Contents { before, after } => ("内容の置換", before.len().max(after.len())),
            Self::ValidationRules { before, after } => {
                // 追加・削除・変更された対象の数を数える
                let changed = before
                    .keys()
                    .chain(after.keys().filter(|key| !before.contains_key(*key)))
                    .filter(|key| before.get(*key) != after.get(*key))
                    .count();
                ("入力規則の変更", changed)
            }
            Self::Batch(operations) => (
                "まとめた操作",
                operations
                    .iter()
                    .map(|operation| operation.describe().1)
                    .sum(),
            ),
        }
    }
}

#[derive(Debug, Clone)]
// ```text
// 責務: [
// EditCommand: undo/redo履歴の操作と前後の状態識別子を保持する
// ]
// フィールド: [
// operation: 適用・取消する編集内容
// before_state_id / after_state_id: 全編集状態の識別子
// before_csv_state_id / after_csv_state_id: CSV内容状態の識別子
// calculation: 構造編集に追従したCalculation Bindingの記録。追従していない操作はNone
// ]
// ```
pub(super) struct EditCommand {
    pub(super) operation: EditOperation,
    pub(super) calculation: Option<CalculationFollow>,
    before_state_id: u64,
    after_state_id: u64,
    before_csv_state_id: u64,
    after_csv_state_id: u64,
}

#[derive(Debug, Default)]
// ```text
// 責務: [
// EditHistory: undo/redo履歴、transaction、保存済みCSV状態を管理する
// ]
// フィールド: [
// undo / redo: 確定済みcommand stack
// current_state_id / next_state_id: 全編集の状態識別子
// current_csv_state_id / saved_csv_state_id / next_csv_state_id: CSV dirty判定用状態識別子
// transaction: 未確定操作列。transaction中はcommit時に一commandへ集約する
// ]
// ```
pub(super) struct EditHistory {
    revision: u64,
    undo: Vec<EditCommand>,
    redo: Vec<EditCommand>,
    current_state_id: u64,
    next_state_id: u64,
    current_csv_state_id: u64,
    saved_csv_state_id: u64,
    next_csv_state_id: u64,
    transaction: Option<Vec<EditOperation>>,
}

impl EditHistory {
    pub(super) fn revision(&self) -> u64 {
        self.revision
    }

    pub(super) fn restore_revision_after(&mut self, previous: u64) {
        self.revision = previous.saturating_add(1);
    }

    pub(super) fn advance_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    // ```text
    // 責務: [
    // is_dirty: 保存済みCSV状態との相違またはtransaction内のCSV変更操作を判定する
    // ]
    // 処理: [
    // 1: 現在と保存済みCSV状態IDを比較する
    // 2: active transaction内にCSV変更として扱う操作があればdirtyとする
    // ]
    // 引数: [
    // self: 履歴状態
    // ]
    // 戻り値: [
    // bool: 保存済み状態とCSV状態IDが異なるかtransactionにCSV変更操作があればtrue
    // ]
    // ```
    pub(super) fn is_dirty(&self) -> bool {
        self.current_csv_state_id != self.saved_csv_state_id
            || self.transaction.as_ref().is_some_and(|operations| {
                operations
                    .iter()
                    .any(|operation| !operation.is_empty() && operation.affects_csv())
            })
    }

    // ```text
    // 責務: [
    // can_undo: transaction外に取消可能commandがあるか判定する
    // ]
    // 処理: [
    // 1: transactionの有無とundo stackを確認する
    // ]
    // 引数: [
    // self: 履歴状態
    // ]
    // 戻り値: [
    // bool: transactionがなくundo stackが空でなければtrue
    // ]
    // ```
    pub(super) fn can_undo(&self) -> bool {
        self.transaction.is_none() && !self.undo.is_empty()
    }

    // ```text
    // 責務: [
    // can_redo: transaction外に再適用可能commandがあるか判定する
    // ]
    // 処理: [
    // 1: transactionの有無とredo stackを確認する
    // ]
    // 引数: [
    // self: 履歴状態
    // ]
    // 戻り値: [
    // bool: transactionがなくredo stackが空でなければtrue
    // ]
    // ```
    pub(super) fn can_redo(&self) -> bool {
        self.transaction.is_none() && !self.redo.is_empty()
    }

    // ```text
    // 責務: [
    // record: 空操作を除き、transactionまたはundo履歴へ操作を記録する
    // ]
    // 処理: [
    // 1: is_emptyがtrueの操作を無視する
    // 2: active transactionへ追加するか、確定commandとして記録する
    // ]
    // 引数: [
    // self: 変更対象履歴
    // operation: 記録する編集操作
    // ]
    // 戻り値: [unit]
    // 副作用: [
    // transaction外で記録するとredo履歴を破棄する
    // ]
    // ```
    pub(super) fn record(&mut self, operation: EditOperation) {
        self.advance_revision();
        if operation.is_empty() {
            return;
        }

        if let Some(transaction) = &mut self.transaction {
            transaction.push(operation);
            return;
        }

        self.record_committed(operation);
    }

    // ```text
    // 責務: [
    // begin_transaction: 操作集約用transactionを開始する
    // ]
    // 処理: [
    // 1: 開始済みならfalse、未開始なら空の操作列を作りtrueを返す
    // ]
    // 引数: [
    // self: 変更対象履歴
    // ]
    // 戻り値: [
    // bool: transactionが未開始ならtrue、既に開始済みならfalse
    // ]
    // ```
    pub(super) fn begin_transaction(&mut self) -> bool {
        if self.transaction.is_some() {
            return false;
        }
        self.transaction = Some(Vec::new());
        true
    }

    // ```text
    // 責務: [
    // commit_transaction: transaction内の有効操作を1つのBatch commandとして確定する
    // ]
    // 処理: [
    // 1: active操作列を取り出して空操作を除く
    // 2: 残った操作があればBatch commandとして記録する
    // ]
    // 引数: [
    // self: 変更対象履歴
    // ]
    // 戻り値: [
    // bool: active transactionを閉じた場合true、開始されていなければfalse
    // ]
    // ```
    pub(super) fn commit_transaction(&mut self) -> bool {
        let Some(operations) = self.transaction.take() else {
            return false;
        };
        let non_empty = operations
            .into_iter()
            .filter(|operation| !operation.is_empty())
            .collect::<Vec<_>>();
        if !non_empty.is_empty() {
            self.record_committed(EditOperation::Batch(non_empty));
        }
        true
    }

    // ```text
    // 責務: [
    // take_transaction: active transactionを履歴から取り出す
    // ]
    // 処理: [
    // 1: transaction欄をtakeして返す
    // ]
    // 引数: [
    // self: 変更対象履歴
    // ]
    // 戻り値: [
    // Option<Vec<EditOperation>>: 取り出した操作列。transactionがなければNone
    // ]
    // ```
    pub(super) fn take_transaction(&mut self) -> Option<Vec<EditOperation>> {
        self.transaction.take()
    }

    // ```text
    // 責務: [
    // restore_transaction: rollback等で一時退避した操作列をactive transactionへ戻す
    // ]
    // 処理: [
    // 1: 指定された操作列をtransaction欄へ設定する
    // ]
    // 引数: [
    // self: 変更対象履歴
    // operations: 復元する操作列
    // ]
    // 戻り値: [unit]
    // ```
    pub(super) fn restore_transaction(&mut self, operations: Vec<EditOperation>) {
        self.transaction = Some(operations);
    }

    // ```text
    // 責務: [
    // transaction_active: transactionが開始中かを返す
    // ]
    // 処理: [
    // 1: transaction欄がSomeかどうかを返す
    // ]
    // 引数: [
    // self: 履歴状態
    // ]
    // 戻り値: [
    // bool: 操作列を集約中ならtrue
    // ]
    // ```
    pub(super) fn transaction_active(&self) -> bool {
        self.transaction.is_some()
    }

    // ```text
    // 責務: [
    // record_committed: 編集を新しいcommandとして確定し、状態IDとstackを更新する
    // ]
    // 処理: [
    // 1: CSV変更ならCSV状態IDを進め、全編集状態IDを進める
    // 2: commandをundoへ積み、redo stackを破棄する
    // ]
    // 引数: [
    // self: 変更対象履歴
    // operation: 確定する編集操作
    // ]
    // 戻り値: [unit]
    // 副作用: [
    // CSV変更時にCSV状態IDを進め、undoへ追加してredoを破棄する
    // ]
    // ```
    fn record_committed(&mut self, operation: EditOperation) {
        let before_csv_state_id = self.current_csv_state_id;
        if operation.affects_csv() {
            self.next_csv_state_id = self.next_csv_state_id.saturating_add(1);
            self.current_csv_state_id = self.next_csv_state_id;
        }
        self.next_state_id = self.next_state_id.saturating_add(1);
        let command = EditCommand {
            operation,
            calculation: None,
            before_state_id: self.current_state_id,
            after_state_id: self.next_state_id,
            before_csv_state_id,
            after_csv_state_id: self.current_csv_state_id,
        };
        self.current_state_id = command.after_state_id;
        self.undo.push(command);
        if self.undo.len() > MAX_UNDO_COMMANDS {
            let excess = self.undo.len() - MAX_UNDO_COMMANDS;
            self.undo.drain(0..excess);
        }
        self.redo.clear();
    }

    // {
    //   "責務": { "top_state_id": "直近の取消可能commandの状態IDを返す" },
    //   "処理": ["undo stack末尾の変更後状態IDを読む"],
    //   "引数": { "self": "履歴状態" },
    //   "戻り値": { "state_id": "状態ID。commandがなければNone" }
    // }
    pub(super) fn top_state_id(&self) -> Option<u64> {
        self.undo.last().map(|command| command.after_state_id)
    }

    // {
    //   "責務": { "attach_calculation": "直近commandへBinding追従の記録を結び付ける" },
    //   "処理": ["undo stack末尾のcommandへ記録を保存する"],
    //   "引数": { "follow": "追従の記録" },
    //   "戻り値": []
    // }
    pub(super) fn attach_calculation(&mut self, follow: CalculationFollow) {
        if let Some(command) = self.undo.last_mut() {
            command.calculation = Some(follow);
        }
    }

    // ```text
    // 責務: [
    // take_undo: undo stackから直近commandを一時的に取り出す
    // ]
    // 処理: [
    // 1: undo stackからpopして返す
    // ]
    // 引数: [
    // self: 変更対象履歴
    // ]
    // 戻り値: [
    // Option<EditCommand>: 直近command。stackが空ならNone
    // ]
    // ```
    pub(super) fn take_undo(&mut self) -> Option<EditCommand> {
        self.undo.pop()
    }

    // ```text
    // 責務: [
    // commit_undo: 適用済みundoを確定して状態を戻し、commandをredoへ移す
    // ]
    // 処理: [
    // 1: commandの変更前state IDへ戻し、redo stackへ積む
    // ]
    // 引数: [
    // self: 変更対象履歴
    // command: undoしたcommand
    // ]
    // 戻り値: [unit]
    // ```
    pub(super) fn commit_undo(&mut self, command: EditCommand) {
        self.current_state_id = command.before_state_id;
        self.current_csv_state_id = command.before_csv_state_id;
        self.redo.push(command);
    }

    // ```text
    // 責務: [
    // restore_undo: undo適用が失敗したcommandをundo stackへ戻す
    // ]
    // 処理: [
    // 1: commandをundo stackへ再度積む
    // ]
    // 引数: [
    // self: 変更対象履歴
    // command: 適用前へ戻すcommand
    // ]
    // 戻り値: [unit]
    // ```
    pub(super) fn restore_undo(&mut self, command: EditCommand) {
        self.undo.push(command);
    }

    // ```text
    // 責務: [
    // take_redo: redo stackから直近commandを一時的に取り出す
    // ]
    // 処理: [
    // 1: redo stackからpopして返す
    // ]
    // 引数: [
    // self: 変更対象履歴
    // ]
    // 戻り値: [
    // Option<EditCommand>: 直近command。stackが空ならNone
    // ]
    // ```
    pub(super) fn take_redo(&mut self) -> Option<EditCommand> {
        self.redo.pop()
    }

    // ```text
    // 責務: [
    // commit_redo: 適用済みredoを確定して状態を進め、commandをundoへ移す
    // ]
    // 処理: [
    // 1: commandの変更後state IDへ進め、undo stackへ積む
    // ]
    // 引数: [
    // self: 変更対象履歴
    // command: 再適用したcommand
    // ]
    // 戻り値: [unit]
    // ```
    pub(super) fn commit_redo(&mut self, command: EditCommand) {
        self.current_state_id = command.after_state_id;
        self.current_csv_state_id = command.after_csv_state_id;
        self.undo.push(command);
    }

    // ```text
    // 責務: [
    // restore_redo: redo適用が失敗したcommandをredo stackへ戻す
    // ]
    // 処理: [
    // 1: commandをredo stackへ再度積む
    // ]
    // 引数: [
    // self: 変更対象履歴
    // command: 適用前へ戻すcommand
    // ]
    // 戻り値: [unit]
    // ```
    pub(super) fn restore_redo(&mut self, command: EditCommand) {
        self.redo.push(command);
    }

    // ```text
    // 責務: [
    // entries: undo履歴を新しい順の一覧へ要約する
    // ]
    // 処理: [
    // 1: undo stackを末尾から辿り、末尾をposition 0として順に増やす
    // 2: 各commandを日本語名と変更件数へ要約する
    // ]
    // 引数: [
    // self: 履歴状態
    // ]
    // 戻り値: [
    // Vec<HistoryEntry>: 新しい順の一覧。履歴は変更しない
    // ]
    // ```
    pub(super) fn entries(&self) -> Vec<HistoryEntry> {
        self.undo
            .iter()
            .rev()
            .enumerate()
            .map(|(position, command)| {
                let (label, changed_count) = command.operation.describe();
                HistoryEntry {
                    position,
                    label,
                    changed_count,
                }
            })
            .collect()
    }

    // ```text
    // 責務: [
    // redo_entries: redo履歴を新しい順の一覧へ要約する
    // ]
    // 処理: [
    // 1: redo stackを末尾（最も近い操作）から辿り、末尾をposition 1として順に増やす
    // 2: 各commandを日本語名と変更件数へ要約し、positionに必要なredo回数を入れる
    // ]
    // 引数: [
    // self: 履歴状態
    // ]
    // 戻り値: [
    // Vec<HistoryEntry>: 現在位置に近い順の一覧。positionは、その操作の直後の状態へ進むのに必要なredo回数
    // ]
    // ```
    pub(super) fn redo_entries(&self) -> Vec<HistoryEntry> {
        self.redo
            .iter()
            .rev()
            .enumerate()
            .map(|(index, command)| {
                let (label, changed_count) = command.operation.describe();
                HistoryEntry {
                    position: index + 1,
                    label,
                    changed_count,
                }
            })
            .collect()
    }

    // ```text
    // 責務: [
    // mark_saved: 現在のCSV状態IDを保存済み状態として記録する
    // ]
    // 処理: [
    // 1: current CSV state IDをsaved state IDへ設定する
    // ]
    // 引数: [
    // self: 変更対象履歴
    // ]
    // 戻り値: [unit]
    // ```
    pub(super) fn mark_saved(&mut self) {
        self.saved_csv_state_id = self.current_csv_state_id;
    }
}

#[cfg(test)]
mod memory_bound_tests {
    use super::*;

    fn contents_change(index: usize) -> EditOperation {
        EditOperation::Contents {
            before: vec![vec![format!("before-{index}")]],
            after: vec![vec![format!("after-{index}")]],
        }
    }

    #[test]
    fn committed_history_is_bounded() {
        let mut history = EditHistory::default();

        for index in 0..(MAX_UNDO_COMMANDS + 32) {
            history.record(contents_change(index));
        }

        assert_eq!(history.undo.len(), MAX_UNDO_COMMANDS);
        assert!(history.can_undo());
        assert_eq!(
            history.undo.last().map(|command| command.after_state_id),
            Some((MAX_UNDO_COMMANDS + 32) as u64)
        );
    }
}

#[cfg(test)]
mod restore_tests;
