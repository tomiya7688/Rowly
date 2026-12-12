#!/usr/bin/env python3
# tools/check_local.py の判定関数の単体テスト（#227）。
# 外部コマンド（git、cargo）は呼ばず、判定と選択の関数だけを検証する。
# 実行: python3 -m unittest discover -s tests -p "test_check_local.py"

import importlib.util
import unittest
from pathlib import Path

_MODULE_PATH = Path(__file__).resolve().parent.parent / "tools" / "check_local.py"
_spec = importlib.util.spec_from_file_location("check_local", _MODULE_PATH)
check_local = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(check_local)

PASS = check_local.PASS
FAIL = check_local.FAIL
SKIP = check_local.SKIP
UNVERIFIED = check_local.UNVERIFIED


# {
#   "責務": {"JudgeSummaryTest": "総合判定と終了コードの規則を検証する"},
#   "補足": ["合否規則は judge_summary の一箇所だけにあるため、ここで網羅する"]
# }
class JudgeSummaryTest(unittest.TestCase):
    # {
    #   "責務": {"test_all_pass_exits_zero": "すべてPASSなら総合PASSで終了コード0になることを確認する"},
    #   "処理": ["PASSだけの結果を判定する", "総合がPASSで終了コードが0であることを確認する"]
    # }
    def test_all_pass_exits_zero(self) -> None:
        summary, code = check_local.judge_summary([
            check_local.CheckResult("a", PASS, "ok"),
            check_local.CheckResult("b", PASS, "ok"),
        ])
        self.assertEqual(code, 0)
        self.assertIn("総合: PASS", summary)
        self.assertNotIn("\n", summary)

    # {
    #   "責務": {"test_one_fail_exits_nonzero": "PASSの中に一件でもFAILがあれば終了コード1になることを確認する"},
    #   "処理": ["FAILを含む結果を判定する", "総合がFAILで終了コードが1であることを確認する"]
    # }
    def test_one_fail_exits_nonzero(self) -> None:
        summary, code = check_local.judge_summary([
            check_local.CheckResult("a", PASS, "ok"),
            check_local.CheckResult("b", FAIL, "終了コード 1"),
        ])
        self.assertEqual(code, 1)
        self.assertIn("総合: FAIL", summary)
        self.assertIn("FAIL 1", summary)

    # {
    #   "責務": {"test_unverified_exits_nonzero": "実行できなかった検査があれば成功扱いにしないことを確認する"},
    #   "処理": ["UNVERIFIEDを含む結果を判定する", "総合がUNVERIFIEDで終了コードが1であることを確認する"]
    # }
    def test_unverified_exits_nonzero(self) -> None:
        summary, code = check_local.judge_summary([
            check_local.CheckResult("a", PASS, "ok"),
            check_local.CheckResult("b", UNVERIFIED, "未導入"),
        ])
        self.assertEqual(code, 1)
        self.assertIn("総合: UNVERIFIED", summary)

    # {
    #   "責務": {"test_skip_does_not_fail": "SKIPは失敗にならないことを確認する"},
    #   "処理": ["PASSとSKIPの混在を判定する", "終了コードが0であることを確認する"]
    # }
    def test_skip_does_not_fail(self) -> None:
        summary, code = check_local.judge_summary([
            check_local.CheckResult("a", PASS, "ok"),
            check_local.CheckResult("b", SKIP, "Rustの変更がありません"),
        ])
        self.assertEqual(code, 0)
        self.assertIn("SKIP 1", summary)

    # {
    #   "責務": {"test_all_skip_is_skip": "すべてSKIPなら総合SKIPで終了コード0になることを確認する"},
    #   "処理": ["SKIPだけの結果を判定する", "総合がSKIPで終了コードが0であることを確認する"]
    # }
    def test_all_skip_is_skip(self) -> None:
        summary, code = check_local.judge_summary([check_local.CheckResult("a", SKIP, "理由")])
        self.assertEqual(code, 0)
        self.assertIn("総合: SKIP", summary)

    # {
    #   "責務": {"test_empty_results_fail": "検査が一件も無い時はFAILになることを確認する"},
    #   "処理": ["空の結果を判定する", "総合がFAILで終了コードが1であることを確認する"]
    # }
    def test_empty_results_fail(self) -> None:
        summary, code = check_local.judge_summary([])
        self.assertEqual(code, 1)
        self.assertIn("総合: FAIL", summary)


# {
#   "責務": {"JudgeProcessTest": "外部プロセスの終了コードと出力からの判定を検証する"},
#   "補足": ["subprocessは起動せず、戻り値だけを与える"]
# }
class JudgeProcessTest(unittest.TestCase):
    # {
    #   "責務": {"test_zero_return_is_pass": "終了コード0はPASSになることを確認する"},
    #   "処理": ["終了コード0を判定する", "PASSになることを確認する"]
    # }
    def test_zero_return_is_pass(self) -> None:
        result = check_local.judge_process("x", ["cargo", "fmt"], 0, "")
        self.assertEqual(result.status, PASS)

    # {
    #   "責務": {"test_nonzero_return_is_fail_with_tail": "非0はFAILになり、再実行コマンドと出力の末尾を含むことを確認する"},
    #   "処理": ["長い出力付きで終了コード1を判定する", "FAILと再実行コマンドを確認する", "末尾の行だけが含まれることを確認する"]
    # }
    def test_nonzero_return_is_fail_with_tail(self) -> None:
        output = "\n".join(f"line{i}" for i in range(100))
        result = check_local.judge_process("x", ["git", "diff", "--check"], 2, output)
        self.assertEqual(result.status, FAIL)
        self.assertEqual(result.command, "git diff --check")
        self.assertIn("line99", result.reason)
        self.assertNotIn("line0\n", result.reason)

    # {
    #   "責務": {"test_missing_tool_is_unverified": "未導入フラグが真ならUNVERIFIEDになることを確認する"},
    #   "処理": ["missingを真にして判定する", "UNVERIFIEDになることを確認する"]
    # }
    def test_missing_tool_is_unverified(self) -> None:
        result = check_local.judge_process("x", ["cargo", "fmt"], -1, "not found", missing=True)
        self.assertEqual(result.status, UNVERIFIED)

    # {
    #   "責務": {"test_tool_missing_markers": "rustupの未導入メッセージを検出することを確認する"},
    #   "処理": ["未導入の文言を判定する", "通常の失敗文言は検出しないことを確認する"]
    # }
    def test_tool_missing_markers(self) -> None:
        self.assertTrue(check_local.is_tool_missing("error: no such command: `fmt`"))
        self.assertTrue(check_local.is_tool_missing("error: 'cargo-fmt' is not installed for the toolchain"))
        self.assertFalse(check_local.is_tool_missing("Diff in src/lib.rs"))


# {
#   "責務": {"SelectionTest": "変更ファイルから検査対象を選ぶ規則を検証する"},
#   "補足": ["ファイル一覧は文字列だけで与え、ファイルシステムには触れない"]
# }
class SelectionTest(unittest.TestCase):
    # {
    #   "責務": {"test_is_rust_path": "Rustに関係するパスだけを真にすることを確認する"},
    #   "処理": ["Rustソース、設定、無関係なファイルを判定する", "期待どおりの真偽を確認する"]
    # }
    def test_is_rust_path(self) -> None:
        self.assertTrue(check_local.is_rust_path("src/lib.rs"))
        self.assertTrue(check_local.is_rust_path("Cargo.lock"))
        self.assertTrue(check_local.is_rust_path("Cargo.toml"))
        self.assertFalse(check_local.is_rust_path("docs/CI.md"))
        self.assertFalse(check_local.is_rust_path("python/requirements.txt"))

    # {
    #   "責務": {"test_cargo_test_args_lib_only": "src変更では --lib だけを選ぶことを確認する"},
    #   "処理": ["src配下のRustファイルで引数を作る", "--lib だけになることを確認する"]
    # }
    def test_cargo_test_args_lib_only(self) -> None:
        self.assertEqual(check_local.cargo_test_args(["src/lib.rs"]), ["--lib"])

    # {
    #   "責務": {"test_cargo_test_args_integration_only": "tests直下の変更では対応する --test だけを選ぶことを確認する"},
    #   "処理": ["tests直下の2ファイルで引数を作る", "--test の組だけになることを確認する"]
    # }
    def test_cargo_test_args_integration_only(self) -> None:
        self.assertEqual(
            check_local.cargo_test_args(["tests/view_style.rs", "tests/chart_render.rs"]),
            ["--test", "chart_render", "--test", "view_style"],
        )

    # {
    #   "責務": {"test_cargo_test_args_mixed": "混在時は --lib を先頭に置き、統合テストを続けることを確認する"},
    #   "処理": ["srcとtests直下の変更で引数を作る", "--lib の後に --test が続くことを確認する"]
    # }
    def test_cargo_test_args_mixed(self) -> None:
        self.assertEqual(
            check_local.cargo_test_args(["src/a.rs", "tests/view_style.rs"]),
            ["--lib", "--test", "view_style"],
        )

    # {
    #   "責務": {"test_cargo_test_args_fixture_uses_lib": "tests配下の深い変更は統合テストに絞らず --lib にすることを確認する"},
    #   "処理": ["fixtureのRustファイルで引数を作る", "--lib になることを確認する"]
    # }
    def test_cargo_test_args_fixture_uses_lib(self) -> None:
        self.assertEqual(check_local.cargo_test_args(["tests/fixtures/x/a.rs"]), ["--lib"])

    # {
    #   "責務": {"test_python_targets": "python/とtools/直下の.pyだけを構文検査の対象にすることを確認する"},
    #   "処理": ["対象候補を与えて絞り込む", "期待する一覧になることを確認する"]
    # }
    def test_python_targets(self) -> None:
        self.assertEqual(
            check_local.python_targets([
                "tools/check_local.py",
                "python/excel_bridge.py",
                "docs/a.py",
                "tools/readme.md",
            ]),
            ["tools/check_local.py", "python/excel_bridge.py"],
        )


# {
#   "責務": {"FormatResultTest": "表示用の文字列に再実行コマンドが付くことを検証する"},
#   "補足": ["要約は一行、詳細は検査ごとに表示するという規則を確認する"]
# }
class FormatResultTest(unittest.TestCase):
    # {
    #   "責務": {"test_fail_shows_rerun_command": "FAILの表示に再実行コマンドが含まれることを確認する"},
    #   "処理": ["FAILの結果を表示用の文字列にする", "再実行の行が含まれることを確認する"]
    # }
    def test_fail_shows_rerun_command(self) -> None:
        text = check_local.format_result(
            check_local.CheckResult("cargo test", FAIL, "終了コード 101", "cargo test --locked")
        )
        self.assertIn("[FAIL] cargo test", text)
        self.assertIn("再実行: cargo test --locked", text)


if __name__ == "__main__":
    unittest.main()
