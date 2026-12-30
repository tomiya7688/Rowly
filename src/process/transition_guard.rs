//! sessionを捨てる操作と保存先を変える操作の可否を、1か所で判定するCommand層の入口。
//! GUI・CLI・DSLは未保存判定・上書き確認・backing変更の判定を独自に書かず、ここを呼ぶ。

use std::path::{Path, PathBuf};

use super::document::is_same_file;
use super::{CsvDocument, DocumentError};
use crate::project_session::{ProjectSession, ProjectSessionError};

// {
//   "責務": { "SessionFlags": "document本体に現れないsessionの作業状態を渡す" },
//   "フィールド": { "unapplied_code": "未適用のCSV text変更があるか", "unsaved_calculations": "未保存の計算定義があるか" }
// }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionFlags {
    pub unapplied_code: bool,
    pub unsaved_calculations: bool,
}

// {
//   "責務": { "TransitionRequest": "判定する操作の種類を表す" },
//   "フィールド": { "Discard": "現在のsessionを捨てる（New・Open・source切替など）", "SaveAs": "保存先を付け替えて保存する", "SaveCopy": "コピーだけを保存する", "target": "保存先", "overwrite": "利用者が上書きを確認済みか" }
// }
#[derive(Clone, Copy, Debug)]
pub enum TransitionRequest<'a> {
    Discard,
    SaveAs { target: &'a Path, overwrite: bool },
    SaveCopy { target: &'a Path, overwrite: bool },
}

// {
//   "責務": { "PendingItem": "利用者の確認が必要な項目を表す" },
//   "フィールド": { "UnsavedCsv": "未保存のCSV編集", "UnappliedCode": "未適用のCSV text", "UnsavedCalculations": "未保存の計算定義", "ExistingDestination": "上書きされる既存file" }
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingItem {
    UnsavedCsv,
    UnappliedCode,
    UnsavedCalculations,
    ExistingDestination(PathBuf),
}

// {
//   "責務": { "BlockReason": "確認を得ても進めない理由を表す" },
//   "フィールド": { "Conflicts": "未解決の外部変更競合", "UnappliedCode": "未適用textを保存に含められない", "EmptyPath": "保存先が空", "SameFileAsBacking": "コピー先が現在の保存先と同じ", "NoDocument": "保存するdocumentが無い" }
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockReason {
    Conflicts,
    UnappliedCode,
    EmptyPath,
    SameFileAsBacking,
    NoDocument,
}

// {
//   "責務": { "TransitionDecision": "Transition Guardの判定結果を表す" },
//   "フィールド": { "Clean": "そのまま実行してよい", "NeedsConfirmation": "示した項目の確認が必要", "Blocked": "確認でも進めない" }
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransitionDecision {
    Clean,
    NeedsConfirmation(Vec<PendingItem>),
    Blocked(BlockReason),
}

// {
//   "責務": { "transition_guard": "未保存判定・上書き確認・backing変更の可否を1か所で判定する" },
//   "処理": ["Discardは競合があれば拒否し、未保存の項目を列挙する", "保存系は対象と保存先を検査し、別の既存fileなら上書き確認を求める"],
//   "引数": { "document": "現在のdocument", "flags": "documentに現れない作業状態", "request": "判定する操作" },
//   "戻り値": { "decision": "Clean・NeedsConfirmation・Blockedのいずれか" },
//   "補足": ["sessionとfileには一切触れない"]
// }
pub fn transition_guard(
    document: Option<&CsvDocument>,
    flags: SessionFlags,
    request: TransitionRequest<'_>,
) -> TransitionDecision {
    let (target, overwrite, copy) = match request {
        TransitionRequest::Discard => return discard_decision(document, flags),
        TransitionRequest::SaveAs { target, overwrite } => (target, overwrite, false),
        TransitionRequest::SaveCopy { target, overwrite } => (target, overwrite, true),
    };
    let Some(document) = document else {
        return TransitionDecision::Blocked(BlockReason::NoDocument);
    };
    if document.has_unresolved_conflicts() {
        return TransitionDecision::Blocked(BlockReason::Conflicts);
    }
    if flags.unapplied_code {
        return TransitionDecision::Blocked(BlockReason::UnappliedCode);
    }
    if target.as_os_str().is_empty() {
        return TransitionDecision::Blocked(BlockReason::EmptyPath);
    }
    let same = document
        .backing_path()
        .is_some_and(|backing| is_same_file(backing, target));
    if same {
        // 同じ実体へのSave Asは通常のsaveと同じ扱い（backingは変わらない）
        return if copy {
            TransitionDecision::Blocked(BlockReason::SameFileAsBacking)
        } else {
            TransitionDecision::Clean
        };
    }
    // dangling symlinkも「何かある」とみなす
    if !overwrite && std::fs::symlink_metadata(target).is_ok() {
        return TransitionDecision::NeedsConfirmation(vec![PendingItem::ExistingDestination(
            target.to_path_buf(),
        )]);
    }
    TransitionDecision::Clean
}

// {
//   "責務": { "discard_decision": "現在のsessionを捨ててよいか判定する" },
//   "処理": ["外部変更の競合があれば拒否する", "未保存のCSV・text・計算定義を列挙する"],
//   "引数": { "document": "現在のdocument", "flags": "documentに現れない作業状態" },
//   "戻り値": { "decision": "判定結果" }
// }
fn discard_decision(document: Option<&CsvDocument>, flags: SessionFlags) -> TransitionDecision {
    if document.is_some_and(CsvDocument::has_unresolved_conflicts) {
        return TransitionDecision::Blocked(BlockReason::Conflicts);
    }
    let pending: Vec<PendingItem> = [
        (
            document.is_some_and(CsvDocument::is_dirty),
            PendingItem::UnsavedCsv,
        ),
        (flags.unapplied_code, PendingItem::UnappliedCode),
        (flags.unsaved_calculations, PendingItem::UnsavedCalculations),
    ]
    .into_iter()
    .filter_map(|(present, item)| present.then_some(item))
    .collect();
    if pending.is_empty() {
        TransitionDecision::Clean
    } else {
        TransitionDecision::NeedsConfirmation(pending)
    }
}

// {
//   "責務": { "save_as": "Guardを通してからfile.save_asを実行する" },
//   "処理": ["Guardで判定する", "Cleanのとき、現在のbackingと同じ実体ならsave、それ以外はsave_asを呼ぶ"],
//   "引数": { "document": "保存するdocument", "flags": "作業状態", "target": "保存先", "overwrite": "上書き確認済みか" },
//   "戻り値": { "decision": "Cleanなら保存済み。それ以外は何も書いていない" },
//   "エラー": { "DocumentError": "書き込みに失敗した" }
// }
pub fn save_as(
    document: &mut CsvDocument,
    flags: SessionFlags,
    target: &Path,
    overwrite: bool,
) -> Result<TransitionDecision, DocumentError> {
    let decision = transition_guard(
        Some(document),
        flags,
        TransitionRequest::SaveAs { target, overwrite },
    );
    if decision == TransitionDecision::Clean {
        let same = document
            .backing_path()
            .is_some_and(|backing| is_same_file(backing, target));
        if same {
            document.save()?;
        } else {
            document.save_as(target)?;
        }
    }
    Ok(decision)
}

// {
//   "責務": { "save_as_project_source": "Guardを通してからproject sourceのfile.save_asを実行する" },
//   "処理": ["Guardで判定する", "現在のbackingと同じ実体ならsaveする", "project外ならsave_copyでexportし、projectは変えない", "project内ならCSVの保存とmanifestの参照更新をまとめて行う"],
//   "引数": { "session": "開いているproject", "source_id": "documentのsource id", "document": "保存するdocument", "flags": "作業状態", "target": "保存先", "overwrite": "上書き確認済みか" },
//   "戻り値": { "decision": "Cleanなら保存済み。それ以外は何も書いていない", "exported": "project外へのコピーだけを書いたらtrue" },
//   "エラー": { "ProjectSessionError": "CSVまたはprojectの書き込みに失敗した。両方とも変更前のまま" }
// }
pub fn save_as_project_source(
    session: &mut ProjectSession,
    source_id: &str,
    document: &mut CsvDocument,
    flags: SessionFlags,
    target: &Path,
    overwrite: bool,
) -> Result<(TransitionDecision, bool), ProjectSessionError> {
    if crate::process::document::is_same_file(session.backing_path(), target)
        || crate::process::document::is_same_file(session.manifest_path(), target)
    {
        return Ok((
            TransitionDecision::Blocked(BlockReason::SameFileAsBacking),
            false,
        ));
    }
    let decision = transition_guard(
        Some(document),
        flags,
        TransitionRequest::SaveAs { target, overwrite },
    );
    if decision == TransitionDecision::Clean {
        let same = document
            .backing_path()
            .is_some_and(|backing| is_same_file(backing, target));
        if same {
            document.save()?;
        } else if session.source_reference(target).is_none() {
            // project外はexport。backingもmanifestも変えない
            let decision = save_copy(document, flags, target, overwrite)?;
            return Ok((decision, true));
        } else {
            session.save_source_as(source_id, document, target)?;
        }
    }
    Ok((decision, false))
}

// {
//   "責務": { "save_copy": "Guardを通してからfile.save_copyを実行する" },
//   "処理": ["Guardで判定し、Cleanのときだけコピーを書く"],
//   "引数": { "document": "コピー元", "flags": "作業状態", "target": "保存先", "overwrite": "上書き確認済みか" },
//   "戻り値": { "decision": "Cleanなら保存済み。それ以外は何も書いていない" },
//   "エラー": { "DocumentError": "書き込みに失敗した" }
// }
pub fn save_copy(
    document: &CsvDocument,
    flags: SessionFlags,
    target: &Path,
    overwrite: bool,
) -> Result<TransitionDecision, DocumentError> {
    let decision = transition_guard(
        Some(document),
        flags,
        TransitionRequest::SaveCopy { target, overwrite },
    );
    if decision == TransitionDecision::Clean {
        document.save_copy(target)?;
    }
    Ok(decision)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::project::{ProjectScripts, ProjectSource, RowlyProject, SourceKind};

    // {
    //   "責務": { "discard_has_three_outcomes": "破棄判定の確認要否を確認する" },
    //   "処理": ["clean・編集済み・未適用textの状態を判定する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn discard_has_three_outcomes() {
        let mut document = CsvDocument::new_unassigned(vec![vec![String::new()]]);
        let flags = SessionFlags::default();
        let discard = TransitionRequest::Discard;
        assert_eq!(
            transition_guard(Some(&document), flags, discard),
            TransitionDecision::Clean
        );
        document.set_cell(0, 0, "x".to_owned()).unwrap();
        let unapplied = SessionFlags {
            unapplied_code: true,
            ..flags
        };
        assert_eq!(
            transition_guard(Some(&document), unapplied, discard),
            TransitionDecision::NeedsConfirmation(vec![
                PendingItem::UnsavedCsv,
                PendingItem::UnappliedCode
            ])
        );
    }

    // {
    //   "責務": { "conflicts_block_discard": "未解決の競合があると破棄がBlockedになることを確認する" },
    //   "処理": ["編集した行を外部で削除して競合を作り、判定する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn conflicts_block_discard() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("data.csv");
        fs::write(&path, "h\na\n").unwrap();
        let mut document = CsvDocument::open(&path).unwrap();
        document.set_cell(1, 0, "local".to_owned()).unwrap();
        // localが編集した行をdisk側が削除して競合にする
        fs::write(&path, "h\n").unwrap();
        document.refresh_if_external_change().unwrap();
        assert_eq!(
            transition_guard(
                Some(&document),
                SessionFlags::default(),
                TransitionRequest::Discard
            ),
            TransitionDecision::Blocked(BlockReason::Conflicts)
        );
    }

    // {
    //   "責務": { "save_commands_require_overwrite_and_keep_backing_rules": "上書き確認とbacking変更の規則を確認する" },
    //   "処理": ["既存fileへのSave As/Save Copy、同じbackingへの保存を順に検査する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn save_commands_require_overwrite_and_keep_backing_rules() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("data.csv");
        let other = directory.path().join("other.csv");
        fs::write(&other, "keep\n").unwrap();
        let mut document = CsvDocument::create(&path, vec![vec!["a".to_owned()]]).unwrap();
        let flags = SessionFlags::default();
        let existing =
            TransitionDecision::NeedsConfirmation(vec![PendingItem::ExistingDestination(
                other.clone(),
            )]);
        assert_eq!(
            save_as(&mut document, flags, &other, false).unwrap(),
            existing
        );
        assert_eq!(
            save_copy(&document, flags, &other, false).unwrap(),
            existing
        );
        assert_eq!(fs::read_to_string(&other).unwrap(), "keep\n");
        assert_eq!(
            save_copy(&document, flags, &path, true).unwrap(),
            TransitionDecision::Blocked(BlockReason::SameFileAsBacking)
        );
        assert_eq!(
            save_as(&mut document, flags, &path, false).unwrap(),
            TransitionDecision::Clean
        );
        assert_eq!(
            save_as(&mut document, flags, &other, true).unwrap(),
            TransitionDecision::Clean
        );
        assert_eq!(document.backing_path(), Some(other.as_path()));
    }

    // {
    //   "責務": { "project_fixture": "source 1件のprojectとそのdocumentを作る" },
    //   "処理": ["CSVとmanifestを書き、sessionからsourceを開く"],
    //   "引数": { "root": "project directory" },
    //   "戻り値": { "session": "project session", "document": "sourceのdocument" }
    // }
    fn project_fixture(root: &Path) -> (ProjectSession, CsvDocument) {
        fs::write(root.join("data.csv"), "h\na\n").unwrap();
        let project = RowlyProject {
            name: "Rebind".into(),
            sources: vec![ProjectSource {
                id: "data".into(),
                kind: SourceKind::File,
                path: "data.csv".into(),
                recursive: false,
                search_root: None,
                schema: None,
            }],
            scripts: ProjectScripts {
                init: "scripts/init.rly".into(),
                generated: "scripts/generated.rly".into(),
                user: "scripts/user.rly".into(),
                macros: "scripts/macros".into(),
            },
            history: "history".into(),
        };
        let manifest = root.join("project.rwprj");
        project.save(&manifest).unwrap();
        let session = ProjectSession::open(&manifest).unwrap();
        let document = CsvDocument::open(root.join("data.csv")).unwrap();
        (session, document)
    }

    // {
    //   "責務": { "project_save_as_rebinds_source": "project sourceのSave Asが許可され参照が付け替わることを確認する" },
    //   "処理": ["別名保存し、manifestを読み直して確認する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn project_save_as_rebinds_source() {
        let directory = tempfile::tempdir().unwrap();
        let (mut session, mut document) = project_fixture(directory.path());
        let target = directory.path().join("renamed.csv");
        let decision = save_as_project_source(
            &mut session,
            "data",
            &mut document,
            SessionFlags::default(),
            &target,
            false,
        )
        .unwrap();
        assert_eq!(decision, (TransitionDecision::Clean, false));
        assert!(
            document
                .backing_path()
                .is_some_and(|path| is_same_file(path, &target))
        );
        let saved = RowlyProject::load(session.manifest_path()).unwrap();
        assert_eq!(saved.sources[0].path, PathBuf::from("renamed.csv"));
        assert_eq!(fs::read_to_string(&target).unwrap(), "h\na\n");
    }

    // {
    //   "責務": { "project_save_as_outside_exports": "project外へのSave AsとSave Copyがprojectを変えないことを確認する" },
    //   "処理": ["`..`を含むproject外へSave Asする", "Save Copyも実行し、manifest・backing・参照を確認する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn project_save_as_outside_exports() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        fs::create_dir(&root).unwrap();
        let (mut session, mut document) = project_fixture(&root);
        let source = root.join("data.csv");
        let before = fs::read(session.manifest_path()).unwrap();
        let target = root.join("..").join("exported.csv");
        let decision = save_as_project_source(
            &mut session,
            "data",
            &mut document,
            SessionFlags::default(),
            &target,
            false,
        )
        .unwrap();
        assert_eq!(decision, (TransitionDecision::Clean, true));
        let copy = directory.path().join("copy.csv");
        assert_eq!(
            save_copy(&document, SessionFlags::default(), &copy, false).unwrap(),
            TransitionDecision::Clean
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "h\na\n");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "h\na\n");
        assert_eq!(fs::read(session.manifest_path()).unwrap(), before);
        assert_eq!(document.backing_path(), Some(source.as_path()));
        assert_eq!(session.project().sources[0].path, PathBuf::from("data.csv"));
        assert!(!session.is_dirty());
    }

    // {
    //   "責務": { "project_write_failure_changes_nothing": "projectの書き込み失敗時に何も変わらないことを確認する" },
    //   "処理": ["manifestの位置をdirectoryにして失敗させ、CSV・参照・backingを確認する"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn project_write_failure_changes_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let (mut session, mut document) = project_fixture(directory.path());
        let source = directory.path().join("data.csv");
        let existing = directory.path().join("existing.csv");
        fs::write(&existing, "keep\n").unwrap();
        let manifest = directory.path().join("project.rwprj");
        fs::remove_file(&manifest).unwrap();
        fs::create_dir(&manifest).unwrap();
        for target in [existing.clone(), directory.path().join("new.csv")] {
            let result = save_as_project_source(
                &mut session,
                "data",
                &mut document,
                SessionFlags::default(),
                &target,
                true,
            );
            assert!(result.is_err());
        }
        assert_eq!(fs::read_to_string(&existing).unwrap(), "keep\n");
        assert!(!directory.path().join("new.csv").exists());
        assert_eq!(document.backing_path(), Some(source.as_path()));
        assert_eq!(session.project().sources[0].path, PathBuf::from("data.csv"));
        assert!(!session.is_dirty());
    }
}
