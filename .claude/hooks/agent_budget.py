"""PreToolUse フック: サブエージェントのモデル使用割合を強制する。
目安は haiku 80% / sonnet 18% / opus 2%（CLAUDE.md「サブエージェントのモデル配分」）。
Agent 呼び出しごとに使用回数を台帳へ記録し、sonnet・opus が上限を超える呼び出しを拒否する。
haiku は常に通す。拒否は permissionDecision "deny" の JSON を返す。
通す時、台帳の読み書きに失敗した時は、何も出力せず終了コード0。
"""

import json
import os
import sys

# 割合の上限（この値を超える呼び出しを拒否する）
CAPS = {"sonnet": 0.18, "opus": 0.02}
# subagent_type が決める既定モデル（model 指定が無い時に使う）
TYPE_MODEL = {
    "implementer": "haiku",
    "implementer-sonnet": "sonnet",
    "implementer-opus": "opus",
}
# 台帳の場所（コンテナ内の一時ファイル。環境変数で変えられる）
LEDGER = os.environ.get("AGENT_BUDGET_LEDGER", "/tmp/rowly-agent-budget.json")


def load_counts():
    """台帳から haiku・sonnet・opus の使用回数を読む。無ければ0。"""
    try:
        with open(LEDGER, encoding="utf-8") as f:
            data = json.load(f)
        return {k: int(data.get(k, 0)) for k in ("haiku", "sonnet", "opus")}
    except (OSError, ValueError):
        return {"haiku": 0, "sonnet": 0, "opus": 0}


def save_counts(counts):
    """使用回数を台帳へ書く。失敗しても呼び出しは止めない。"""
    try:
        with open(LEDGER, "w", encoding="utf-8") as f:
            json.dump(counts, f)
    except OSError:
        pass


def decide(model, counts):
    """今回の呼び出しを通すか決める。戻り値は (通すか, 拒否理由)。"""
    total_after = sum(counts.values()) + 1
    if model == "haiku":
        return True, ""
    if model not in CAPS:
        return False, "model は haiku・sonnet・opus のいずれかを指定してください。"
    used_after = counts[model] + 1
    if used_after > CAPS[model] * total_after:
        return False, (
            f"[agent_budget] {model} の割合が上限 {int(CAPS[model] * 100)}% を超えるため拒否しました"
            f"（{model} {counts[model]}回 / 全体 {total_after - 1}回）。"
            "基本は haiku（implementer）で実行し、割合が戻った後に sonnet・opus を使ってください。"
        )
    return True, ""


def main():
    """標準入力の呼び出し内容を読み、通すか拒否するかを標準出力へ返す。"""
    try:
        event = json.load(sys.stdin)
    except ValueError:
        return 0
    if event.get("tool_name") not in ("Agent", "Task"):
        return 0
    tool_input = event.get("tool_input") or {}
    model = tool_input.get("model") or TYPE_MODEL.get(tool_input.get("subagent_type"))
    if model is None:
        model = "haiku"  # subagent_type も model も無い時は既定の haiku として数える
    counts = load_counts()
    allowed, reason = decide(model, counts)
    if not allowed:
        print(json.dumps({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }
        }, ensure_ascii=False))
        return 0
    counts[model] = counts.get(model, 0) + 1
    save_counts(counts)
    return 0


if __name__ == "__main__":
    sys.exit(main())
