# Group By・集計View・Pivotの設計契約

## 要約

- 目的: 表計算に必要な集計・クロス集計を、元CSVを書き換えないDerived Viewとして提供します。
- 状態: Group By / Pivot / 定義保存のコア（#297〜#299）は実装済みです。GUIとdrill downの接続（#300）は未実装です。
- 最終確認日: 2026-12-25（#296の設計深掘りで更新）
- 関連文書: [`AGENTS.md`](../AGENTS.md)の原則1・2・3、[`DATA_MODEL_PRINCIPLES.md`](DATA_MODEL_PRINCIPLES.md)、[`CALCULATION_REFERENCES.md`](CALCULATION_REFERENCES.md)、[`CHARTS.md`](CHARTS.md)。
- 対象外: 総計・小計の表示、Materialize（結果のCSV書き出し）、外部DBへの問い合わせ。

## 設計の決定（#296）

### 比較した案

| 案 | 内容 | 利点 | 欠点 | 判定 |
| --- | --- | --- | --- | --- |
| A: オンデマンドのDerived Table | 入力範囲と定義（Group Byの列・集計、Pivotの行・列・値・Filters）から都度計算し、定義だけをView設定として保存する | 元CSVは変わらない。正本が1つ。定義は保存・休眠の仕組み（#299）に載る。Command Registry経由の操作を1つのcore APIで受けられる | 元CSVが変わると再計算が必要。大量行では計算時間を見る必要がある | 採用 |
| B: 結果を別CSVやシートへ書き出す | 集計結果を新しいファイルとして作る | 結果を他ツールへそのまま渡せる | 正本が2つになる。元データが変わると結果が古くなり、drill downの対応が切れる。複製を避ける原則に反する | 却下 |
| C: 元CSVまたは表示へ小計行を挿入する | 小計行を元CSVへ入れる、またはGrid上に小計行を混ぜる | 見た目は一覧で分かりやすい | 元CSVが変わる（原則1に反する）。Grid上の小計行はセル座標と並べ替えを壊し、drill downの対応が曖昧になる | 却下 |

### 採用理由

- 原則1（CSVのraw cell textが正本）を守れるのは案Aだけです。
- 原則2・3（GUI・CLI・DSLが同じ境界を通り、操作はCommandとして登録する）に対して、案Aは`PivotRequest`と`GroupByRequest`の1つのAPIで済みます。#300はこのAPIを呼ぶGUIを作るだけで済みます。
- 案Aの欠点（再計算のコスト）は、表示のキャッシュと`stale`表示で扱います。計算結果を黙って古いまま出しません。

### 依存先（#300）への影響

- #300のGUI（Rows / Columns / Values / Filtersエディタ、結果Grid、drill down、Alt KeyTips）は、#297〜#299のcore APIだけに依存します。GUI側で集計規則を持ちません。
- drill downは`source_rows`を使います。その`row`は、後述の「物理行の対応」を満たさなければなりません。#300の受け入れ条件「drill downがphysical provenanceへ戻る」はこの規則で判定します。

### リスク

- 大量行でのオンデマンド計算が遅くなるリスクがあります。#300の実装前に、対象行数の目安を計測して決めます。
- 利用者が結果をCSVとして必要とする場合は、B案ではなく「Derived Table Export」（後述の「export」節）として別に明示します。

## 物理行の対応（drill down）

- `SourceRowRef{source,row}`の`row`は、元CSVの物理行の番号です。並べ替え・View filter・表示順では変わりません。
- Pivot / Group Byの入力範囲が「View filtered」「selection」でも、`row`は元の物理行を指します。
- drill downは、集計cellの`source_rows`を物理行として読み、元CSVの該当行へ戻ります。元データを複製しません。
- 受け入れ確認（#300）: 並べ替えた後のViewからdrill downしても、同じ物理行が開くことを確認します。

## Group By View

例:

```text
Group by: department
Aggregate:
  SUM(sales)
  COUNT(*)
```

結果はDerived Tableです。

元CSVへ集計行を挿入しません。

## Aggregate

1.0で:

- COUNT
- COUNTA
- SUM
- AVERAGE
- MIN
- MAX
- DISTINCT COUNT

を提供します。

型変換規則はCalculation標準関数と共有します。

## Group key

raw値を既定とします。

明示型によるDate month/year grouping等はoptionとして追加できます。

表示formatが同じという理由だけでrawの異なる値を同groupへしません。

## Pivot

Pivotは:

```text
Rows
Columns
Values
Filters
```

からDerived Tableを作ります。

例:

```text
Rows: department
Columns: month
Values: SUM(sales)
```

## provenance

集計cellから元row集合へdrill downできるようにします。

```text
PivotCell
├─ aggregate value
└─ source row references
```

drill downのために元データを複製・別CSV化しません。

## stale / error

derived Calculation valueを集計sourceに使う場合、freshのみ通常集計へ含めます。

stale/error/pending件数をdiagnosticとして持ち、黙って0扱いしません。

## Filterとの順序

Pivot input scopeを明示します。

- all canonical rows
- current View filtered rows
- selection

current View scopeの場合、View Filter後・Pivot前です。

## Sort

Pivot結果の表示SortはDerived View上のSortです。

元CSV順を変更しません。

## 永続化

Pivot定義はView settingとしてProjectへ保存できます。

bare CSVではsession-only。

## export

Pivot結果をCSV/XLSXへ出す場合はDerived Table Exportとして明示します。

元CSV Saveとは別です。

## chart

ChartはPivot / aggregate resultをdata sourceにできます。

source freshnessを引き継ぎます。

## テスト

- Group Byで元CSV不変
- raw key grouping
- numeric aggregate
- distinct count
- pivot rows/columns
- drill down provenance
- View filtered scope
- stale derivedを0扱いしない

この日本語版をGroup By・Pivotの正本とします。

## Group Byコアの実装契約（#297）

状態: 実装済み（`src/process/aggregation.rs`）。確認日: 2026-11-06。

- 入力は`InputRow`（元rowへの`SourceRowRef{source,row}`とcell列）。`rows_from_document`はCsvDocumentを読むだけで変更しない。入力範囲（canonical全row・View filter後・selection）は呼び出し側が選ぶ。
- group keyはraw文字列で比較する。表示formatが同じでもrawが違えば別groupにする。groupは最初に現れた順に並べる。key列が空なら全rowを1 groupにする。
- key cellがstale・error・pendingのrowはどのgroupにも入れず`excluded_rows`に残す。
- 値cellがnon-freshなら集計から除き、groupごとに`FreshnessDiagnostics{stale,error,pending}`へ数える。0として扱わない。
- COUNT(*)はgroupのrow数。DISTINCT COUNTは空でないraw文字列の種類数（"1"と"1.0"は別）。COUNT・COUNTA・SUM・AVERAGE・MIN・MAXはCalculationと同じ`aggregate_texts`を共有する。
- 集計のerror（ExpectedNumber・EmptyAggregate等）はそのaggregateの結果だけに閉じ、他の集計やgroupへ波及しない。列範囲外の要求は`AggregationError::ColumnOutOfRange`。
- 各groupは`source_rows`を持ち、drill downに使える。CSVの元cellへ書き込まない。

## Pivotコアの実装契約（#298）

状態: 実装済み（`src/process/pivot.rs`）。確認日: 2026-11-06。

- 要求は`PivotRequest{row_columns, column_columns, values, filters}`。集計とkey・non-freshの扱いはGroup Byコア（#297）をそのまま使い、(row key, column key)をgroup keyにして格子へ並べる。
- 入力filterは集計前に適用する。`PivotFilter{column, allowed}`はfilter指定順にraw値で判定し、すべてに一致したrowだけを残す。不一致のrowは黙って除き、`excluded_rows`には入れない。non-freshなfilter cellのrowは判定できないため`excluded_rows`に残す。
- row keyとcolumn keyは入力での初出順に並べる。同じ入力なら常に同じ結果になる。表示Sortはこのcoreの外のDerived Viewで行い、元CSV順は変えない。
- 該当rowが無いbucketは`None`（空）で、0や空文字にしない。Rows・Columnsが空なら全体を1行・1列として1つのcellにする。filterの後に残るrowが1つも無ければ、Rows・Columnsが空でもkeyは作らず、格子は空（row_keys・column_keys・cellsが空）になる。keyは実在するrowからだけ作る。
- 各`PivotCell`は集計値・`source_rows`（drill down用）・`FreshnessDiagnostics`を持つ。元データは複製せず、CSVの元cellへ書き込まない。
- 総計・小計、列の動的な展開上限、Viewへの保存は対象外（Viewへの保存は#299）。

## 定義の保存・復元の実装契約（#299）

状態: 実装済み（`src/process/aggregation_definition.rs`、`src/project_init/aggregation_views.rs`）。確認日: 2026-11-06。

- Group By / Pivot定義は`AggregationDefinition{name, scope, kind}`で、列は列indexでなく見出し名で持つ。入力範囲は`AllRows` / `ViewFiltered` / `Selection`。実際のrow選択は呼び出し側が行う。
- projectでは`generated.rly`へ1定義1行で保存する: `SET This.Project.Source("id").Worksheet.Aggregation("name").Definition = GroupBy(Scope(..), Keys([..]), Aggregates([..]))`（Pivotは`Rows` / `Columns` / `Values` / `Filters`）。`ProjectSession::save_generated_aggregation_views`で他の設定と同じstagingに載り、`save`で確定する。保存に失敗してもstagingは残り、再試行できる。
- `user.rly`は読むだけで書き換えない。同じsource・同じ名前の定義が`user.rly`にあれば、それを優先し、generatedには書かない。
- 再openは`ProjectSession::aggregation_views`で名前順に読む。壊れた宣言は黙って捨てず、行番号つきのerrorにする。
- 休眠: `AggregationDefinition::resolve(headers)`が見出しを現在の列へ解決する。見出しが無い、または複数ある定義だけが`DormantReason{missing, ambiguous}`を返して休眠し、他の定義は影響を受けない。休眠した定義は破棄せず保存され、列が戻れば再び有効になる。
- bare CSVにはprojectが無いため保存しない（session内だけ）。ProjectSessionのAPIはproject内のsourceにだけ使える。