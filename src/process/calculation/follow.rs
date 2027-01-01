//! 構造編集とUndo/Redoに合わせてBindingを追従させ、戻せない変化を履歴用に保持する。

use super::CalculationEngine;
use super::structure::{StructureEdit, StructureEditReport};
use super::types::{CalculationBinding, CalculationError, CalculationResult, CalculationStatus};

/*
{
  "責務": { "LostBinding": "逆向きの構造編集だけでは戻せないBindingの変化を保持する" },
  "フィールド": { "before": "編集前のBinding", "after": "編集後のBinding。取り除いた場合はNone" }
}
*/
#[derive(Debug, Clone)]
struct LostBinding {
    before: CalculationBinding,
    after: Option<CalculationBinding>,
}

/*
{
  "責務": { "CalculationFollow": "履歴commandに紐づく構造編集と、直前の適用で失われたBindingを保持する" },
  "フィールド": { "edit": "順方向の構造編集", "lost": "次に逆向きへ適用するときに戻すBinding" }
}
*/
#[derive(Debug, Clone)]
pub(in crate::process) struct CalculationFollow {
    edit: StructureEdit,
    lost: Vec<LostBinding>,
}

/*
{
  "責務": { "same_rule": "revisionを除いて2つのBindingが同じ規則か判定する" },
  "処理": ["ID・target・式・triggerを比較する"],
  "引数": { "left": "比較するBinding", "right": "比較するBinding" },
  "戻り値": { "same": "同じ規則ならtrue" }
}
*/
fn same_rule(left: &CalculationBinding, right: &CalculationBinding) -> bool {
    left.id == right.id
        && left.target == right.target
        && left.expression == right.expression
        && left.trigger == right.trigger
}

impl CalculationEngine {
    /*
    {
      "責務": { "has_same_rules": "2つのengineが同じBinding規則を持つか判定する" },
      "処理": ["件数と各規則を比較し、derived resultは無視する"],
      "引数": { "other": "比較先engine" },
      "戻り値": { "same": "規則が同じならtrue" }
    }
    */
    #[cfg(any(test, feature = "gui"))]
    pub(crate) fn has_same_rules(&self, other: &Self) -> bool {
        self.bindings.len() == other.bindings.len()
            && self
                .bindings
                .values()
                .zip(other.bindings.values())
                .all(|(left, right)| same_rule(left, right))
    }

    /*
    {
      "責務": { "follow_new_edit": "新しい構造編集をengineへ適用して履歴用の記録を作る" },
      "処理": ["構造編集を適用し、戻せない変化を記録する"],
      "引数": { "edit": "documentへ適用済みの構造編集" },
      "戻り値": { "report": "付け替え結果", "follow": "履歴へ保持する記録" },
      "エラー": { "CalculationError": "revisionがoverflowする場合" }
    }
    */
    pub(in crate::process) fn follow_new_edit(
        &mut self,
        edit: StructureEdit,
    ) -> Result<(StructureEditReport, CalculationFollow), CalculationError> {
        let (report, lost) = self.apply_tracking_losses(edit)?;
        Ok((report, CalculationFollow { edit, lost }))
    }

    /*
    {
      "責務": { "replay_follow": "Undo/Redoに合わせて構造編集を再適用し、失われたBindingを戻す" },
      "処理": ["Undoなら逆向き、Redoなら順方向の編集を適用する", "直前の適用で失ったBindingを戻す", "今回失った分を次の反転用に記録する"],
      "引数": { "follow": "履歴commandの記録", "undo": "Undoならtrue" },
      "戻り値": [],
      "エラー": { "CalculationError": "revisionがoverflowする場合" }
    }
    */
    pub(in crate::process) fn replay_follow(
        &mut self,
        follow: &mut CalculationFollow,
        undo: bool,
    ) -> Result<(), CalculationError> {
        let edit = if undo {
            follow.edit.inverse()
        } else {
            follow.edit
        };
        let (_, lost) = self.apply_tracking_losses(edit)?;
        let previous = std::mem::replace(&mut follow.lost, lost);
        self.restore_lost(previous, edit)
    }

    /*
    {
      "責務": { "apply_tracking_losses": "構造編集を適用し、逆向きの編集で戻らないBindingを集める" },
      "処理": ["適用前の規則を控える", "構造編集を適用する", "逆写像しても元に戻らない規則を記録する"],
      "引数": { "edit": "適用する構造編集" },
      "戻り値": { "report": "付け替え結果", "lost": "戻せない変化の一覧" },
      "エラー": { "CalculationError": "revisionがoverflowする場合" }
    }
    */
    fn apply_tracking_losses(
        &mut self,
        edit: StructureEdit,
    ) -> Result<(StructureEditReport, Vec<LostBinding>), CalculationError> {
        let before = self.bindings.values().cloned().collect::<Vec<_>>();
        let report = self.apply_structure_edit(edit)?;
        let mut lost = Vec::new();
        for before in before {
            let after = edit.map_binding(&before)?;
            let restored = match &after {
                Some(after) => edit.inverse().map_binding(after)?,
                None => None,
            };
            if !restored.is_some_and(|restored| same_rule(&restored, &before)) {
                lost.push(LostBinding { before, after });
            }
        }
        Ok((report, lost))
    }

    /*
    {
      "責務": { "restore_lost": "失われたBindingを、利用者がその後変更していない場合だけ元へ戻す" },
      "処理": ["現在の規則が記録時のままのBindingを取り除く", "空いているIDとtargetへ元の規則を戻し再計算待ちにする", "indexを作り直す"],
      "引数": { "lost": "直前の適用で失った規則", "edit": "今回適用した構造編集" },
      "戻り値": [],
      "エラー": { "CalculationError": "IDを作れない場合" }
    }
    */
    fn restore_lost(
        &mut self,
        lost: Vec<LostBinding>,
        edit: StructureEdit,
    ) -> Result<(), CalculationError> {
        let mut restorable = Vec::new();
        for entry in lost {
            let Some(after) = entry.after else {
                restorable.push(entry.before);
                continue;
            };
            let Some(expected) = edit.map_binding(&after)? else {
                continue;
            };
            // 解除や再設定をされた規則は、利用者の操作を優先して戻さない。
            if self
                .bindings
                .get(&expected.id)
                .is_some_and(|current| same_rule(current, &expected))
            {
                self.bindings.remove(&expected.id);
                self.results.remove(&expected.id);
                restorable.push(entry.before);
            }
        }
        for mut binding in restorable {
            let occupied = self.bindings.contains_key(&binding.id)
                || self
                    .bindings
                    .values()
                    .any(|other| other.target == binding.target);
            if occupied {
                continue;
            }
            binding.revision = self.binding_revision;
            self.results.insert(
                binding.id.clone(),
                CalculationResult {
                    value: None,
                    status: CalculationStatus::Pending,
                    binding_revision: self.binding_revision,
                    derived_revision: self.derived_revision,
                    dependencies: Vec::new(),
                },
            );
            self.bindings.insert(binding.id.clone(), binding);
        }
        self.rebuild_indexes();
        Ok(())
    }
}
