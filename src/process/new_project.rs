//! 新しいProject folderを作るCommand層の入口（#334）。
//! GUI・CLI・DSLはfolder構成や衝突検査を独自に書かず、ここを呼ぶ。

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use thiserror::Error;

use super::CsvDocument;
use super::transition_guard::{
    SessionFlags, TransitionDecision, TransitionRequest, transition_guard,
};
use crate::project::{ProjectError, ProjectScripts, ProjectSource, RowlyProject, SourceKind};
use crate::project_init::initial_script_contents;

const MANIFEST_NAME: &str = "project.rwprj";
const DSL_ROOT: &str = "data/scripts/rowlydsl";

// {
//   "責務": { "NewProjectRequest": "作成するprojectの指定をまとめる" },
//   "フィールド": { "parent": "project folderを置く既存のdirectory", "name": "project名。そのままfolder名になる", "source": "最初のsourceとして参照する既存CSV", "discard_confirmed": "利用者が現在のsessionの破棄を確認済みか" }
// }
#[derive(Clone, Copy, Debug)]
pub struct NewProjectRequest<'a> {
    pub parent: &'a Path,
    pub name: &'a str,
    pub source: Option<&'a Path>,
    pub discard_confirmed: bool,
}

// {
//   "責務": { "NewProjectOutcome": "New Projectの実行結果を表す" },
//   "フィールド": { "Created": "作成したmanifestのpath", "NotCreated": "Transition Guardにより何も作らなかった理由" }
// }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewProjectOutcome {
    Created(PathBuf),
    NotCreated(TransitionDecision),
}

// {
//   "責務": { "NewProjectError": "New Projectを作成できない理由を表す" },
//   "フィールド": { "InvalidName": "folder名にできないproject名", "InvalidParent": "置き先がdirectoryではない", "AlreadyExists": "既存のprojectやfileと衝突する", "UnsafePath": "symlinkやdirectoryでないものを経由する", "InvalidSource": "sourceが通常fileではない", "Project": "manifestの作成やCSVの読込に失敗した", "Io": "fileの作成に失敗した", "Rollback": "作成の失敗後、片付けにも失敗した" }
// }
#[derive(Debug, Error)]
pub enum NewProjectError {
    #[error("invalid project name `{0}`")]
    InvalidName(String),
    #[error("parent `{0}` is not a directory")]
    InvalidParent(String),
    #[error("`{0}` already exists; nothing was overwritten")]
    AlreadyExists(String),
    #[error("`{0}` is a link or not a directory")]
    UnsafePath(String),
    #[error("source `{0}` is not an existing file")]
    InvalidSource(String),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error("cannot create `{path}`: {message}")]
    Io { path: String, message: String },
    #[error("{primary}; cleanup also failed: {rollback}")]
    Rollback { primary: String, rollback: String },
}

// {
//   "責務": { "Entry": "作成する項目を表す。内容が無ければdirectory" },
//   "フィールド": { "0": "project folderからの相対path", "1": "fileの内容" }
// }
struct Entry(String, Option<Vec<u8>>);

// {
//   "責務": { "create_project": "Guardを通してからproject.newを実行する" },
//   "処理": ["Discard判定を行い、Blockedまたは未確認のNeedsConfirmationなら何も作らない", "名前、置き先、既存fileとの衝突、sourceを検査する", "script一式を作り、最後にmanifestを作る", "失敗したら今回作ったものだけを消す"],
//   "引数": { "document": "現在のdocument", "flags": "documentに現れない作業状態", "request": "作成指定" },
//   "戻り値": { "outcome": "作成したmanifest、または作らなかった判定" },
//   "副作用": { "filesystem": "project folderを作る。既存fileは上書きせず、CSVはcopyも変更もしない" },
//   "エラー": { "NewProjectError": "検査または作成に失敗した" }
// }
pub fn create_project(
    document: Option<&CsvDocument>,
    flags: SessionFlags,
    request: NewProjectRequest<'_>,
) -> Result<NewProjectOutcome, NewProjectError> {
    match transition_guard(document, flags, TransitionRequest::Discard) {
        TransitionDecision::Clean => {}
        TransitionDecision::NeedsConfirmation(_) if request.discard_confirmed => {}
        decision => return Ok(NewProjectOutcome::NotCreated(decision)),
    }
    validate_name(request.name)?;
    if !request.parent.is_dir() {
        return Err(NewProjectError::InvalidParent(
            request.parent.display().to_string(),
        ));
    }
    let root = request.parent.join(request.name);
    let root_exists = existing_directory(&root)?;
    for relative in ["data", "data/scripts"] {
        existing_directory(&root.join(relative))?;
    }
    for relative in [MANIFEST_NAME, DSL_ROOT] {
        let path = root.join(relative);
        if fs::symlink_metadata(&path).is_ok() {
            return Err(NewProjectError::AlreadyExists(path.display().to_string()));
        }
    }

    let manifest_path = root.join(MANIFEST_NAME);
    let script = |name: &str| PathBuf::from(format!("{DSL_ROOT}/{name}"));
    let mut project = RowlyProject {
        name: request.name.to_owned(),
        sources: Vec::new(),
        scripts: ProjectScripts {
            init: script("init.rly"),
            generated: script("init/generated.rly"),
            user: script("init/user.rly"),
            macros: script("macros"),
        },
        history: PathBuf::from(".rowly/history"),
    };
    if let Some(source) = request.source {
        project
            .sources
            .push(source_reference(&root, root_exists, source)?);
        // 読めないCSVは、何も作らないうちに拒否する
        project.capture_source_schemas(&manifest_path)?;
    }

    let (init, generated) = initial_script_contents();
    let mut entries = Vec::new();
    for directory in ["", "data", "data/scripts", DSL_ROOT] {
        entries.push(Entry(directory.to_owned(), None));
    }
    for directory in ["init", "macros"] {
        entries.push(Entry(format!("{DSL_ROOT}/{directory}"), None));
    }
    for (name, contents) in [
        ("init.rly", init.as_bytes().to_vec()),
        ("init/generated.rly", generated.into_bytes()),
        ("init/user.rly", Vec::new()),
    ] {
        entries.push(Entry(format!("{DSL_ROOT}/{name}"), Some(contents)));
    }
    // manifestを最後に作り、途中の状態をprojectとして開けないようにする
    entries.push(Entry(
        MANIFEST_NAME.to_owned(),
        Some(project.to_manifest_bytes()?),
    ));
    write_tree(&root, &entries)?;
    Ok(NewProjectOutcome::Created(manifest_path))
}

// {
//   "責務": { "validate_name": "project名がどのOSでも単一のfolder名になるか検査する" },
//   "処理": ["空、前後の空白、末尾のdot、区切り文字や禁止文字、Windows予約名を拒否する"],
//   "引数": { "name": "project名" },
//   "戻り値": [],
//   "エラー": { "InvalidName": "folder名にできない" }
// }
fn validate_name(name: &str) -> Result<(), NewProjectError> {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let upper = stem.to_ascii_uppercase();
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.ends_with(|c: char| c.is_ascii_digit()));
    if name.is_empty()
        || name.trim() != name
        || name.ends_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
        || reserved
    {
        return Err(NewProjectError::InvalidName(name.to_owned()));
    }
    Ok(())
}

// {
//   "責務": { "existing_directory": "pathが未作成か、linkではないdirectoryであることを確かめる" },
//   "処理": ["linkを辿らずに種別を調べる"],
//   "引数": { "path": "検査するpath" },
//   "戻り値": { "exists": "directoryがあればtrue、未作成ならfalse" },
//   "エラー": { "UnsafePath": "linkまたはfile", "Io": "調べられない" }
// }
fn existing_directory(path: &Path) -> Result<bool, NewProjectError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Ok(_) => Err(NewProjectError::UnsafePath(path.display().to_string())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(io_error(path, &error)),
    }
}

// {
//   "責務": { "source_reference": "既存CSVをcopyせずに参照するsource定義を作る" },
//   "処理": ["通常fileか確かめる", "project folder内なら相対path、外なら絶対pathにする"],
//   "引数": { "root": "project folder", "root_exists": "folderが作成済みか", "source": "既存CSV" },
//   "戻り値": { "source": "manifestへ入れるsource定義" },
//   "エラー": { "InvalidSource": "通常fileではない", "Io": "pathを解決できない" }
// }
fn source_reference(
    root: &Path,
    root_exists: bool,
    source: &Path,
) -> Result<ProjectSource, NewProjectError> {
    if !source.is_file() {
        return Err(NewProjectError::InvalidSource(source.display().to_string()));
    }
    let mut path = std::path::absolute(source).map_err(|error| io_error(source, &error))?;
    if root_exists {
        let root = fs::canonicalize(root).map_err(|error| io_error(root, &error))?;
        let resolved = fs::canonicalize(source).map_err(|error| io_error(source, &error))?;
        if let Ok(relative) = resolved.strip_prefix(&root) {
            path = relative.to_path_buf();
        }
    }
    let id = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.trim().is_empty())
        .unwrap_or("source1")
        .to_owned();
    Ok(ProjectSource {
        id,
        kind: SourceKind::File,
        path,
        recursive: false,
        search_root: None,
        schema: None,
    })
}

// {
//   "責務": { "write_tree": "項目を順に新規作成し、失敗したら今回作ったものだけを消す" },
//   "処理": ["directoryは無いものだけ作る", "fileはcreate_newで作り、既存fileを上書きしない", "失敗時は作成の逆順で削除する"],
//   "引数": { "root": "project folder", "entries": "親を先に並べた作成項目" },
//   "戻り値": [],
//   "エラー": { "Io": "作成に失敗し、元の状態へ戻した", "Rollback": "元の状態へ戻せなかった" }
// }
fn write_tree(root: &Path, entries: &[Entry]) -> Result<(), NewProjectError> {
    let mut created: Vec<(PathBuf, bool)> = Vec::new();
    let result = entries.iter().try_for_each(|Entry(relative, contents)| {
        let path = if relative.is_empty() {
            root.to_path_buf()
        } else {
            root.join(relative)
        };
        let outcome = match contents {
            None => match fs::create_dir(&path) {
                Ok(()) => {
                    created.push((path.clone(), true));
                    Ok(())
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => {
                    Ok(())
                }
                Err(error) => Err(error),
            },
            Some(bytes) => OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut file| {
                    created.push((path.clone(), false));
                    file.write_all(bytes)?;
                    file.sync_all()
                }),
        };
        outcome.map_err(|error| io_error(&path, &error))
    });
    let Err(primary) = result else {
        return Ok(());
    };
    let failures: Vec<String> = created
        .iter()
        .rev()
        .filter_map(|(path, directory)| {
            let removed = if *directory {
                fs::remove_dir(path)
            } else {
                fs::remove_file(path)
            };
            removed
                .err()
                .map(|error| format!("{}: {error}", path.display()))
        })
        .collect();
    if failures.is_empty() {
        Err(primary)
    } else {
        Err(NewProjectError::Rollback {
            primary: primary.to_string(),
            rollback: failures.join("; "),
        })
    }
}

// {
//   "責務": { "io_error": "IO errorにpathを付ける" },
//   "処理": ["pathとmessageを保持する"],
//   "引数": { "path": "失敗したpath", "error": "IO error" },
//   "戻り値": { "error": "Io variant" }
// }
fn io_error(path: &Path, error: &io::Error) -> NewProjectError {
    NewProjectError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // {
    //   "責務": { "failed_creation_removes_only_created_entries": "途中失敗で今回作ったものだけが消えることを確かめる" },
    //   "処理": ["既存fileと衝突する項目を最後に置く", "残った内容を確かめる"],
    //   "引数": {},
    //   "戻り値": []
    // }
    #[test]
    fn failed_creation_removes_only_created_entries() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path();
        fs::write(root.join("keep.txt"), "keep").unwrap();
        let entries = [
            Entry("new".to_owned(), None),
            Entry("new/a.txt".to_owned(), Some(b"a".to_vec())),
            Entry("keep.txt".to_owned(), Some(b"overwrite".to_vec())),
        ];
        assert!(matches!(
            write_tree(root, &entries),
            Err(NewProjectError::Io { .. })
        ));
        assert!(!root.join("new").exists());
        assert_eq!(fs::read_to_string(root.join("keep.txt")).unwrap(), "keep");
    }
}
