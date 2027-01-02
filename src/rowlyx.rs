//! ZIP-compatible packaging for ordinary `.rwprj` projects.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

use thiserror::Error;
use zip::ZipArchive;

mod pack;
pub use pack::{pack_project, pack_project_replacing};

/// ```text
/// 責務: [
/// RowlyxArchive: 安全性とproject manifest schemaを検証した.rowlyx archiveへの参照
/// ]
/// フィールド: [
/// path: 検証したarchive file path
/// project_entry: archive root直下で唯一の.rwprj manifest entry
/// ]
/// 補足: [openはarchiveを展開せず、extract_toで展開する]
/// ```
#[derive(Debug, Clone)]
pub struct RowlyxArchive {
    path: PathBuf,
    project_entry: PathBuf,
}

impl RowlyxArchive {
    /// ```text
    /// 責務: [open: ZIP archiveのentryと唯一のroot-level project manifestを検証する]
    /// 処理: [unsafe path、重複entry、symlink、manifest数、manifest JSON/schemaを検査する]
    /// 引数: [path: 開く.rowlyx archive path]
    /// 戻り値: [Self: 検証済みarchiveとmanifest entryへの参照]
    /// エラー: [RowlyxError: file read、ZIP形式、entry安全性、manifest数またはschemaの失敗]
    /// 補足: [fileは展開せず、manifestの検証だけをメモリ上で行う]
    /// ```
    pub fn open(path: impl AsRef<Path>) -> Result<Self, RowlyxError> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path).map_err(|error| io_error(&path, error))?;
        let mut archive = ZipArchive::new(file).map_err(zip_error)?;
        let mut names = BTreeSet::new();
        let mut manifests = Vec::new();
        for index in 0..archive.len() {
            let entry = archive.by_index(index).map_err(zip_error)?;
            let enclosed = entry
                .enclosed_name()
                .ok_or_else(|| RowlyxError::UnsafeEntry(entry.name().to_owned()))?;
            if !safe_relative_path(&enclosed) {
                return Err(RowlyxError::UnsafeEntry(entry.name().to_owned()));
            }
            let name = zip_name(&enclosed);
            if !names.insert(name.clone()) {
                return Err(RowlyxError::DuplicateEntry(name));
            }
            if entry
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 == 0o120000)
            {
                return Err(RowlyxError::UnsupportedLink(entry.name().to_owned()));
            }
            if !entry.is_dir()
                && enclosed
                    .parent()
                    .is_none_or(|parent| parent.as_os_str().is_empty())
                && enclosed
                    .extension()
                    .is_some_and(|extension| extension == "rwprj")
            {
                manifests.push(enclosed);
            }
        }
        if manifests.len() != 1 {
            return Err(RowlyxError::ProjectDefinitionCount(manifests.len()));
        }
        // Validate the manifest JSON/schema now, before extraction mutates disk.
        let manifest_name = zip_name(&manifests[0]);
        let mut archive =
            ZipArchive::new(File::open(&path).map_err(|error| io_error(&path, error))?)
                .map_err(zip_error)?;
        let mut manifest = archive.by_name(&manifest_name).map_err(zip_error)?;
        let mut bytes = Vec::new();
        manifest
            .read_to_end(&mut bytes)
            .map_err(|error| io_error(&path, error))?;
        let value = serde_json::from_slice::<serde_json::Value>(&bytes)
            .map_err(|error| RowlyxError::Manifest(error.to_string()))?;
        // Reuse the canonical project schema validation through a temporary file-free parser.
        validate_manifest_value(value)?;
        Ok(Self {
            path,
            project_entry: manifests.remove(0),
        })
    }

    /// ```text
    /// 責務: [extract_to: archive内容を空のdestinationへ展開しmanifest pathを返す]
    /// 処理: [destinationを作成し、entry pathとsymlinkを検査しながらfile / directoryを書き出す]
    /// 引数: [destination: 展開先directory。既存の場合は空であること]
    /// 戻り値: [PathBuf: 展開先rootを基準にしたproject manifest path]
    /// 副作用: [destination directoryとarchive entryをdisk上に作成する]
    /// エラー: [RowlyxError: destination不正、unsafe entry、symlink、archive readまたはfile writeの失敗]
    /// 補足: [展開途中で失敗した場合、destination内に作成済みentryが残る]
    /// ```
    pub fn extract_to(&self, destination: impl AsRef<Path>) -> Result<PathBuf, RowlyxError> {
        let destination = destination.as_ref();
        fs::create_dir_all(destination).map_err(|error| io_error(destination, error))?;
        if fs::read_dir(destination)
            .map_err(|error| io_error(destination, error))?
            .next()
            .is_some()
        {
            return Err(RowlyxError::DestinationNotEmpty(
                destination.display().to_string(),
            ));
        }
        let root = fs::canonicalize(destination).map_err(|error| io_error(destination, error))?;
        let mut archive =
            ZipArchive::new(File::open(&self.path).map_err(|error| io_error(&self.path, error))?)
                .map_err(zip_error)?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(zip_error)?;
            if entry
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 == 0o120000)
            {
                return Err(RowlyxError::UnsupportedLink(entry.name().to_owned()));
            }
            let relative = entry
                .enclosed_name()
                .ok_or_else(|| RowlyxError::UnsafeEntry(entry.name().to_owned()))?
                .to_path_buf();
            if !safe_relative_path(&relative) {
                return Err(RowlyxError::UnsafeEntry(entry.name().to_owned()));
            }
            let target = root.join(&relative);
            if !target.starts_with(&root) {
                return Err(RowlyxError::UnsafeEntry(entry.name().to_owned()));
            }
            if entry.is_dir() {
                fs::create_dir_all(&target).map_err(|error| io_error(&target, error))?;
            } else {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
                }
                let mut output = File::create(&target).map_err(|error| io_error(&target, error))?;
                io::copy(&mut entry, &mut output).map_err(|error| io_error(&target, error))?;
                output.flush().map_err(|error| io_error(&target, error))?;
            }
        }
        Ok(root.join(&self.project_entry))
    }
}

// {
//   責務: [validate_manifest_value: archive内のJSON valueをcanonical project schemaで検証する]
//   処理: [project moduleの共通validatorへ委譲し、失敗をManifest errorへ変換する]
//   引数: [value: parse済みmanifest JSON]
//   戻り値: [(): schema検証成功時に値を返さない]
//   エラー: [RowlyxError: project manifest schemaの不正]
// }
fn validate_manifest_value(value: serde_json::Value) -> Result<(), RowlyxError> {
    // Keep project schema validation in one place by writing no intermediate file.
    crate::project::validate_project_value(value)
        .map_err(|error| RowlyxError::Manifest(error.to_string()))
}

// {
//   責務: [lexical_relative: root配下のpathを構成要素だけでrelative pathへ変換する]
//   処理: [root外への遷移を拒否し、CurDirを除去してParentDirをlexically解決する]
//   引数: [root: relative化の基準directory, path: 判定するpath]
//   戻り値: [Option<PathBuf>: root配下ならrelative path、それ以外はNone]
//   補足: [filesystemのcanonicalizeやentry存在確認は行わない]
// }
fn lexical_relative(root: &Path, path: &Path) -> Option<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let mut clean = PathBuf::new();
    for component in absolute.strip_prefix(root).ok()?.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !clean.pop() {
                    return None;
                }
            }
            Component::Normal(part) => clean.push(part),
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(clean)
}

// {
//   責務: [relative_entry: root配下のpathをarchive entry用relative pathへ変換する]
//   引数: [root: archive root directory, path: archiveへ格納するpath]
//   戻り値: [PathBuf: relative archive entry path]
//   エラー: [RowlyxError: pathがroot配下にない]
// }
fn relative_entry(root: &Path, path: &Path) -> Result<PathBuf, RowlyxError> {
    lexical_relative(root, path)
        .ok_or_else(|| RowlyxError::InvalidReference(path.display().to_string()))
}

// {
//   責務: [safe_relative_path: archive entry pathがrelativeな通常pathだけで構成されるか判定する]
//   処理: [empty、backslash、rooted / drive形式、componentsで検出されるCurDir / ParentDir / Prefixを拒否する]
//   引数: [path: 検証するentry path]
//   戻り値: [bool: 安全なrelative pathならtrue]
//   補足: [Pathがembedded / trailing `.` componentを正規化する場合、その表記は受理される]
// }
fn safe_relative_path(path: &Path) -> bool {
    let text = path.to_string_lossy();
    !path.as_os_str().is_empty()
        && !text.contains('\\')
        && !text.starts_with('/')
        && !text.as_bytes().get(1).is_some_and(|byte| *byte == b':')
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

// {
//   責務: [zip_name: platform pathをZIP標準のslash区切りentry名へ変換する]
//   引数: [path: ZIP entryにするpath]
//   戻り値: [String: slash区切りのentry名]
// }
fn zip_name(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

// {
//   責務: [io_error: pathを含むIO errorをRowlyxErrorへ変換する]
//   引数: [path: 失敗したpath, error: 発生したIO error]
//   戻り値: [RowlyxError: pathとerror messageを保持するIo variant]
// }
fn io_error(path: &Path, error: io::Error) -> RowlyxError {
    RowlyxError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}
// {
//   責務: [zip_error: ZIP library errorをRowlyxErrorへ変換する]
//   引数: [error: 発生したZIP error]
//   戻り値: [RowlyxError: error messageを保持するArchive variant]
// }
fn zip_error(error: zip::result::ZipError) -> RowlyxError {
    RowlyxError::Archive(error.to_string())
}

#[derive(Debug, Error)]
/// ```text
/// 責務: [RowlyxError: project package / archive操作で呼出元へ返す失敗]
/// 補足: [Project、IO、ZIP library error、entry安全性、manifest検証、参照、symlink、展開先の失敗を区別する]
/// ```
pub enum RowlyxError {
    /// project manifestの読込・検証失敗。
    #[error("project error: {0}")]
    Project(#[from] crate::project::ProjectError),
    /// pathに対するfile / directory操作の失敗。
    #[error("failed to access `{path}`: {message}")]
    Io { path: String, message: String },
    /// ZIP library operationがZipErrorを返した失敗。
    #[error("invalid or damaged rowlyx archive: {0}")]
    Archive(String),
    /// archive entry pathがrelative安全条件を満たさない。
    #[error("unsafe archive entry path `{0}`")]
    UnsafeEntry(String),
    /// archive内で同じentry名が重複している。
    #[error("archive contains duplicate entry `{0}`")]
    DuplicateEntry(String),
    /// archive root直下の非directory `.rwprj` manifest数が1件ではない。
    #[error("archive must contain exactly one `.rwprj` manifest, found {0}")]
    ProjectDefinitionCount(usize),
    /// archive内manifestのJSONまたはschemaが不正。
    #[error("invalid project manifest inside archive: {0}")]
    Manifest(String),
    /// archive出力pathが無効、project dataと衝突、またはreferenceの種別が実体と合わない。
    #[error("project reference is invalid or escapes its root: {0}")]
    InvalidReference(String),
    /// symbolic linkを安全にpack / extractできない。
    #[error("project path is a symbolic link and cannot be packaged safely: {0}")]
    UnsupportedLink(String),
    /// extract destinationが空ではない。
    #[error("extract destination is not empty: {0}")]
    DestinationNotEmpty(String),
}

#[cfg(test)]
mod tests;
