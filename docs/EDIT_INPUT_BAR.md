# Edit入力バー・値編集の設計契約

## 要約

| 項目 | 内容 |
| --- | --- |
| 目的 | 表計算ソフトのformula bar相当の操作性を、値と式を混ぜない形で提供する |
| 状態 | 設計確定（#321）。実装は #322〜#324 |
| 最終確認日 | 2026-12-25 |
| 関連文書 | [`CALCULATION_REFERENCES.md`](CALCULATION_REFERENCES.md)、[`COMMAND_REGISTRY.md`](COMMAND_REGISTRY.md)、[`GUI_FOUNDATIONS.md`](GUI_FOUNDATIONS.md)、[`DATA_MODEL_PRINCIPLES.md`](DATA_MODEL_PRINCIPLES.md)、[`CODE_EDITOR.md`](CODE_EDITOR.md) |
| 対象範囲 | Value Bar、Calculation Bar、両者のdraft・commit・focus・選択移動・multi-selection表示 |
| 対象外 | 関数の計算規則（[`CALCULATION_LIBRARY.md`](CALCULATION_LIBRARY.md)）、Code buffer内の編集（[`CODE_EDITOR.md`](CODE_EDITOR.md)） |

採用案は **案A: Value BarとCalculation Barを常時別欄にし、draftの種類も分ける** です。単一欄に切り替える案や、先頭記号 `=` で自動判定する案は、`=A1+B1` を値として扱う原則を壊すため採用しません。

## 目的

表計算ソフトのformula bar相当の操作性を提供しつつ、Rowlyでは**値と式を同じ欄に混ぜません**。

## 2つの入力

```text
Value Bar       = CSV raw value
Calculation Bar = Calculation Binding expression
```

同じcellを選択していても別の状態です。

## Value Bar

選択cellのcanonical raw stringを表示・編集します。

長文、改行、quoted CSV field等も扱えます。

Value Barで `=A1+B1` と入力しても通常文字列です。

Calculation Bindingへ自動変換しません。

## Calculation Bar

選択targetにbindingがある場合、その式を表示します。

式が無い場合は空です。

derived resultはView側の答えであり、Calculation Barへ値として混ぜません。

## Edit / View / Code

### Edit

- Value Bar編集可能
- Calculation Bar編集可能

### View

- raw value確認可能
- derived result表示
- 原則編集不可

### Code

- Value BarはCode buffer中のcurrent parsed valueを参考表示可能
- canonical Value Bar編集は行わない

## commit

Value Bar編集はInlineCellDraftと同じDraft契約を使います。

Enter / 明示Applyでvalidation後にcommit。

EscでDraft破棄。

外部変更で黙って消しません。

Calculation Bar編集もrule draftとして扱い、apply時にbinding validationを通します。

## multi-selection

複数cell selection時:

- 全値同じならValue Barへその値を表示可能
- 異なる場合は `<multiple values>` 等の非値表示
- typingした場合に全selectionへ同値設定するかは明示Commandで行う

曖昧な1cell編集として勝手に一括変更しません。

## keyboard

- F2相当: Value編集開始
- Calculation Bar focus command
- Value Bar focus command
- Esc
- Enter

具体shortcutはCommand Registryで管理します。

Alt経由でも必ず到達可能です。

## selection移動

未commit Draftがある状態でselectionが変わる場合:

- validならcommitして移動
- invalid/conflictなら移動を止めるか明示選択を求める

入力値を黙って捨てません。

## status

Value / Calculation / DerivedをUI上で明確に区別します。

```text
値: 1200
式: B2 * C2
答え: 1200
```

同値でも別概念です。

## 設計案の比較

| 案 | 内容 | 原則との適合 | #322〜#324への影響 | 主なリスク | 判定 |
| --- | --- | --- | --- | --- | --- |
| A | 2欄を常時表示し、Value draftとRule draftを分ける | 適合。値と式が別の欄・別のdraftになる | #322はInlineCellDraftを再利用、#323は別のRule draftを作る。役割が分かれる | 画面の縦幅を2行分使う | **採用** |
| B | 1欄で、表示モードをValue/Calculationで切り替える | 部分適合。同じ欄を時間差で共有し、切替時に誤ってdraftを確定しやすい | #322と#323が同じ入力欄を奪い合い、draftの所有者が曖昧になる | 切替漏れで式を値として確定する | 却下 |
| C | 1欄で、先頭 `=` を式と判定する | 不適合。`=A1+B1` がValueでも式になり得る | #322のValue契約を崩す | 既存CSVの値を式として誤解釈する | 却下 |

## 採用案の決定

1. Value BarとCalculation Barは、常時別の欄として並べます。
2. Value Barは、選択cellのraw stringだけを扱います。入力内容を式へ変換しません。
3. Calculation Barは、選択targetのbinding式だけを扱います。式が無いtargetでは空欄を表示します。
4. Value Barのdraftは、InlineCellDraftと同じ型・同じ契約を使います（新しいdraft型を作りません）。
5. Calculation Barのdraftは、rule draftとして別の型で持ちます。apply時にbinding validationを通します。
6. 2つのdraftは同時に存在できます。ただし、どちらか一方をcommitしてから他方を開始するかは、#322と#323の実装で決めます（未解決事項を参照）。

## #322〜#324への依存

| Issue | このIssueが受け取る決定 | 依存の向き |
| --- | --- | --- |
| #322 Value Bar | Value Barはraw stringのみ。InlineCellDraft契約を再利用。`=` で式に変換しない | #321の決定に依存する |
| #323 Calculation Bar | Calculation Barはbinding式のみ。rule draftとして別管理。fresh resultは答え欄で表示し、式欄へ混ぜない | #321と#322のdraft分離に依存する |
| #324 GUI | F2、Value Bar focus、Calculation Bar focusは、Command Registry経由で登録。Alt KeyTipsから到達できる | #322と#323のCommandが決まってから登録する |

実装順は #322 → #323 → #324 とします。#322と#323は、同じ入力欄を編集させないため、同じファイルへ同時に変更を入れないようにします。

## リスクと対策

| リスク | 対策 |
| --- | --- |
| Value BarとCalculation Barのdraftが同時に残り、どちらを確定するか分からなくなる | 2つのdraftは別の型で持つ。selection移動時は両方を同じ規則で検査する（後述「selection移動」） |
| 式欄の誤入力を値として保存する | Calculation Barのdraftは、binding validationが通るまでcommitしない |
| 答え欄の値を利用者が式として編集してしまう | 答え欄は読み取り専用とし、Calculation Barへ値を書き込まない |
| multi-selectionで式が一部だけ一致する | 式も値と同じ規則で扱う（後述「multi-selection」） |

## 未解決事項

- 両draftが同時に存在するときの確定順（Value先か、Calculation先か）は、#322と#323の実装時に決めます。決定は本書へ追記し、その時点で採用案の節を更新します。
- multi-selectionでbindingが全て同じ場合の表示（式を表示するか、非値表示にするか）は、#323で決めます。既定は非値表示です。

## テスト

- `=A1+B1` がValueでは文字列
- Calculation Barだけがbinding編集
- external changeでDraft保持
- invalid validationでvalue保持
- multi-selection曖昧表示
- keyboard-only editing

この日本語版をEdit入力バーの正本とします。