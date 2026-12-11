"""クラウド用UserPromptSubmitフック: 単独の「次」を共通の読み替え指示に展開する（個人情報・E:依存なし）。"""

import json
import sys

NEXT_WORDS = {"次", "つぎ", "次へ", "next", "n"}
NEXT_TEXT = (
    "[自動読み替え] ユーザーの「次」は次の指示を意味する: 現在の目標・Issue・設計書に沿って、設計または実装を"
    "区切りのよい所(関連テスト通過・設計書更新済み・コミット可能な単位)まで確認なしで一気に進める。"
    "迷う時は進める。完了後は結果と次の候補を1回だけ短く報告する。"
    "破壊的操作・課金・秘密・必須レビュー/CIの迂回は従来どおり確認する。"
)

# 毎ターン添えるサブエージェント方針の要点（詳細は docs/SUBAGENT_POLICY.md）
SUBAGENT_TEXT = (
    "[サブエージェント方針] 実装はサブエージェント(Agent)に任せる。"
    "Agent の model は必ず指定する: 既定 haiku、高度な作業は sonnet、本当に複雑な作業だけ opus。"
    "opus は prompt 先頭に [opus理由: ...] を書いた時だけ使う。"
)


# {"責務":{"main":"毎ターンの入力にサブエージェント方針を添え、「次」だけの入力には読み替え指示も添える"},
#  "処理":["入力JSONを読む","毎ターン方針の要点を追加文脈に入れる","promptが「次」類なら読み替え指示を追加する","追加文脈をJSONで出力する"],
#  "引数":[],"戻り値":[],"副作用":{"stdout":"追加文脈のJSON"}}
def main():
    try:
        data = json.loads(sys.stdin.buffer.read().decode("utf-8", "replace"))
    except ValueError:
        return
    contexts = [SUBAGENT_TEXT]
    if str(data.get("prompt", "")).strip().lower() in NEXT_WORDS:
        contexts.append(NEXT_TEXT)
    out = {
        "hookSpecificOutput": {
            "hookEventName": "UserPromptSubmit",
            "additionalContext": "\n".join(contexts),
        }
    }
    print(json.dumps(out, ensure_ascii=False))


main()
