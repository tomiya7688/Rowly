"""クラウド用PreToolUseフック: Agent 呼び出しに model の指定を強制し、opus は理由の明記を求める。"""

import json
import sys

ALLOWED_MODELS = {"haiku", "sonnet", "opus"}
OPUS_MARKER = "[opus理由:"


# {"責務":{"main":"Agent 呼び出しの model 指定と opus の理由を検査する"},
#  "処理":["入力JSONを読む","tool_input.model が haiku/sonnet/opus のどれかを確認する","opus なら prompt に理由マーカーがあるか確認する","違反なら deny の理由をstdoutへ出す"],
#  "引数":[],"戻り値":[],"副作用":{"stdout":"違反時のみ permissionDecision=deny のJSON"}}
def main():
    try:
        data = json.loads(sys.stdin.buffer.read().decode("utf-8", "replace"))
    except ValueError:
        return
    tool_input = data.get("tool_input") or {}
    model = str(tool_input.get("model", "")).strip().lower()
    prompt = str(tool_input.get("prompt", ""))
    reason = ""
    if model not in ALLOWED_MODELS:
        reason = (
            "Agent 呼び出しには model を必ず指定してください。基本は haiku、"
            "高度な作業は sonnet、本当に複雑な作業だけ opus です（docs/SUBAGENT_POLICY.md）。"
        )
    elif model == "opus" and OPUS_MARKER not in prompt:
        reason = (
            "opus は本当に複雑な作業だけに使います。prompt の先頭に "
            "「[opus理由: 具体的な理由]」を書いてから呼び出してください。"
            "理由が書けない場合は sonnet か haiku にしてください。"
        )
    if reason:
        out = {
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }
        }
        print(json.dumps(out, ensure_ascii=False))


main()
