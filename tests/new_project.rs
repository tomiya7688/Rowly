//! New Project（#334）の初期構成と安全性のtest。

use std::fs;

use rowly::process::CsvDocument;
use rowly::process::new_project::{
    NewProjectError, NewProjectOutcome, NewProjectRequest, create_project,
};
use rowly::process::transition_guard::{SessionFlags, TransitionDecision};
use rowly::project_session::ProjectSession;

// {
//   "責務": { "request": "確認なしの作成指定を作る" },
//   "処理": ["引数を指定へ入れる"],
//   "引数": { "parent": "置き先", "name": "project名", "source": "最初のsource" },
//   "戻り値": { "request": "作成指定" }
// }
fn request<'a>(
    parent: &'a std::path::Path,
    name: &'a str,
    source: Option<&'a std::path::Path>,
) -> NewProjectRequest<'a> {
    NewProjectRequest {
        parent,
        name,
        source,
        discard_confirmed: false,
    }
}

// {
//   "責務": { "creates_expected_tree_and_reopens": "初期構成が作られ、CSVを変えずに参照して開き直せることを確かめる" },
//   "処理": ["project外のCSVをsourceにして作る", "fileの有無と内容を確かめる", "sessionを開く"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn creates_expected_tree_and_reopens() {
    let temporary = tempfile::tempdir().unwrap();
    let csv = temporary.path().join("sales.csv");
    fs::write(&csv, "a,b\n1,2\n").unwrap();
    let outcome = create_project(
        None,
        SessionFlags::default(),
        request(temporary.path(), "demo", Some(&csv)),
    )
    .unwrap();
    let NewProjectOutcome::Created(manifest) = outcome else {
        panic!("not created: {outcome:?}");
    };
    let root = temporary.path().join("demo");
    assert_eq!(manifest, root.join("project.rwprj"));
    let dsl = root.join("data/scripts/rowlydsl");
    assert_eq!(
        fs::read_to_string(dsl.join("init.rly")).unwrap(),
        "INCLUDE GENERATED\nINCLUDE USER\n"
    );
    assert!(dsl.join("init/generated.rly").is_file());
    assert_eq!(fs::read_to_string(dsl.join("init/user.rly")).unwrap(), "");
    assert!(dsl.join("macros").is_dir());
    assert!(!root.join("sales.csv").exists());
    assert_eq!(fs::read_to_string(&csv).unwrap(), "a,b\n1,2\n");

    let session = ProjectSession::open(&manifest).unwrap();
    let sources = &session.project().sources;
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].id, "sales");
    session.open_source_document("sales").unwrap();
}

// {
//   "責務": { "refuses_existing_target_without_overwrite": "既存のprojectやscriptを上書きしないことを確かめる" },
//   "処理": ["既存fileを置いて作成を試みる", "内容が変わらないことを確かめる"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn refuses_existing_target_without_overwrite() {
    let temporary = tempfile::tempdir().unwrap();
    for existing in ["project.rwprj", "data/scripts/rowlydsl/init.rly", "data"] {
        let root = tempfile::Builder::new()
            .prefix("case")
            .tempdir_in(temporary.path())
            .unwrap();
        let path = root.path().join(existing);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "mine").unwrap();
        let name = root.path().file_name().unwrap().to_str().unwrap();
        let result = create_project(
            None,
            SessionFlags::default(),
            request(temporary.path(), name, None),
        );
        assert!(matches!(
            result,
            Err(NewProjectError::AlreadyExists(_) | NewProjectError::UnsafePath(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
    }
}

// {
//   "責務": { "rejects_path_traversal_and_bad_source": "folder外を指す名前と不正なsourceを拒否することを確かめる" },
//   "処理": ["不正な名前と存在しないsourceで作成を試みる", "何も作られないことを確かめる"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn rejects_path_traversal_and_bad_source() {
    let temporary = tempfile::tempdir().unwrap();
    let parent = temporary.path().join("parent");
    fs::create_dir(&parent).unwrap();
    for name in [
        "", ".", "..", "../x", "a/b", "a\\b", "/abs", "C:x", "CON", "x.",
    ] {
        let result = create_project(None, SessionFlags::default(), request(&parent, name, None));
        assert!(
            matches!(result, Err(NewProjectError::InvalidName(_))),
            "{name:?}: {result:?}"
        );
    }
    let missing = parent.join("missing.csv");
    let result = create_project(
        None,
        SessionFlags::default(),
        request(&parent, "demo", Some(&missing)),
    );
    assert!(matches!(result, Err(NewProjectError::InvalidSource(_))));
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
    assert_eq!(fs::read_dir(temporary.path()).unwrap().count(), 1);
}

// {
//   "責務": { "unsaved_work_requires_confirmation": "未保存の作業があると確認まで何も作らないことを確かめる" },
//   "処理": ["未保存documentで作成を試みる", "確認済みなら作られることを確かめる"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn unsaved_work_requires_confirmation() {
    let temporary = tempfile::tempdir().unwrap();
    let document = CsvDocument::new_blank(1, 1, None).unwrap();
    let flags = SessionFlags {
        unapplied_code: true,
        ..SessionFlags::default()
    };
    let mut request = request(temporary.path(), "demo", None);
    let outcome = create_project(Some(&document), flags, request).unwrap();
    assert!(matches!(
        outcome,
        NewProjectOutcome::NotCreated(TransitionDecision::NeedsConfirmation(_))
    ));
    assert!(!temporary.path().join("demo").exists());
    request.discard_confirmed = true;
    let outcome = create_project(Some(&document), flags, request).unwrap();
    assert!(matches!(outcome, NewProjectOutcome::Created(_)));
}
