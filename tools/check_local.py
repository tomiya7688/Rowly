#!/usr/bin/env python3
# PR前のローカル簡易自己チェックの単一入口（#227）。
# 変更ファイルから必要な検査だけを選び、PASS/FAIL/SKIP/UNVERIFIEDのいずれかで結果を出す。
# ネットワークに接続せず、依存を導入せず、自動修正も git add もしない。
# 合否規則は judge_summary の一箇所だけに置く。CIと別の合否規則は作らない。

import argparse
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

PASS = "PASS"
FAIL = "FAIL"
SKIP = "SKIP"
UNVERIFIED = "UNVERIFIED"

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_BASE = "origin/main"
# 失敗時に表示する出力の末尾行数
OUTPUT_TAIL_LINES = 30
# Rustのビルドと依存解決に影響する設定ファイル名
RUST_CONFIG_NAMES = {"Cargo.toml", "Cargo.lock", "rust-toolchain", "rust-toolchain.toml"}
# Python構文検査の対象にするトップディレクトリ
PYTHON_DIRS = ("python", "tools")


# {
#   "責務": {"CheckResult": "一つの検査の名前、判定、理由、再実行コマンドを保持する"},
#   "フィールド": {
#     "name": "検査名",
#     "status": "PASS、FAIL、SKIP、UNVERIFIEDのいずれか",
#     "reason": "判定理由。SKIPでは一行で書く",
#     "command": "再実行に使うコマンド。無ければ空文字"
#   },
#   "副作用": {},
#   "エラー": {},
#   "補足": ["frozenのため生成後に値を変えない"]
# }
@dataclass(frozen=True)
class CheckResult:
    # 検査名
    name: str
    # 判定（PASS、FAIL、SKIP、UNVERIFIEDのいずれか）
    status: str
    # 判定理由
    reason: str
    # 再実行に使うコマンド
    command: str = ""


# {
#   "責務": {"is_rust_path": "パスがRustのビルドや検査に影響するかを判定する"},
#   "処理": ["拡張子が.rsなら真を返す", "ビルド設定ファイル名に一致すれば真を返す", "それ以外は偽を返す"],
#   "引数": {"path": "リポジトリ直下からの相対パス（/区切り）"},
#   "戻り値": {"bool": "Rustの検査対象なら真"},
#   "副作用": {},
#   "エラー": {}
# }
def is_rust_path(path: str) -> bool:
    # Rustソースとテストは拡張子で判定する
    if path.endswith(".rs"):
        return True
    # 依存解決とビルド結果を変える設定ファイルも対象にする
    return Path(path).name in RUST_CONFIG_NAMES


# {
#   "責務": {"is_top_level_test": "tests直下の統合テストファイルかを判定する"},
#   "処理": ["tests/直下の.rsファイルなら真を返す", "それ以外は偽を返す"],
#   "引数": {"path": "リポジトリ直下からの相対パス（/区切り）"},
#   "戻り値": {"bool": "tests直下の.rsファイルなら真"},
#   "副作用": {},
#   "エラー": {},
#   "補足": ["tests配下の深い場所やfixtureは統合テストの単位にできないため偽にする"]
# }
def is_top_level_test(path: str) -> bool:
    return path.startswith("tests/") and path.count("/") == 1 and path.endswith(".rs")


# {
#   "責務": {"cargo_test_args": "変更されたRustファイルから cargo test に渡す対象選択の引数を作る"},
#   "処理": [
#     "tests直下の統合テストを --test の名前として一つずつ集める",
#     "統合テスト以外のRustファイルが一つでもあれば --lib を含める",
#     "--lib を先頭に置き、--test の組を後ろに続ける"
#   ],
#   "引数": {"rust_paths": "変更されたRustファイルの相対パス一覧（空でないこと）"},
#   "戻り値": {"args": "cargo test に渡す引数の一覧"},
#   "副作用": {},
#   "エラー": {},
#   "補足": [
#     "src/の変更で統合テストは絞らない。統合テストは公開APIを通すため、ここでは絞らずCIで全件を実行する",
#     "絞り込みの範囲は --lib で止める。依存関係の解析はしない"
#   ]
# }
def cargo_test_args(rust_paths: list[str]) -> list[str]:
    # 統合テストのファイル名（拡張子を除く）を集める
    test_names = sorted({Path(p).stem for p in rust_paths if is_top_level_test(p)})
    # 統合テスト以外の変更があれば、ライブラリの単体テストを含める
    needs_lib = any(not is_top_level_test(p) for p in rust_paths)
    args = ["--lib"] if needs_lib else []
    for name in test_names:
        args += ["--test", name]
    return args


# {
#   "責務": {"python_targets": "構文検査の対象となるPythonファイルを選ぶ"},
#   "処理": ["拡張子が.pyで、先頭ディレクトリがpython/またはtools/のものを残す"],
#   "引数": {"paths": "リポジトリ直下からの相対パス一覧"},
#   "戻り値": {"targets": "構文検査の対象パス一覧"},
#   "副作用": {},
#   "エラー": {}
# }
def python_targets(paths: list[str]) -> list[str]:
    return [p for p in paths if p.endswith(".py") and p.split("/")[0] in PYTHON_DIRS]


# {
#   "責務": {"is_tool_missing": "外部ツールが未導入であることを示す出力かを判定する"},
#   "処理": ["既知の未導入メッセージを出力から探す", "見つかれば真を返す"],
#   "引数": {"output": "標準出力と標準エラーを連結した文字列"},
#   "戻り値": {"bool": "未導入と判断できれば真"},
#   "副作用": {},
#   "エラー": {},
#   "補足": ["rustupの代理コマンドが出す文言を対象にする。文言が変われば追記する"]
# }
def is_tool_missing(output: str) -> bool:
    markers = ("no such command", "is not installed")
    return any(marker in output for marker in markers)


# {
#   "責務": {"judge_process": "外部プロセスの終了コードと出力から一つの検査結果を作る"},
#   "処理": [
#     "未導入フラグが真ならUNVERIFIEDを返す",
#     "終了コードが0ならPASSを返す",
#     "それ以外はFAILとし、出力の末尾を理由に含める"
#   ],
#   "引数": {
#     "name": "検査名",
#     "command": "実行したargv",
#     "returncode": "終了コード。起動できなかった時は負の値",
#     "output": "標準出力と標準エラーを連結した文字列",
#     "missing": "ツールが未導入ならtrue"
#   },
#   "戻り値": {"result": "判定済みのCheckResult"},
#   "副作用": {},
#   "エラー": {}
# }
def judge_process(name: str, command: list[str], returncode: int, output: str, missing: bool = False) -> CheckResult:
    command_text = " ".join(command)
    if missing:
        return CheckResult(name, UNVERIFIED, f"実行できませんでした（ツール未導入の可能性）: {output.strip()}", command_text)
    if returncode == 0:
        return CheckResult(name, PASS, "終了コード 0")
    # 出力が長い時は末尾だけを理由に含める
    tail = "\n".join(output.splitlines()[-OUTPUT_TAIL_LINES:])
    return CheckResult(name, FAIL, f"終了コード {returncode}\n{tail}", command_text)


# {
#   "責務": {"run_check": "外部コマンドを一つ実行し、その結果を判定する"},
#   "処理": ["リポジトリ直下をcwdにしてコマンドを実行する", "起動できなければUNVERIFIEDとして判定する", "終了コードと出力をjudge_processへ渡す"],
#   "引数": {"name": "検査名", "command": "実行するargv"},
#   "戻り値": {"result": "判定済みのCheckResult"},
#   "副作用": {"子プロセス": "コマンドを一つ起動する。ネットワークは使わない想定で、cargoには--offlineを付ける"},
#   "エラー": {"OSError": "起動できない場合はUNVERIFIEDとして返し、例外を外へ出さない"}
# }
def run_check(name: str, command: list[str]) -> CheckResult:
    try:
        proc = subprocess.run(
            command,
            cwd=REPO_ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
    except OSError as exc:
        return judge_process(name, command, -1, str(exc), missing=True)
    output = proc.stdout + proc.stderr
    missing = proc.returncode != 0 and is_tool_missing(output)
    return judge_process(name, command, proc.returncode, output, missing)


# {
#   "責務": {"check_python_syntax": "指定したPythonファイルの構文を読み取り専用で検査する"},
#   "処理": ["各ファイルのバイト列をcompileへ渡す", "構文エラーを行番号付きで集める", "エラーが無ければPASS、あればFAILを返す"],
#   "引数": {"paths": "リポジトリ直下からの相対パス一覧（存在するファイルのみ）"},
#   "戻り値": {"result": "判定済みのCheckResult"},
#   "副作用": {"ファイル": "読み取りのみ。__pycache__を作らない"},
#   "エラー": {"SyntaxError": "構文エラーは結果のFAIL理由として返す", "ValueError": "NULL文字を含むファイルはFAILとして返す"},
#   "補足": ["python -m py_compile と同じ構文検査を行うが、.pycを書き出さないためcompileを直接使う"]
# }
def check_python_syntax(paths: list[str]) -> CheckResult:
    errors: list[str] = []
    for rel in paths:
        source = (REPO_ROOT / rel).read_bytes()
        try:
            compile(source, rel, "exec", dont_inherit=True)
        except (SyntaxError, ValueError) as exc:
            line = getattr(exc, "lineno", None)
            errors.append(f"{rel}:{line}: {exc.msg if isinstance(exc, SyntaxError) else exc}")
    command = "python3 -m py_compile " + " ".join(paths)
    if errors:
        return CheckResult("Python構文検査", FAIL, "\n".join(errors), command)
    return CheckResult("Python構文検査", PASS, f"{len(paths)}件に構文エラーなし", command)


# {
#   "責務": {"judge_summary": "全検査結果から総合判定と終了コードを決める。合否規則の唯一の定義箇所"},
#   "処理": [
#     "検査結果が空ならFAILとする（対象0件は成功扱いにしない）",
#     "FAILが一つでもあれば総合はFAILとする",
#     "UNVERIFIEDが一つでもあれば総合はUNVERIFIEDとする",
#     "PASSが一つでもあれば総合はPASS、すべてSKIPなら総合はSKIPとする",
#     "総合がPASSかSKIPなら終了コード0、それ以外は1を返す",
#     "件数を含む一行の要約を作る"
#   ],
#   "引数": {"results": "全検査のCheckResultの一覧"},
#   "戻り値": {"summary": "一行の要約", "exit_code": "プロセスの終了コード（0または1）"},
#   "副作用": {},
#   "エラー": {},
#   "補足": ["SKIPは失敗ではない。SKIPには理由を必ず付ける"]
# }
def judge_summary(results: list[CheckResult]) -> tuple[str, int]:
    counts = {status: sum(1 for r in results if r.status == status) for status in (PASS, FAIL, SKIP, UNVERIFIED)}
    if not results:
        overall = FAIL
    elif counts[FAIL]:
        overall = FAIL
    elif counts[UNVERIFIED]:
        overall = UNVERIFIED
    elif counts[PASS]:
        overall = PASS
    else:
        overall = SKIP
    exit_code = 0 if overall in (PASS, SKIP) else 1
    summary = (
        f"総合: {overall}（PASS {counts[PASS]} / FAIL {counts[FAIL]} / "
        f"SKIP {counts[SKIP]} / UNVERIFIED {counts[UNVERIFIED]}）"
    )
    return summary, exit_code


# {
#   "責務": {"format_result": "一つの検査結果を表示用の複数行文字列にする"},
#   "処理": ["判定と検査名の行を作る", "理由があれば字下げして続ける", "FAILとUNVERIFIEDには再実行コマンドを付ける"],
#   "引数": {"result": "表示する CheckResult"},
#   "戻り値": {"text": "表示用の文字列"},
#   "副作用": {},
#   "エラー": {}
# }
def format_result(result: CheckResult) -> str:
    lines = [f"[{result.status}] {result.name}"]
    if result.reason:
        lines.append("  " + result.reason.replace("\n", "\n  "))
    if result.status in (FAIL, UNVERIFIED) and result.command:
        lines.append(f"  再実行: {result.command}")
    return "\n".join(lines)


# {
#   "責務": {"collect_changed_files": "基準との差分と作業ツリーの変更からファイル一覧を集める"},
#   "処理": [
#     "基準...HEADのコミット済み差分を取得する",
#     "HEADとの差分（ステージ済みと未ステージ）を取得する",
#     "未追跡で無視されていないファイルを取得する",
#     "和集合を重複なく整列して返す"
#   ],
#   "引数": {"base": "比較基準のgit ref"},
#   "戻り値": {"files": "変更ファイルの相対パス一覧", "error": "収集に失敗した理由。成功時は空文字"},
#   "副作用": {},
#   "エラー": {"git失敗": "基準が存在しない等でgitが失敗したらerrorを返す"},
#   "補足": ["core.quotePathを無効にし、日本語のファイル名を引用符なしで扱う"]
# }
def collect_changed_files(base: str) -> tuple[list[str], str]:
    commands = [
        ["git", "-c", "core.quotePath=false", "diff", "--name-only", f"{base}...HEAD"],
        ["git", "-c", "core.quotePath=false", "diff", "--name-only", "HEAD"],
        ["git", "-c", "core.quotePath=false", "ls-files", "--others", "--exclude-standard"],
    ]
    found: set[str] = set()
    for command in commands:
        try:
            proc = subprocess.run(
                command,
                cwd=REPO_ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
        except OSError as exc:
            return [], f"gitを実行できません: {exc}"
        if proc.returncode != 0:
            return [], f"{' '.join(command)} が失敗しました: {proc.stderr.strip()}"
        found.update(line for line in proc.stdout.splitlines() if line)
    return sorted(found), ""


# {
#   "責務": {"build_results": "変更ファイルに応じて必要な検査を選び、実行して結果の一覧を作る"},
#   "処理": [
#     "変更ファイルを収集し、失敗または0件ならFAILの結果を一件返す",
#     "git diff --check は常に実行する",
#     "Rustの変更があればcargo fmtとcargo testを実行し、無ければSKIPにする",
#     "python/とtools/のPython変更があれば構文検査を行い、無ければSKIPにする"
#   ],
#   "引数": {"base": "比較基準のgit ref"},
#   "戻り値": {"results": "全検査のCheckResultの一覧"},
#   "副作用": {"子プロセス": "git、cargoを起動する。cargo testはtarget/を更新する"},
#   "エラー": {"収集失敗": "基準が見つからない等はFAILの結果として返す"}
# }
def build_results(base: str) -> list[CheckResult]:
    files, error = collect_changed_files(base)
    if error:
        return [CheckResult("変更ファイルの収集", FAIL, error + "\n基準は --base で指定できます（git fetchは行いません）")]
    existing = [p for p in files if (REPO_ROOT / p).is_file()]
    if not existing:
        return [CheckResult("変更ファイルの収集", FAIL, "検査対象が0件です（基準との差分も作業ツリーの変更もありません）")]

    results = [run_check("git diff --check", ["git", "diff", "--check", base])]

    rust_paths = [p for p in existing if is_rust_path(p)]
    if rust_paths:
        results.append(run_check("cargo fmt", ["cargo", "fmt", "--all", "--", "--check"]))
        results.append(run_check("cargo test", ["cargo", "test", "--locked", "--offline", *cargo_test_args(rust_paths)]))
    else:
        results.append(CheckResult("cargo fmt", SKIP, "Rustの変更がありません"))
        results.append(CheckResult("cargo test", SKIP, "Rustの変更がありません"))

    targets = python_targets(existing)
    if targets:
        results.append(check_python_syntax(targets))
    else:
        results.append(CheckResult("Python構文検査", SKIP, "python/とtools/のPython変更がありません"))
    return results


# {
#   "責務": {"main": "ローカル簡易自己チェックを実行し、結果と総合判定を表示して終了コードを返す"},
#   "処理": ["引数を読む", "build_resultsで検査を実行する", "各結果を表示する", "judge_summaryで要約と終了コードを決める"],
#   "引数": {"argv": "コマンドライン引数。省略時はsys.argvを使う"},
#   "戻り値": {"exit_code": "0はPASSまたはSKIP、1はFAILまたはUNVERIFIED"},
#   "副作用": {"標準出力": "検査結果と要約を表示する"},
#   "エラー": {"引数不正": "argparseが終了コード2で終了する"}
# }
def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="PR前のローカル簡易自己チェック")
    parser.add_argument("--base", default=DEFAULT_BASE, help="比較基準のgit ref（既定: origin/main）")
    args = parser.parse_args(argv)

    results = build_results(args.base)
    for result in results:
        print(format_result(result))
    summary, exit_code = judge_summary(results)
    print(summary)
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
