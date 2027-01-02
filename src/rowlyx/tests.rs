use std::path::{Path, PathBuf};

use tempfile::tempdir;

use crate::project::{ProjectScripts, ProjectSource, RowlyProject, SourceKind};

use super::*;

// {
//   責務: [
//     pack_rejects_reference_through_external_directory_symlink: project外を指すdirectory symlink経由のreferenceをpackしない
//   ]
//   処理: [
//     1: project外にCSVを作りproject内directory symlinkから参照する
//     2: referenceを含むprojectのpackを試す
//     3: project root外へ解決されるreferenceを拒否しarchiveを作らないことを確認する
//   ]
//   引数: []
//   戻り値: [(): assertion成功時に値を返さない]
// }
#[cfg(unix)]
#[test]
fn pack_rejects_reference_through_external_directory_symlink() {
    let directory = tempdir().unwrap();
    let project_root = directory.path().join("project");
    let external_directory = directory.path().join("external");
    fs::create_dir(&project_root).unwrap();
    fs::create_dir(&external_directory).unwrap();
    fs::write(external_directory.join("records.csv"), "name\nprivate\n").unwrap();
    std::os::unix::fs::symlink(&external_directory, project_root.join("linked")).unwrap();

    let project_file = project_root.join("project.rwprj");
    let project = RowlyProject {
        name: "symlink test".to_owned(),
        sources: vec![ProjectSource {
            id: "records".to_owned(),
            kind: SourceKind::File,
            path: PathBuf::from("linked/records.csv"),
            recursive: false,
            search_root: None,
            schema: None,
        }],
        scripts: ProjectScripts {
            init: PathBuf::from("scripts/init.rly"),
            generated: PathBuf::from("scripts/generated.rly"),
            user: PathBuf::from("scripts/user.rly"),
            macros: PathBuf::from("scripts/macros"),
        },
        history: PathBuf::from(".rowly/history"),
    };
    project.save(&project_file).unwrap();
    let archive_file = directory.path().join("project.rowlyx");

    let error = pack_project(&project_file, &archive_file).unwrap_err();

    assert!(matches!(
        error,
        RowlyxError::InvalidReference(message) if message.contains("outside project root")
    ));
    assert!(!archive_file.exists());
}

// {
//   "責務": { "write_project": "指定sourceを持つprojectとCSVを作成する" },
//   "処理": ["data/nested配下にCSVを作る", "manifestを保存する"],
//   "引数": { "root": "project root", "kind": "sourceの種別", "source": "sourceの相対path", "csv": "作成するCSVの相対path" },
//   "戻り値": { "project_file": "保存したmanifest path" }
// }
fn write_project(root: &Path, kind: SourceKind, source: &str, csv: &str) -> PathBuf {
    fs::create_dir_all(root.join("data/nested")).unwrap();
    fs::write(root.join(csv), "name\nkeep\n").unwrap();
    let project_file = root.join("project.rwprj");
    let project = RowlyProject {
        name: "collision test".to_owned(),
        sources: vec![ProjectSource {
            id: "records".to_owned(),
            kind,
            path: PathBuf::from(source),
            recursive: kind == SourceKind::Directory,
            search_root: None,
            schema: None,
        }],
        scripts: ProjectScripts {
            init: PathBuf::from("scripts/init.rly"),
            generated: PathBuf::from("scripts/generated.rly"),
            user: PathBuf::from("scripts/user.rly"),
            macros: PathBuf::from("scripts/macros"),
        },
        history: PathBuf::from(".rowly/history"),
    };
    project.save(&project_file).unwrap();
    project_file
}

// {
//   "責務": { "pack_rejects_output_colliding_with_source": "収録対象fileと同じ出力先を拒否し元fileを保つ" },
//   "処理": ["file、directory、再帰directoryの各sourceでpackを試す", "拒否、元bytesの一致、一時fileの不在を確認する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn pack_rejects_output_colliding_with_source() {
    let cases = [
        (SourceKind::File, "data/a.rowlyx", "data/a.rowlyx"),
        (SourceKind::Directory, "data", "data/important.rowlyx"),
        (
            SourceKind::Directory,
            "data",
            "data/nested/important.rowlyx",
        ),
    ];
    for (kind, source, target) in cases {
        let directory = tempdir().unwrap();
        let project_file = write_project(directory.path(), kind, source, target);
        let target = directory.path().join(target);
        let before = fs::read(&target).unwrap();
        let siblings = fs::read_dir(target.parent().unwrap()).unwrap().count();

        let error = pack_project(&project_file, &target).unwrap_err();

        assert!(matches!(
            error,
            RowlyxError::InvalidReference(message) if message.contains("would overwrite project data")
        ));
        assert_eq!(fs::read(&target).unwrap(), before);
        assert_eq!(
            fs::read_dir(target.parent().unwrap()).unwrap().count(),
            siblings
        );

        let error = pack_project_replacing(&project_file, &target).unwrap_err();

        assert!(matches!(
            error,
            RowlyxError::InvalidReference(message) if message.contains("would overwrite project data")
        ));
        assert_eq!(fs::read(&target).unwrap(), before);
    }
}

// {
//   "責務": { "pack_rejects_non_rowlyx_output": "directory source内のCSVなど.rowlyx以外の出力先を拒否する" },
//   "処理": ["CSVを出力先にpackを試す", "拒否と元bytesの一致を確認する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn pack_rejects_non_rowlyx_output() {
    let directory = tempdir().unwrap();
    let project_file = write_project(
        directory.path(),
        SourceKind::Directory,
        "data",
        "data/important.csv",
    );
    let target = directory.path().join("data/important.csv");

    let error = pack_project(&project_file, &target).unwrap_err();

    assert!(matches!(
        error,
        RowlyxError::InvalidReference(message) if message.contains("`.rowlyx` extension")
    ));
    assert_eq!(fs::read(&target).unwrap(), b"name\nkeep\n");
}

// {
//   "責務": { "pack_rejects_hard_linked_output": "収録対象fileのhard linkを出力先にできないことを確認する" },
//   "処理": ["CSVのhard linkを出力先にする", "拒否と元bytesの一致を確認する"],
//   "引数": {},
//   "戻り値": []
// }
#[cfg(unix)]
#[test]
fn pack_rejects_hard_linked_output() {
    let directory = tempdir().unwrap();
    let project_file = write_project(
        directory.path(),
        SourceKind::Directory,
        "data",
        "data/important.csv",
    );
    let target = directory.path().join("alias.rowlyx");
    fs::hard_link(directory.path().join("data/important.csv"), &target).unwrap();

    let error = pack_project(&project_file, &target).unwrap_err();

    assert!(matches!(error, RowlyxError::InvalidReference(_)));
    assert_eq!(fs::read(&target).unwrap(), b"name\nkeep\n");
}

// {
//   "責務": { "pack_rejects_existing_output": "収録対象外の既存fileや既存.rowlyxを暗黙に置き換えないことを確認する" },
//   "処理": ["任意bytesの出力先と生成済みarchiveの出力先でpackを試す", "拒否、元bytesの一致、一時fileの不在を確認する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn pack_rejects_existing_output() {
    let directory = tempdir().unwrap();
    let project_file = write_project(
        directory.path(),
        SourceKind::Directory,
        "data",
        "data/important.csv",
    );
    let unrelated = directory.path().join("unrelated.rowlyx");
    fs::write(&unrelated, "unrelated").unwrap();
    let packed = directory.path().join("packed.rowlyx");
    pack_project(&project_file, &packed).unwrap();

    for target in [unrelated, packed] {
        let before = fs::read(&target).unwrap();
        let siblings = fs::read_dir(directory.path()).unwrap().count();

        let error = pack_project(&project_file, &target).unwrap_err();

        assert!(matches!(
            error,
            RowlyxError::InvalidReference(message)
                if message.contains("archive output already exists")
                    && message.contains(&target.display().to_string())
        ));
        assert_eq!(fs::read(&target).unwrap(), before);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), siblings);
    }
}

// {
//   "責務": { "pack_replacing_updates_existing_archive": "明示的な置換APIが既存.rowlyxを新しい内容にすることを確認する" },
//   "処理": ["packした後にCSVを変更する", "置換packして展開結果のCSVを確認する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn pack_replacing_updates_existing_archive() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("project");
    let project_file = write_project(&root, SourceKind::Directory, "data", "data/records.csv");
    let archive = directory.path().join("project.rowlyx");
    pack_project(&project_file, &archive).unwrap();
    fs::write(root.join("data/records.csv"), "name\nupdated\n").unwrap();

    pack_project_replacing(&project_file, &archive).unwrap();

    let extracted = directory.path().join("extracted");
    RowlyxArchive::open(&archive)
        .unwrap()
        .extract_to(&extracted)
        .unwrap();
    assert_eq!(
        fs::read(extracted.join("data/records.csv")).unwrap(),
        b"name\nupdated\n"
    );
}
