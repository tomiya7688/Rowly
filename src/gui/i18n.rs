// 画面文字のカタログ（docs/LOCALIZATION.md）。
// キーと言語から文を取り出し、名前付き引数を置き換え、英語の保険の使用を記録する。

use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[path = "i18n/de.rs"]
mod de;
#[path = "i18n/en.rs"]
mod en;
#[path = "i18n/es.rs"]
mod es;
#[path = "i18n/fr.rs"]
mod fr;
#[path = "i18n/it.rs"]
mod it;
#[path = "i18n/ja.rs"]
mod ja;
#[path = "i18n/ko.rs"]
mod ko;
#[path = "i18n/pt_br.rs"]
mod pt_br;
#[path = "i18n/ru.rs"]
mod ru;
#[path = "i18n/zh_hans.rs"]
mod zh_hans;
#[path = "i18n/zh_hant.rs"]
mod zh_hant;

// {
//   責務: [Language: 画面に出せる表示言語を識別する。]
//   選択肢: [En: 英語（基準）。 Ja: 日本語。 ZhHans: 中国語（簡体字）。 ZhHant: 中国語（繁体字）。 Ko: 韓国語。 Es: スペイン語。 PtBr: ポルトガル語（ブラジル）。 De: ドイツ語。 Fr: フランス語。 It: イタリア語。 Ru: ロシア語。]
// }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    En,
    Ja,
    ZhHans,
    ZhHant,
    Ko,
    Es,
    PtBr,
    De,
    Fr,
    It,
    Ru,
}

// {
//   責務: [ALL_LANGUAGES: 言語メニューに並べる対応言語の一覧を定義する。]
// }
pub const ALL_LANGUAGES: [Language; 11] = [
    Language::En,
    Language::Ja,
    Language::ZhHans,
    Language::ZhHant,
    Language::Ko,
    Language::Es,
    Language::PtBr,
    Language::De,
    Language::Fr,
    Language::It,
    Language::Ru,
];

impl Language {
    // {
    //   責務: [code: 言語を設定ファイルに保存する識別子へ変換する。]
    //   処理: [variantごとに固定した識別子文字列を返す。]
    //   引数: [self: 変換する言語。]
    //   戻り値: [&'static str: en・ja・zh-Hans などの識別子。]
    // }
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ja => "ja",
            Self::ZhHans => "zh-Hans",
            Self::ZhHant => "zh-Hant",
            Self::Ko => "ko",
            Self::Es => "es",
            Self::PtBr => "pt-BR",
            Self::De => "de",
            Self::Fr => "fr",
            Self::It => "it",
            Self::Ru => "ru",
        }
    }

    // {
    //   責務: [from_code: 識別子文字列を対応する言語へ変換する。]
    //   処理: [一覧から識別子が一致する言語を探す。]
    //   引数: [code: 設定ファイルなどの識別子。]
    //   戻り値: [Option<Self>: 一致した言語。不明ならNone。]
    // }
    pub fn from_code(code: &str) -> Option<Self> {
        ALL_LANGUAGES
            .into_iter()
            .find(|language| language.code() == code)
    }

    // {
    //   責務: [native_name: 言語メニューに出す母語の表記を返す。]
    //   処理: [variantごとに固定した母語名を返す。]
    //   引数: [self: 表記を取り出す言語。]
    //   戻り値: [&'static str: 日本語・Deutsch・Español などの母語名。]
    // }
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ja => "日本語",
            Self::ZhHans => "简体中文",
            Self::ZhHant => "繁體中文",
            Self::Ko => "한국어",
            Self::Es => "Español",
            Self::PtBr => "Português (Brasil)",
            Self::De => "Deutsch",
            Self::Fr => "Français",
            Self::It => "Italiano",
            Self::Ru => "Русский",
        }
    }

    // {
    //   責務: [table: 言語に対応する文の対応表を返す。]
    //   処理: [variantごとに翻訳ファイルの表を選ぶ。]
    //   引数: [self: 対応表を取り出す言語。]
    //   戻り値: [&'static [(&str, &str)]: キーと文の組の一覧。]
    // }
    fn table(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::En => en::TABLE,
            Self::Ja => ja::TABLE,
            Self::ZhHans => zh_hans::TABLE,
            Self::ZhHant => zh_hant::TABLE,
            Self::Ko => ko::TABLE,
            Self::Es => es::TABLE,
            Self::PtBr => pt_br::TABLE,
            Self::De => de::TABLE,
            Self::Fr => fr::TABLE,
            Self::It => it::TABLE,
            Self::Ru => ru::TABLE,
        }
    }
}

// {
//   責務: [FALLBACKS: 英語の保険が使われた（言語, キー）を記録する。]
// }
static FALLBACKS: Mutex<Vec<(Language, String)>> = Mutex::new(Vec::new());

// {
//   責務: [lookup: 指定言語の対応表からキーの文を探す。]
//   処理: [表を線形に検索し、空でない文だけを返す。]
//   引数: [language: 探す言語。 key: カタログのキー。]
//   戻り値: [Option<&'static str>: 見つかった文。無い・空ならNone。]
// }
fn lookup(language: Language, key: &str) -> Option<&'static str> {
    language
        .table()
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, text)| *text)
        .filter(|text| !text.is_empty())
}

// {
//   責務: [tr: キーから現在言語の文を取り出す。]
//   処理: [指定言語の文を返す。無ければ英語の文を返し、保険の使用を記録する。英語にも無ければキー自体を返す。]
//   引数: [language: 表示言語。 key: カタログのキー。]
//   戻り値: [String: 画面に出す文。]
//   副作用: [保険が使われたとき、FALLBACKSへ記録する。]
// }
pub fn tr(language: Language, key: &str) -> String {
    if let Some(text) = lookup(language, key) {
        return text.to_owned();
    }
    if let Ok(mut records) = FALLBACKS.lock() {
        // 同じ組は1回だけ記録し、毎フレームの呼び出しで増え続けないようにする
        if !records.iter().any(|(l, k)| *l == language && k == key) {
            records.push((language, key.to_owned()));
        }
    }
    lookup(Language::En, key).unwrap_or(key).to_owned()
}

// {
//   責務: [tr_args: 文の名前付き引数 {name} を値で置き換える。]
//   処理: [trで文を取り出し、引数ごとに {name} を値へ置換する。]
//   引数: [language: 表示言語。 key: カタログのキー。 args: （引数名, 値）の一覧。]
//   戻り値: [String: 引数を埋めた文。]
// }
pub fn tr_args(language: Language, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = tr(language, key);
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

// {
//   責務: [fallback_records: これまでに記録された英語の保険の使用を返す。]
//   処理: [記録のコピーを返す。]
//   引数: []
//   戻り値: [Vec<(Language, String)>: 保険が使われた（言語, キー）の一覧。]
// }
#[cfg(test)]
pub fn fallback_records() -> Vec<(Language, String)> {
    FALLBACKS
        .lock()
        .map(|records| records.clone())
        .unwrap_or_default()
}

// {
//   責務: [language_from_locale: ロケール文字列（例 ja_JP.UTF-8）を対応言語へ変換する。]
//   処理: [文字コード・修飾子を除き、言語・文字体系・地域から対応言語を選ぶ。]
//   引数: [locale: LANGなどのロケール文字列。]
//   戻り値: [Option<Language>: 対応言語。一覧外ならNone。]
// }
pub fn language_from_locale(locale: &str) -> Option<Language> {
    let base = locale.split(['.', '@']).next().unwrap_or("");
    let lowered = base.replace('_', "-").to_lowercase();
    let mut parts = lowered.split('-');
    let primary = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    match primary {
        "en" => Some(Language::En),
        "ja" => Some(Language::Ja),
        "zh" => {
            let traditional = rest
                .iter()
                .any(|part| matches!(*part, "hant" | "tw" | "hk" | "mo"));
            Some(if traditional {
                Language::ZhHant
            } else {
                Language::ZhHans
            })
        }
        "ko" => Some(Language::Ko),
        "es" => Some(Language::Es),
        "pt" => Some(Language::PtBr),
        "de" => Some(Language::De),
        "fr" => Some(Language::Fr),
        "it" => Some(Language::It),
        "ru" => Some(Language::Ru),
        _ => None,
    }
}

// {
//   責務: [detect_os_language: OSの言語設定から既定の表示言語を選ぶ。]
//   処理: [LC_ALL・LC_MESSAGES・LANGの順に最初の対応言語を採用し、取れなければ英語にする。]
//   引数: []
//   戻り値: [Language: 既定の表示言語。]
// }
pub fn detect_os_language() -> Language {
    for name in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(name) {
            if let Some(language) = language_from_locale(&value) {
                return language;
            }
        }
    }
    Language::En
}

// {
//   責務: [settings_path: 利用者ごとの設定ファイルの場所を返す。]
//   処理: [XDG_CONFIG_HOME・APPDATA・HOME/.configの順に基準ディレクトリを選ぶ。]
//   引数: []
//   戻り値: [Option<PathBuf>: 設定ファイルのパス。基準が無ければNone。]
// }
pub fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("rowly").join("settings.json"))
}

// {
//   責務: [load_language_from: 設定ファイルから保存済みの言語を読む。]
//   処理: [JSONを読み、languageの識別子を対応言語へ変換する。]
//   引数: [path: 設定ファイルのパス。]
//   戻り値: [Option<Language>: 保存された言語。読めない・不明ならNone。]
// }
pub fn load_language_from(path: &Path) -> Option<Language> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    Language::from_code(value.get("language")?.as_str()?)
}

// {
//   責務: [save_language_to: 言語を設定ファイルへ保存する。]
//   処理: [既存の設定JSONを読み、languageだけ更新して書き戻す。]
//   引数: [path: 設定ファイルのパス。 language: 保存する言語。]
//   戻り値: [std::io::Result<()>: 保存の成否。]
//   副作用: [設定ファイルとその親ディレクトリを作成・更新する。]
// }
pub fn save_language_to(path: &Path, language: Language) -> std::io::Result<()> {
    let mut value = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    value["language"] = serde_json::Value::String(language.code().to_owned());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, value.to_string())
}

// {
//   責務: [initial_language: 起動時の表示言語を決める。]
//   処理: [保存済みの設定を優先し、読めなければOSの言語設定に従う。]
//   引数: []
//   戻り値: [Language: 起動時の表示言語。]
// }
pub fn initial_language() -> Language {
    settings_path()
        .and_then(|path| load_language_from(&path))
        .unwrap_or_else(detect_os_language)
}

// {
//   責務: [persist_language: 選んだ言語を利用者の設定へ保存する。失敗しても画面は動かす。]
//   処理: [設定パスを求めて保存し、失敗は無視する。]
//   引数: [language: 保存する言語。]
//   戻り値: [(): 無し。]
//   副作用: [設定ファイルを更新する。]
// }
pub fn persist_language(language: Language) {
    if let Some(path) = settings_path() {
        let _ = save_language_to(&path, language);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // {
    //   責務: [placeholders: 文に含まれる {name} の名前を並べて返す。]
    //   処理: [波括弧で囲まれた名前を出現順に集めて整列する。]
    //   引数: [text: 調べる文。]
    //   戻り値: [Vec<String>: 整列した引数名。]
    // }
    fn placeholders(text: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            let Some(end) = rest[start..].find('}') else {
                break;
            };
            names.push(rest[start + 1..start + end].to_owned());
            rest = &rest[start + end + 1..];
        }
        names.sort();
        names
    }

    // {
    //   責務: [every_language_has_every_key_with_same_placeholders: 全キーが11言語に空でない文を持ち、引数名がenと一致することを確かめる。]
    // }
    #[test]
    fn every_language_has_every_key_with_same_placeholders() {
        assert_eq!(ALL_LANGUAGES.len(), 11);
        for language in ALL_LANGUAGES {
            let table = language.table();
            assert_eq!(table.len(), en::TABLE.len(), "{language:?} のキー数");
            for (key, english) in en::TABLE {
                let text = lookup(language, key)
                    .unwrap_or_else(|| panic!("{language:?} に {key} の文がありません"));
                assert_eq!(
                    placeholders(text),
                    placeholders(english),
                    "{language:?} {key}"
                );
            }
        }
    }

    // {
    //   責務: [keys_are_lowercase_dotted_and_unique: キー名が英小文字・数字・_・ドットだけで重複しないことを確かめる。]
    // }
    #[test]
    fn keys_are_lowercase_dotted_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (key, _) in en::TABLE {
            assert!(
                key.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_'),
                "{key}"
            );
            assert!(seen.insert(*key), "重複 {key}");
        }
    }

    // {
    //   責務: [fallback_is_recorded_and_not_used_for_real_keys: 保険が記録されること、実在のキーでは使われないことを確かめる。]
    // }
    #[test]
    fn fallback_is_recorded_and_not_used_for_real_keys() {
        assert_eq!(tr(Language::Ja, "test.missing.key"), "test.missing.key");
        assert!(
            fallback_records()
                .iter()
                .any(|(_, key)| key == "test.missing.key")
        );
        for language in ALL_LANGUAGES {
            for (key, _) in en::TABLE {
                tr(language, key);
            }
        }
        let unexpected: Vec<_> = fallback_records()
            .into_iter()
            .filter(|(_, key)| key != "test.missing.key")
            .collect();
        assert!(
            unexpected.is_empty(),
            "英語の保険が使われました: {unexpected:?}"
        );
    }

    // {
    //   責務: [switching_language_changes_every_target_string: 言語を変えると全キーの文が変わる（enと同一の例外を除く）ことと、名前付き引数の置換を確かめる。]
    // }
    #[test]
    fn switching_language_changes_every_target_string() {
        assert_eq!(tr(Language::En, "menu.file"), "File");
        assert_eq!(tr(Language::Ja, "menu.file"), "ファイル");
        assert_eq!(tr(Language::De, "menu.file"), "Datei");
        // 履歴パネルなど既存の日本語の文は維持する
        assert_eq!(tr(Language::Ja, "history.close"), "閉じる");
        assert_eq!(
            tr_args(
                Language::En,
                "status.dimensions",
                &[("rows", "3"), ("columns", "2")]
            ),
            "3 rows × 2 columns"
        );
        assert_eq!(
            tr_args(
                Language::Ja,
                "status.dimensions",
                &[("rows", "3"), ("columns", "2")]
            ),
            "3 行 × 2 列"
        );
        // 非英語の言語は、英語と同じ文のキーが少数（OK・Source など固有名）に限られる
        for language in ALL_LANGUAGES.into_iter().filter(|l| *l != Language::En) {
            let same = en::TABLE
                .iter()
                .filter(|(key, english)| lookup(language, key) == Some(*english))
                .count();
            assert!(
                same <= 12,
                "{language:?} は英語のままの文が多すぎます: {same}"
            );
        }
    }

    // {
    //   責務: [source_keys_exist_in_catalog: src/gui 配下のソースに書かれたカタログのキーがenに存在することを確かめる。]
    // }
    #[test]
    fn source_keys_exist_in_catalog() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![root.join("gui.rs")];
        for entry in std::fs::read_dir(root.join("gui")).expect("src/gui") {
            let path = entry.expect("entry").path();
            if path.extension().is_some_and(|ext| ext == "rs") && !path.ends_with("i18n.rs") {
                files.push(path);
            }
        }
        let mut checked = 0;
        for file in files {
            let text = std::fs::read_to_string(&file).expect("read");
            for piece in text.split('"').skip(1).step_by(2) {
                let is_key = [
                    "menu.",
                    "toolbar.",
                    "history.",
                    "filter.",
                    "status.",
                    "view.",
                    "transform.",
                ]
                .iter()
                .any(|prefix| piece.starts_with(prefix))
                    && piece.chars().all(|c| {
                        c.is_ascii_lowercase() || c == '.' || c == '_' || c.is_ascii_digit()
                    });
                if is_key {
                    checked += 1;
                    assert!(
                        en::TABLE.iter().any(|(key, _)| *key == piece),
                        "{} のキー {piece} がカタログにありません",
                        file.display()
                    );
                }
            }
        }
        assert!(checked > 30, "キー参照が少なすぎます: {checked}");
    }

    // {
    //   責務: [locale_detection_and_settings_roundtrip: OSロケールの対応付けと設定の保存・読込・失敗時の既定を確かめる。]
    // }
    #[test]
    fn locale_detection_and_settings_roundtrip() {
        assert_eq!(language_from_locale("ja_JP.UTF-8"), Some(Language::Ja));
        assert_eq!(language_from_locale("zh_TW.UTF-8"), Some(Language::ZhHant));
        assert_eq!(language_from_locale("zh_CN"), Some(Language::ZhHans));
        assert_eq!(language_from_locale("pt_PT"), Some(Language::PtBr));
        assert_eq!(language_from_locale("C"), None);
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("rowly").join("settings.json");
        assert_eq!(load_language_from(&path), None);
        save_language_to(&path, Language::Ko).expect("save");
        assert_eq!(load_language_from(&path), Some(Language::Ko));
        std::fs::write(&path, "not json").expect("write");
        assert_eq!(load_language_from(&path), None);
        std::fs::write(&path, r#"{"language":"xx"}"#).expect("write");
        assert_eq!(load_language_from(&path), None);
    }
}
