# Calculation参照モデルの設計契約

## 要約

- Calculation expression内のcell参照を、`A1`・`$A$1`・`$A1`・`A$1`の4 modeで表します。Spreadsheetの慣習に合わせます。
- Fillでは相対軸だけを移動し、絶対軸は固定します。
- 行・列の挿入・削除では、modeに関係なく参照先の論理cellを追跡します。参照先が削除された参照は`DeletedReference`となり、評価はerrorです。
- 式と`$`はCSV本文へ書き込みません。
- 状態: 設計確定（#325）。単一cell・range・engine側の構造編集は実装済み（#326・#290・#327）。GUIの行・列操作とUndo/Redoの接続も実装済みです（#343）。
- 最終確認日: 2027-01-01
- 関連文書: [`CALCULATION_LIBRARY.md`](CALCULATION_LIBRARY.md)、[`EDIT_OPERATIONS.md`](EDIT_OPERATIONS.md)、[`DSL_REFERENCE.md`](DSL_REFERENCE.md)、[`DATA_MODEL_PRINCIPLES.md`](DATA_MODEL_PRINCIPLES.md)

## 目的

Calculation BindingをrangeへFillしても意図した参照が維持されるよう、相対・絶対・混合参照を式ASTで表現します。

## 参照種類

表記はSpreadsheet慣習に合わせます。

```text
A1     row相対 / column相対
$A$1   row絶対 / column絶対
$A1    row相対 / column絶対
A$1    row絶対 / column相対
```

この表記はCalculation expression内だけの参照です。

CSVセル値として `=$A$1` 等を特別扱いしません。

## AST

概念:

```text
CellReference
├─ row index
├─ column index
├─ row mode: Relative | Absolute
└─ column mode: Relative | Absolute
```

## DSL上の表記と実装状況（#326）

DSLではセル参照を`CellValue("$A$1")` のように引用符内に書きます。`A1`・`$A$1`・`$A1`・`A$1` の4種類を受け付け、`$` は列文字の直前と行番号の直前だけに置けます（`A$$1`、`A1$`、`$1` は宣言時にerror）。generated.rlyへの保存でも同じ表記で往復します。

- 実装済み: 単一cellの4参照mode、DSL解析、評価時のresolve、serialize、range宣言のFill時に相対軸だけを移動する動作。`$`を含まない参照は従来どおり両軸相対です。
- 構造編集（#327、engine API）: `CalculationEngine::apply_structure_edit` が行・列の挿入削除に合わせてBindingのtargetと式内の全cell参照（相対・絶対とも）を同じ論理cellへ付け替え、全resultを再計算待ちにする。参照先が削除された参照は`DeletedReference`になり、評価は`DeletedReference` errorで、保存形式では`CellValue("#REF!")`と書く。targetの行・列が削除されたBindingは取り除く。`dsl:<cell>` 形式のIDは新しいtargetへ付け替える（DSL宣言とGUIがtargetからIDを導出するため）。それ以外のIDは変えない。付け替えた(旧ID, 新ID)は`StructureEditReport.renamed`で報告する。
- range参照（#290）: 集計関数の引数 `CellRange("B2:B100")` として実装済み。端点ごとに`A1`・`$A$1`・`$A1`・`A$1`のmodeを持ち、Fill時に相対軸だけが移動する（例: `Sum(CellRange("$A$2:A2"))` を縦にFillすると累計）。構造編集のrange追従は`CALCULATION_LIBRARY.md`の集計関数の規則を参照。
- GUI接続（#343）: GUIの行・列の挿入削除は`CsvDocument::edit_structure`でdocumentとengineを同時に更新する。履歴のcommandが構造編集と失われたBinding（削除した参照先・target）を保持し、Undo/Redo・履歴パネルの移動で元へ戻す。編集後に利用者が解除・再設定した規則は復活させない。DSLとCLIには行・列の構造編集操作が無いため、接続先はまだ無い。

## Fill

元target D2からD3へbindingをFillする場合:

```text
A1    -> A2
$A$1  -> $A$1
$A1   -> $A2
A$1   -> B$1   （横Fill時）
```

row/column deltaをrelative axisだけに適用します。

## Range

range両端にも同じ参照modeを持てます。

```text
$A$1:B10
```

## dependency

評価時は最終的にresolved CellRef / rangeへ変換しdependency indexへ登録します。

式のtext表現とresolved dependencyを混同しません。

## structure edit

行・列の挿入・削除では、参照modeに関係なく参照先の論理cellを追跡します（採用案は後段の「判断記録」を参照）。

- 挿入・削除で参照先が移動した場合、Binding targetと式内のcell参照を新しい位置へ付け替えます。`$`の有無で追従の可否は変わりません。
- 参照先cellが削除された参照は`DeletedReference`になります。評価は`DeletedReference` errorで、保存形式は`CellValue("#REF!")`です。
- targetの行・列が削除されたBindingは取り除きます。取り除く挙動の利用者への通知は未解決事項です。
- 付け替えのengine API、`dsl:<cell>` ID、`StructureEditReport.renamed`の詳細は「DSL上の表記と実装状況（#326）」の#327の項を正本とします。

## 判断記録（#325）

### 検討した案

| 案 | 内容 | AGENTS.md原則との適合 | #327への影響 | リスク | 判定 |
| --- | --- | --- | --- | --- | --- |
| A: Spreadsheet互換 | 4 mode。Fillは相対軸だけ移動。構造編集は絶対・相対とも論理cellを追跡。削除は`DeletedReference` | 原則1・2に影響しない。`$`はexpression内のASTだけで扱い、CSV本文へ書かない | engine APIは実装済み。残りはGUI接続だけ | 利用者がExcelと同じ挙動を期待する。挙動差は少ない | **採用** |
| B: 絶対参照は物理indexに固定 | `$`付きは挿入・削除で動かない | 規則違反はないが、同じlogical cellを追跡する目標と衝突する | remap処理が絶対・相対で2系統になる | `$A$1`が別cellを指すサイレントな誤参照になる | 却下 |
| C: `$`を持たず全参照を相対扱い | Fillは従来どおり両軸相対だけ | 適合するが、固定参照のFillという要件を満たさない | 小さい | 累計rangeなど、集計で必要な参照が書けない（`CALCULATION_LIBRARY.md`の集計規則に反する） | 却下 |

### 採用理由

- Fillの要件（絶対軸の固定）と構造編集の要件（同じlogical cellの追跡）を、同じ参照の意味で両立できます。
- 参照の意味を1つに保つため、構造編集側の分岐を増やしません。
- 参照先の削除をerrorとして残すため、計算結果が暗黙に別cellへずれません。

### 削除時の扱い

- 参照先cellの削除は`DeletedReference` errorにします（採用）。
- 削除時にBinding全体を自動で消す案は却下します。利用者の計算規則が暗黙に失われるためです。
- targetの行・列の削除だけは、表示先が無くなるためBindingを取り除きます。この例外が「暗黙に消さない」原則と整合するかは未解決事項です。

### 未解決事項

- targetの行・列削除でBindingを取り除く挙動を、利用者へどう通知するか（#343では通知を追加していません）。
- 範囲参照の端点だけが削除された場合の縮小規則は、`CALCULATION_LIBRARY.md`の集計関数の規則を正本とします。

### 依存関係

- #326: DSL上の4 mode表記と単一cell参照（実装済み）。
- #290: range参照（実装済み）。
- #327: engine側の構造編集（実装済み）。
- #343: GUIとUndo/Redoの接続（実装済み）。

## Code / CSVとの分離

CodeモードはCSV raw textのみです。

Calculation参照syntaxをCode CSV parserへ導入しません。

## テスト

- 4種類の参照mode
- Fill down/right
- range Fill
- row/column insert追従
- deleted target error

この日本語版をCalculation参照モデルの正本とします。