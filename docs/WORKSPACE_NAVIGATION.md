# ワークスペース・テーブルナビゲーションの設計契約

- 状態: 採用: 設計確定（実装は #318〜#320 で行います）
- 最終確認日: 2026-12-25
- 対象Issue: #317（設計トラッカー）。実装は #318（WorkspaceTarget・tab model）、#319（tab bar と Alt KeyTips）、#320（open / pin / order の保存）
- 関連: [LOGICAL_TABLES.md](LOGICAL_TABLES.md)、[MERGE_CONTRACT.md](MERGE_CONTRACT.md)、[SESSION_STATE_TRANSITIONS.md](SESSION_STATE_TRANSITIONS.md)、[COMMAND_REGISTRY.md](COMMAND_REGISTRY.md)、[GUI_FOUNDATIONS.md](GUI_FOUNDATIONS.md)、[CALCULATION_LIBRARY.md](CALCULATION_LIBRARY.md)
- 読む人: 実装者、設計レビューする人

## 要約

複数CSV、logical table、分割sheet、名前付きViewを、表計算ソフトのsheet tabに近い操作感で切り替えます。

採用案は、次の2点です。

1. 切替対象を `WorkspaceTarget` という1つの型で表し、physical source・logical table・logical split sheet・named Viewを、既存のstable identity（`source_id`、logical table identity、View identity）で参照します。
2. tabの一覧・順序・pin・開閉は、UI stateとして扱います。tabはデータ正本ではなく、tab順の変更・tabを閉じる操作は、CSVとProject sourceを変えません。

tab bar、次・前・一覧・名前検索・pin・閉じるの各Commandは、すべて [COMMAND_REGISTRY.md](COMMAND_REGISTRY.md) のCommandとして登録し、Alt KeyTipsから到達できるようにします。

## 目的

複数CSV、logical table、分割sheet、名前付きViewを、表計算ソフトのsheet tabに近い操作感で切り替えられるようにします。

ただしtab自体をデータ正本にはしません。

## 原則

- tabはnavigation shortcutです。
- tab reorderでsource orderを変えません。
- tab closeでsourceを削除しません。
- stable identityで対象を参照し、表示名やpathを恒久identityにしません。
- missing sourceでもtab identityを保持します。
- source切替はTransition Guardを通します。
- 全操作をAlt KeyTipsから到達できるようにします。

## 問題と目標

現行の `LogicalProject` と `Project` は、複数sourceを1つのlogical tableとして扱えます。しかし、利用者が「どのsourceを見ているか」「どのViewを開いているか」を一覧し、表計算ソフトのように素早く切り替える手段がありません。

目標は次のとおりです。

- 利用者が開いている対象を一覧し、1操作で切り替えられること
- 切替がsourceの内容・順序・保存状態を変えないこと
- sourceがmissingになっても、利用者が対象を見失わないこと
- キーボードだけで全操作できること

## 非目標

- Workbookを新しい正本として導入すること
- tab順をProject sourceの順序として保存すること
- tabを閉じる操作でsourceを削除すること
- 分割sheet（#9）のrule評価そのものを本設計で決めること（分割ruleは [LOGICAL_TABLES.md](LOGICAL_TABLES.md) の範囲です）

## 比較した案

| 案 | 内容 | 利点 | 欠点 | 判断 |
| --- | --- | --- | --- | --- |
| A: 統一 `WorkspaceTarget` + tabはUI state | 対象を1つの型で表し、tab一覧はUI stateとして保持する | 4種類の対象を同じCommandで扱える。CSV・Project正本を変えない | tab modelを #318 で新設する必要がある | 採用 |
| B: tabをProject正本のsheet listとして保存 | tabの並びをProject内のsource順として保存する | 実装が単純に見える | tab順とsource順が結びつき、tab reorderがsource orderを変える。bare CSVで保存先がない | 却下 |
| C: tab barなし。一覧Commandだけで切り替える | Alt検索の一覧からだけ対象を選ぶ | 最小の実装量 | 表計算に近い操作感を満たさない。missing sourceを視覚的に示せない | 却下（ただし案Aの「名前検索」Commandは案Cの機能を含む） |

案Aは既存の原則（CSVが正本、GUI操作はCommand経由、Alt到達）と衝突しません。案Bは「tab reorderでsource orderを変えない」という原則に反するため採用しません。

## 採用案の構成

```text
Project
├─ Physical Sources      … source_id で参照
├─ Logical Tables        … logical table identity で参照
│   └─ Logical Sheets    … table identity と split rule の識別子で参照（#9 の後で有効）
└─ Named Views           … View identity で参照

Workspace（UI state。CSVには保存しない）
└─ Tabs: [ { target: WorkspaceTarget, pinned, order } ]  … #320 でProjectのUI設定として保存
```

各対象は既存のstable identityを参照します。表示名は参照キーにしません。

### WorkspaceTarget の識別子

| 種類 | 参照するidentity | 表示名 | 有効になる時期 |
| --- | --- | --- | --- |
| physical source | `source_id` | file名・相対path | #318 |
| logical table | logical table identity | 利用者が付けた名前、または既定名 | #318 |
| logical split sheet | logical table identity と split rule の識別子 | 分割値 | #9 の実装後（#318では型だけ予約） |
| named View | View identity | View名 | #318（View identityが無い場合は [未確認] として #318 で確認） |

同名でもidentityで区別します。例えば、同じ名前のsourceとViewがあっても、tab同士は別物として扱います。

## tab

tabはUI上のnavigation shortcutです。

tab順を変更してもCSVやProject source順を暗黙変更しません。

tabを閉じてもsourceを削除しません。source削除はProject Commandの別操作です。

### tab種類

見た目で区別します。

- physical source
- logical table
- logical split sheet
- named View

## active target

active tabはUI stateです。

active targetが変わると、selection・View・Code contextを対象へ切り替えます。

未適用Draftがある場合はTransition Guardへ従います。Transition Guardの共通契約は [SESSION_STATE_TRANSITIONS.md](SESSION_STATE_TRANSITIONS.md) に従います。

## keyboard

次のCommandを登録します。

| Command（案） | 動作 |
| --- | --- |
| `workspace.tab.next` | 次のtabへ移る |
| `workspace.tab.prev` | 前のtabへ移る |
| `workspace.tab.list` | tab一覧を開く |
| `workspace.tab.search` | 名前でtabを検索する |
| `workspace.tab.pin` | tabをpinする |
| `workspace.tab.close` | tabをUIから外す（sourceは削除しない） |

Command IDは登録後に変更しません（命名は [COMMAND_REGISTRY.md](COMMAND_REGISTRY.md) に従います）。全てAltから到達できます。

## source切替との違い

physical source tabは、Project source切替と同じapplication transitionを使います。

logical View tabは、data contextを壊さず表示対象だけ変えられる場合があります。

どの場合も独自handlerを作らず、共通Commandへ収束させます。

## missing source

sourceがmissingになっても、tab identityを消しません。

degraded / missing表示にし、relink commandへ移れるようにします。missingを除外したlogical tableの再生成は [#66](https://github.com/tomiya7688/Rowly/issues/66) の範囲です。

## 名前付きView

同じlogical tableに複数View tabを開けます。

例:

```text
Sales
Sales / 今月
Sales / 未入金
```

CSVデータは共通です。View切替でCSVは変わりません。

## 永続化

tabのopen・pin・orderは、UI settingとしてprojectへ保存できます（#320）。ただしCSV正本とは無関係です。

bare CSVではsession-onlyとし、保存しません。

保存するのは、tab identity（`WorkspaceTarget` の識別子）、pin、順序のみです。表示名、pathの絶対値、選択中の行・セルは保存しません。

## 依存関係（#318〜#320）

| Issue | 本設計から受け取るもの | 完了条件の要点 |
| --- | --- | --- |
| #318 | `WorkspaceTarget` の識別子と、tab modelの型 | 4種類の対象を識別子で区別できること。分割sheetは型の予約のみで実データを要求しないこと |
| #319 | tab bar、6つのCommand、Alt KeyTips | 全CommandがAltから到達できること。tab closeでsourceが消えないこと |
| #320 | tab stateのProject保存・復元 | 保存後に読み直すとtab順・pinが戻ること。bare CSVでは保存しないこと |

#318を先に完了させる必要があります。#319と#320は#318の型に依存するため、並行して進める場合は型の定義だけを先に合わせます。

## テスト

- tab reorderでsource order不変
- tab closeでsource削除なし
- missing sourceを保持
- named View切替でCSV不変
- Draftありsource切替でTransition Guard
- keyboard-only navigation（全CommandがAltから到達できること）
- bare CSVでtab stateを保存しないこと
- 保存したtab stateを読み直して順序とpinが戻ること

## リスクと未解決事項

| 項目 | 内容 | 状態 |
| --- | --- | --- |
| View identity | 名前付きViewのidentityが現行実装に存在するかは未確認です。無い場合は #318 で追加範囲を決めます。 | 未確認 |
| 分割sheet | 列値ルールによる分割（#9）は未実装です。logical split sheetの実データは #9 の完了後に有効化します。 | 未実装 |
| missing後の再生成 | missing sourceを除外した再生成は #66 の範囲で、本設計は表示とrelinkだけを扱います。 | 依存 |
| tabの数 | 多数のtabを開いたときの表示とパフォーマンスは未検証です。 | 未検証 |

## 判断記録

- 2026-12-25: 案Aを採用しました。理由は、tab順とsource順を分離し、既存のCommand・Alt原則に従えるためです。却下案は上の比較表のとおりです。
- この設計は実装前の契約です。実装で契約と食い違いが出たら、実装を止めて本書を先に更新します（[READY_CHECKLIST.md](READY_CHECKLIST.md) の手順）。

この日本語版をワークスペースナビゲーションの正本とします。
