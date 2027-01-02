//! `.rwprj` projectを`.rowlyx`へpackする処理。

use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use tempfile::TempPath;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::{
    RowlyxArchive, RowlyxError, io_error, lexical_relative, relative_entry, zip_error, zip_name,
};
use crate::data::replace_file;
use crate::project::{RowlyProject, SourceKind, resolve_project_reference};

/// ```text
/// 責務: [pack_project: project manifestと内部参照fileを、既存fileを置き換えずに.rowlyxへpackする]
/// 処理: [置換を許可せずにpack_project_innerを呼ぶ]
/// 引数: [project_file: pack対象の.rwprj, archive_file: 新規に生成する.rowlyx path]
/// 戻り値: [(): archive保存成功時に値を返さない]
/// 副作用: [一時archiveを作成し、成功時にarchive_fileを新規作成する]
/// エラー: [RowlyxError: 出力先が既に存在する、manifest、reference、file IO、archive作成または検証の失敗]
/// 補足: [既存の出力先を置き換えるには、利用者の明示操作を受けた呼び出し元がpack_project_replacingを使う]
/// ```
pub fn pack_project(
    project_file: impl AsRef<Path>,
    archive_file: impl AsRef<Path>,
) -> Result<(), RowlyxError> {
    pack_project_inner(project_file.as_ref(), archive_file.as_ref(), false)
}

/// ```text
/// 責務: [pack_project_replacing: 利用者の明示操作に基づき、既存の出力先を置き換えてpackする]
/// 処理: [置換を許可してpack_project_innerを呼ぶ]
/// 引数: [project_file: pack対象の.rwprj, archive_file: 生成または置換する.rowlyx path]
/// 戻り値: [(): archive保存成功時に値を返さない]
/// 副作用: [一時archiveを作成し、成功時にarchive_fileを置換する]
/// エラー: [RowlyxError: manifest、reference、file IO、archive作成または検証の失敗]
/// 補足: [置換を許可しても、project manifestや収録対象fileと同一の出力先は拒否する]
/// ```
pub fn pack_project_replacing(
    project_file: impl AsRef<Path>,
    archive_file: impl AsRef<Path>,
) -> Result<(), RowlyxError> {
    pack_project_inner(project_file.as_ref(), archive_file.as_ref(), true)
}

// {
//   責務: [pack_project_inner: project manifestと内部参照fileをZIP互換の.rowlyxへpackする]
//   処理: [出力拡張子を検査し、内部referenceの収集後に出力先との衝突と既存有無を検査してから、一時archiveを検証して確定する]
//   引数: [project_file: pack対象の.rwprj, archive_file: 生成する.rowlyx path, replace: 既存の出力先の置換を許可するか]
//   戻り値: [(): archive保存成功時に値を返さない]
//   副作用: [一時archiveを作成し、成功時にarchive_fileを作成または置換する]
//   エラー: [RowlyxError: manifest、reference、file IO、archive作成または検証の失敗、置換不許可時の出力先の存在]
//   補足: [出力先は拡張子.rowlyxに限り、収録対象fileと同一の出力先は拒否する。absolute referenceとcanonical pathがproject root外へ解決されるreferenceはpackしない]
// }
fn pack_project_inner(
    project_file: &Path,
    archive_file: &Path,
    replace: bool,
) -> Result<(), RowlyxError> {
    // manifestやCSVを出力先に指定する誤りを防ぐため、.rowlyx以外は受け付けない。
    if !archive_file
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rowlyx"))
    {
        return Err(RowlyxError::InvalidReference(format!(
            "archive output must use the `.rowlyx` extension: {}",
            archive_file.display()
        )));
    }
    let project = RowlyProject::load(project_file)?;
    let root = project_file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let root = fs::canonicalize(root).map_err(|error| io_error(root, error))?;
    let project_file =
        fs::canonicalize(project_file).map_err(|error| io_error(project_file, error))?;
    let manifest_entry = relative_entry(&root, &project_file)?;

    let mut entries = BTreeSet::new();
    entries.insert(manifest_entry);
    let mut references = Vec::new();
    references.extend(project.sources.iter().map(|source| {
        let resolved = resolve_project_reference(&project_file, &source.path);
        (
            resolved,
            source.kind,
            source.recursive,
            source.path.is_absolute(),
        )
    }));
    references.extend([
        (
            resolve_project_reference(&project_file, &project.scripts.init),
            SourceKind::File,
            false,
            project.scripts.init.is_absolute(),
        ),
        (
            resolve_project_reference(&project_file, &project.scripts.generated),
            SourceKind::File,
            false,
            project.scripts.generated.is_absolute(),
        ),
        (
            resolve_project_reference(&project_file, &project.scripts.user),
            SourceKind::File,
            false,
            project.scripts.user.is_absolute(),
        ),
        (
            resolve_project_reference(&project_file, &project.scripts.macros),
            SourceKind::Directory,
            true,
            project.scripts.macros.is_absolute(),
        ),
        (
            resolve_project_reference(&project_file, &project.history),
            SourceKind::Directory,
            true,
            project.history.is_absolute(),
        ),
    ]);

    let archive_target = archive_target_path(archive_file)?;
    if archive_target == project_file {
        return Err(RowlyxError::InvalidReference(
            "archive output would overwrite the project manifest".into(),
        ));
    }

    for (path, kind, recursive, external) in references {
        // Absolute references are explicitly external and stay out of the pack.
        if external {
            continue;
        }
        let relative = match lexical_relative(&root, &path) {
            Some(relative) => relative,
            None => continue,
        };
        if relative.as_os_str().is_empty() {
            continue;
        }
        if !path.exists() {
            continue;
        }
        let canonical = fs::canonicalize(&path).map_err(|error| io_error(&path, error))?;
        if !canonical.starts_with(&root) {
            return Err(RowlyxError::InvalidReference(format!(
                "reference resolves outside project root: {}",
                path.display()
            )));
        }
        if canonical == archive_target {
            return Err(RowlyxError::InvalidReference(format!(
                "archive output would overwrite project data `{}`",
                path.display()
            )));
        }
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(RowlyxError::UnsupportedLink(path.display().to_string()));
            }
            Ok(_) => {}
            Err(error) => return Err(io_error(&path, error)),
        }
        if path.is_dir() {
            if kind == SourceKind::File {
                return Err(RowlyxError::InvalidReference(format!(
                    "file reference is a directory: {}",
                    path.display()
                )));
            }
            collect_directory(&root, &path, &mut entries, recursive)?;
        } else if path.is_file() {
            if kind == SourceKind::Directory {
                return Err(RowlyxError::InvalidReference(format!(
                    "directory reference is a file: {}",
                    path.display()
                )));
            }
            entries.insert(relative.clone());
        } else {
            return Err(RowlyxError::InvalidReference(path.display().to_string()));
        }
        // A declared directory itself is represented even when it is empty.
        if kind == SourceKind::Directory {
            entries.insert(relative);
        }
    }

    // directory走査で集めたfileも含め、全entryを出力先と照合する。
    reject_output_collision(&root, &entries, &archive_target)?;

    // 置換不許可なら書き出し前に拒否する。dangling symlinkも既存の出力先として扱う。
    if !replace {
        match fs::symlink_metadata(archive_file) {
            Ok(_) => return Err(output_exists(archive_file)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(archive_file, error)),
        }
    }

    let temporary = create_temporary_archive(archive_file)?;
    let result = (|| {
        let output = File::create(&temporary).map_err(|error| io_error(&temporary, error))?;
        let mut zip = ZipWriter::new(output);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for relative in entries {
            let source = root.join(&relative);
            let entry = zip_name(&relative);
            if source.is_dir() {
                zip.add_directory(format!("{entry}/"), options)
                    .map_err(zip_error)?;
            } else {
                zip.start_file(entry, options).map_err(zip_error)?;
                let mut input = File::open(&source).map_err(|error| io_error(&source, error))?;
                io::copy(&mut input, &mut zip).map_err(|error| io_error(&source, error))?;
            }
        }
        zip.finish().map_err(zip_error)?;
        RowlyxArchive::open(&temporary)?;
        if replace {
            replace_file(&temporary, archive_file)
                .map_err(|error| io_error(archive_file, error))?;
        } else {
            // 事前検査の後に作られた出力先も置き換えないよう、上書きしない確定操作を使う。
            TempPath::try_from_path(&temporary)
                .map_err(|error| io_error(&temporary, error))?
                .persist_noclobber(archive_file)
                .map_err(|error| {
                    if error.error.kind() == io::ErrorKind::AlreadyExists {
                        output_exists(archive_file)
                    } else {
                        io_error(archive_file, error.error)
                    }
                })?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

// {
//   責務: [output_exists: 出力先が既に存在することを表すerrorを作る]
//   処理: [出力先pathを含むmessageのInvalidReferenceを組み立てる]
//   引数: [path: 既に存在する出力先]
//   戻り値: [RowlyxError: InvalidReference]
// }
fn output_exists(path: &Path) -> RowlyxError {
    RowlyxError::InvalidReference(format!("archive output already exists: {}", path.display()))
}

// {
//   責務: [create_temporary_archive: archive出力先と同じdirectoryに一意なtemporary pathを確保する]
//   処理: [process id、時刻、連番を使った候補を最大16回create_newで作成する]
//   引数: [path: 最終archiveのpath]
//   戻り値: [PathBuf: 確保したtemporary archive path]
//   副作用: [空のtemporary fileを作成する]
//   エラー: [RowlyxError: 親directory、file name、またはtemporary fileの作成失敗]
// }
fn create_temporary_archive(path: &Path) -> Result<PathBuf, RowlyxError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| RowlyxError::InvalidReference(path.display().to_string()))?;
    for attempt in 0..16u32 {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let mut temporary_name = name.to_os_string();
        temporary_name.push(format!(".{}.{}.{}.tmp", std::process::id(), stamp, attempt));
        let temporary = parent.join(temporary_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => {
                drop(file);
                return Ok(temporary);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(io_error(&temporary, error)),
        }
    }
    Err(io_error(
        path,
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a temporary rowlyx archive",
        ),
    ))
}

// {
//   責務: [collect_directory: project root内directoryのarchive entryを集める]
//   処理: [直下fileを追加し、recursive時は子directoryを再帰収集する。symlinkは拒否する]
//   引数: [root: project root, directory: 収集対象, entries: archive entry集合, recursive: 子directoryも走査するか]
//   戻り値: [(): entry収集成功時に値を返さない]
//   副作用: [entriesへrelative pathを追加する]
//   エラー: [RowlyxError: directory走査、relative path解決またはsymlink検査の失敗]
// }
fn collect_directory(
    root: &Path,
    directory: &Path,
    entries: &mut BTreeSet<PathBuf>,
    recursive: bool,
) -> Result<(), RowlyxError> {
    let relative = lexical_relative(root, directory)
        .ok_or_else(|| RowlyxError::InvalidReference(directory.display().to_string()))?;
    entries.insert(relative);
    let children = fs::read_dir(directory).map_err(|error| io_error(directory, error))?;
    for child in children {
        let child = child.map_err(|error| io_error(directory, error))?;
        let path = child.path();
        let metadata = fs::symlink_metadata(&path).map_err(|error| io_error(&path, error))?;
        if metadata.file_type().is_symlink() {
            return Err(RowlyxError::UnsupportedLink(path.display().to_string()));
        }
        if metadata.is_dir() {
            if recursive {
                collect_directory(root, &path, entries, true)?;
            }
        } else if metadata.is_file() {
            entries.insert(
                lexical_relative(root, &path)
                    .ok_or_else(|| RowlyxError::InvalidReference(path.display().to_string()))?,
            );
        }
    }
    Ok(())
}

// {
//   責務: [archive_target_path: archive出力先の比較用pathを構築する]
//   処理: [parentをcanonicalizeし、既存targetはtarget自身もcanonicalizeする]
//   引数: [path: archive出力先]
//   戻り値: [PathBuf: target比較に使うpath]
//   エラー: [RowlyxError: parentまたは既存targetのcanonicalize失敗]
// }
fn archive_target_path(path: &Path) -> Result<PathBuf, RowlyxError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let filename = path
        .file_name()
        .ok_or_else(|| RowlyxError::InvalidReference(path.display().to_string()))?;
    let parent = fs::canonicalize(parent).map_err(|error| io_error(parent, error))?;
    let target = parent.join(filename);
    if target.exists() {
        fs::canonicalize(&target).map_err(|error| io_error(&target, error))
    } else {
        Ok(target)
    }
}

// {
//   "責務": { "reject_output_collision": "収録対象fileと同一の出力先を拒否する" },
//   "処理": ["各entryのfileをcanonicalizeする", "出力先とpathまたはfile実体が一致すれば失敗する"],
//   "引数": { "root": "canonicalなproject root", "entries": "収録対象の相対path", "archive_target": "比較用の出力先path" },
//   "戻り値": [],
//   "エラー": { "InvalidReference": "出力先が収録対象fileと同一", "Io": "entryのcanonicalize失敗" }
// }
fn reject_output_collision(
    root: &Path,
    entries: &BTreeSet<PathBuf>,
    archive_target: &Path,
) -> Result<(), RowlyxError> {
    for relative in entries {
        let source = root.join(relative);
        if !source.is_file() {
            continue;
        }
        let canonical = fs::canonicalize(&source).map_err(|error| io_error(&source, error))?;
        if canonical == archive_target || is_same_file(&canonical, archive_target) {
            return Err(RowlyxError::InvalidReference(format!(
                "archive output `{}` would overwrite project data `{}`",
                archive_target.display(),
                source.display()
            )));
        }
    }
    Ok(())
}

// {
//   "責務": { "is_same_file": "二つのpathが同じfile実体を指すか判定する" },
//   "処理": ["deviceとinodeを比較する"],
//   "引数": { "left": "比較元path", "right": "比較先path" },
//   "戻り値": { "same": "同じ実体ならtrue。取得できなければfalse" },
//   "補足": ["大文字小文字を区別しないfilesystemの別表記とhard linkを検出する"]
// }
#[cfg(unix)]
fn is_same_file(left: &Path, right: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    match (fs::metadata(left), fs::metadata(right)) {
        (Ok(left), Ok(right)) => left.dev() == right.dev() && left.ino() == right.ino(),
        _ => false,
    }
}

// {
//   "責務": { "is_same_file": "unix以外ではcanonical pathの比較に任せる" },
//   "処理": ["常にfalseを返す"],
//   "引数": { "_left": "未使用", "_right": "未使用" },
//   "戻り値": { "same": "常にfalse" }
// }
#[cfg(not(unix))]
fn is_same_file(_left: &Path, _right: &Path) -> bool {
    false
}
