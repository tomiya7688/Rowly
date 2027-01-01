# 明示データ変換の設計契約

## 要約

- 対象は、正本CSVを変えるデータ変換です。View順の反映、Trim、大文字小文字変換、Split Column、Combine Columns、Remove Duplicates、Filter結果の削除を含みます。親Issueは #311 です。
- View操作（Sort・Filter・表示書式）は非破壊です。正本を変えるのは、利用者が明示したデータ変換Commandだけです。
- 採用案は、操作別のplannerを残し、その上に共通の変更計画（`TransformPlan`）を置く案です。StateStamp確認・preview・validation・構造変更通知・1 Undoのcommitを一箇所にまとめます（[共通契約](#変更計画の共通契約311で採用)）。
- 操作別の実装契約は、Trim/Case（#313）、Remove Duplicates（#315）、Split/Combine（#314）、View Sort（#312）の各節にあります。GUI接続は #316 で実装済みで、設計は[GUI（#316）](#gui316)にあります。
- 状態: 1.0の方針として確定。最終確認日: 2027-01-01。
- 関連文書: [SESSION_STATE_TRANSITIONS.md](SESSION_STATE_TRANSITIONS.md)（StateStamp）、[COMMAND_REGISTRY.md](COMMAND_REGISTRY.md)、[UNDO_HISTORY.md](UNDO_HISTORY.md)、[DATA_MODEL_PRINCIPLES.md](DATA_MODEL_PRINCIPLES.md)。

## 目的

Filter / Sort / formatは非破壊Viewですが、実務ではCSVそのものを整形・並べ替え・分割・重複除去したい場合があります。

その場合はView操作を暗黙にSaveするのではなく、**明示的なデータ変換Command**として正本CSVを変更します。

## 絶対条件

1. View SortだけではCSV順を変更しない。
2. View Filterだけでは行を削除しない。
3. データ変換は明示Command。
4. 実行前に変更計画を作る。
5. 1操作 = 1 Undo。
6. 複数sourceはOperationIdでatomic。

## 変更計画の共通契約（#311で採用）

### 検討した案

| 案 | 内容 | AGENTS.md原則との適合 | #314・#316への影響 | 主なリスク | 判定 |
| --- | --- | --- | --- | --- | --- |
| A 操作別planのまま | 各操作が `plan_*` と `apply_*_plan` を持ち、GUIが操作ごとにpreviewを作る | 適合（原則1・2を満たす） | #314のschema通知と#316のpreview・stale判定が操作数分だけ重複する | atomic・1 Undoの規則が操作ごとにずれる | 不採用 |
| B 共通エンベロープ | 操作別plannerは残し、共通の `TransformPlan` で包んで共通commitを通す | 適合。StateStamp・preview・commitの規則をprocess境界に一箇所化する | #314は構造変更通知の入口が1つになる。#316はpreview部品を1つ作ればよい | 共通型の抽象化が早すぎる。移行中は二経路が残る | **採用** |
| C DSL一括実行（dry-runフラグ） | 変換をDSLの実行に寄せ、dry-runの結果をpreviewにする | DSLも同じ境界を通せば適合 | #316のGUIはdry-run結果を表示するだけになる。stale判定をCommandの外で持つ必要がある | planとcommitの分離が弱く、atomicの証明が難しい。GUIとの状態管理が二重になる | 不採用 |

### 採用案（B）の契約

1. 全ての明示データ変換は、正本を変える前に `TransformPlan` を作ります。
2. `TransformPlan` は次の項目を持ちます。

| 項目 | 内容 |
| --- | --- |
| `operation` | 操作種別。`apply_view_order`、`text_transform`、`split_column`、`combine_columns`、`remove_duplicates`、`delete_filtered_rows` のいずれか |
| `stamp` | 作成時の `StateStamp`（DataContextId、関係するSourceInstanceId、DocumentRevision、WorkspaceRevision） |
| `payload` | 操作別の計画。既存の `plan_*` の結果をそのまま入れる |
| `preview` | 変更cell数、削除row数、追加・削除column数、source別件数 |
| `validation` | 全cellの検証結果。失敗したplanは確定できない |
| `structure_changes` | header・schemaの変更を表すChangeSet。値だけの変更では空 |
| `danger` | 危険操作フラグ。`delete_filtered_rows` だけが `true` |

3. 確定（commit）は共通関数だけが行い、次の順に進みます。どこかで失敗したら、正本・履歴・dirtyを一切変えません。
   1. `stamp` と現在のStateStampを比較する。不一致なら計画を捨て、再計画を求める。
   2. `payload` を作り直し、計画と一致するか確認する。一致しなければ拒否する。
   3. `validation` を確認する。失敗なら拒否する。
   4. 1つのtransactionで適用する。
   5. Undoを1件として記録する。
4. 変更が0件なら、履歴もdirtyも変えません（既存の契約を維持します）。
5. 操作固有の規則（Splitの区切り、Remove Duplicatesのraw比較など）は `payload` 側に残し、共通エンベロープへ持ち込みません。
6. 各変換は [Command Registry](COMMAND_REGISTRY.md) に1つのCommandとして登録し、Alt KeyTipsから到達できるようにします。`delete_filtered_rows` は危険操作として別Commandにし、別の表示と確認を行います。
7. GUI・CLI・DSLは、同じ `TransformPlan` の経路を通します。

### 共通入口の実装

単一の CsvDocument では `plan_transform` が操作別の計画、StateStamp、preview、validation、`structure_changes` を作ります。`commit_transform` は StateStamp、再計画の一致、validation を順に確認します。Undo・Redo・外部同期でも世代は進むため、過去の計画を再利用できません。

適用は `commit_payload` の1経路です。`apply_row_order_plan`、`apply_text_transform_plan`、`apply_duplicate_plan`、`apply_split_plan`、`apply_combine_plan`、`apply_fill_plan`（Fill・Series・形式を選んで貼り付け）も同じ経路を通ります。これらは StateStamp を持たない計画を受けるため、古い計画は内容の照合で拒否します。

validation は、表と検証規則の複製へ計画を適用して求めます。`structure_changes` は `StructureEdit` の一覧で、列の分割・結合と重複除去の行削除を適用順に持ちます。

次の項目は未実装です。複数 source の workspace stamp、source 別の preview 件数、構造変更の通知（#343）、`delete_filtered_rows` と `danger` フラグ。直接の行・列操作（`insert_rows` など）は計画を持たないため、この経路を通りません。

### 既存実装との関係

- #312〜#315の `plan_*` と `apply_*_plan` は公開APIと結果を変えず、内部の適用を共通経路へ移しました（#438）。
- 移行は完了しており、変換の適用は1経路です。

### 依存への影響

- #314: 残りの受け入れ条件（preview後のatomic、header・schema変更通知、依存設定の再解決、1 Undo）を共通経路で満たします。Split/Combine側に通知処理を持たせず、`structure_changes` を構造変更通知（#343）へ渡すだけにします。
- #316: preview表示、stale警告、確定操作を1つのGUI部品で実装できます。Commandごとの差は、操作名、説明、入力欄、sampleの列見出しです（[GUI（#316）](#gui316)）。`danger` フラグは#316の後続で扱います。Command RegistryとAlt KeyTipsの規約（#109・#113）に従います。
- #343（構造変更ChangeSet）: 入口が `structure_changes` の1つになり、依存の再解決を一箇所で扱えます。

### リスクと対策

| リスク | 対策 |
| --- | --- |
| 共通型が操作の差を隠す | `payload` は操作別の型にし、共通部分は stamp・preview・validation・commit に限定する |
| 移行中に二経路が残る | 移行Issueを #316 の前提にし、移行状況をこの節に記録する |
| 全cellのvalidationで時間がかかる | 既存と同じく全cellを検査する。preview件数は計画時に1回だけ数える |

### 対象外

- multi-sourceの明示的な行移動（redistribution）Command。1.0では扱いません。必要になったら別の設計書で決めます。

## 1.0基本変換

### View順を正本へ反映

`data.order.apply_view`

現在ViewのSort順をphysical CSV row orderへ反映します。

Filterで非表示の行をどう扱うかを明示します。

1.0既定:

- Filterは無視して全行を対象
- Sort keyだけをcanonical row orderへ反映

『表示中の行だけ残す』とはしません。

### Trim

- leading
- trailing
- both

対象range/columnへraw String変換として適用します。

### Case

- upper
- lower

locale依存の複雑なcase変換は仕様を明示します。

### Split Column

delimiter等で1列を複数列へ分割します。

出力列数とheaderをpreviewし、列追加をMutationPlanへ含めます。

### Combine Columns

複数列をseparator付きで1列へ結合します。

元列を残す/削除を明示します。

### Remove Duplicates

指定key列のraw値で重複判定します。

どのrowを残すか:

- first
- last

を明示します。

display formatだけが同じrowをduplicate扱いしません。

## Filter結果を削除

危険な操作なので別Commandです。

例:

```text
data.delete.filtered_rows
```

実行前に削除件数とsource別件数をpreviewします。

View Filterを解除しただけで元に戻る表示操作とは明確に分離します。

## Sort Materialize

logical tableが複数physical sourceを跨ぐ場合、View全体順をそのまま各CSVへ書けるとは限りません。

1.0では:

- single physical source: canonical reorder可能
- multi-source logical table: source内orderのみ / explicit redistribution command

を区別します。

source間row移動を暗黙に行いません。

## validation

値変換後の全cellをvalidationします。

Split/Combineでheaderやschemaが変わる場合、validation / View settings / Calculation Bindingのidentity再解決をChangeSetで通知します。

## preview

```text
変更cell: 120
削除row: 4
追加column: 2
source A: 80 changes
source B: 40 changes
```

等を表示できます。

StateStamp変更後の古いplanはcommitしません。previewの項目は、[変更計画の共通契約](#変更計画の共通契約311で採用)の `preview` と同じです。

## CLI / DSL

GUI専用にしません。

同じTransformation CommandをRowly DSL / CLIから呼べるようにします。

## テスト

- View SortだけではCSV不変
- apply_view_orderで明示的にrow order変更
- Trim / Split / Combine
- Remove Duplicates raw比較
- validation failureでpartialなし
- multi-sourceを暗黙redistributeしない
- StateStampが古いplanは拒否し、正本・履歴・dirtyを変えない
- 共通commitの経路で、validation失敗・stale拒否・1 Undoを操作ごとに確認する

この日本語版を明示データ変換の正本とします。

## Trim / Caseの実装契約（#313）

実装は `src/process/text_transform.rs` です。最終確認日: 2026-11-07。

- 対象は `TransformTarget::Range`（指定どおりのcell範囲。headerを含めれば変更する）か `Column`（データ行のみ。header行は列identityなので変更しない）です。
- Trimの空白はUnicodeのWhite_Space属性（`str::trim`）です。ゼロ幅スペースは空白として扱いません。
- Caseはロケールに依存しないUnicode既定変換です。`ß`は大文字で`SS`、語末の`Σ`は小文字で`ς`、`İ`は`i`と結合ドットになります。
- `plan_text_transform` が変更cell数と変更前後を返します。documentは変更しません。
- `apply_text_transform_plan` は、計画後にcellが変わっていれば拒否します（古い計画は確定しません）。
- 変換後の値が検証規則に反する場合は、全cellを変更せず `ValidationRejected` を返します。
- 変更は `CsvDocument::set_cell_values` で1件の履歴操作として記録するため、Undoは1回です。
- 変更が0件ならば履歴もdirtyも変えません。
- raw値だけを変更します。View設定・表示書式は変更しません。


## Remove Duplicatesの実装契約（#315）

実装は `src/process/remove_duplicates.rs` です。最終確認日: 2026-11-07。

- key列は1列以上を明示します。重複指定は1列として扱い、table外の列は拒否します。
- 比較はraw文字列の完全一致だけです。`1`と`1.0`、`A`と`a`、前後の空白違いは別の値です。表示書式・型解釈は使いません。
- 残す方針は `First`（最初の行）か `Last`（最後の行）です。残る行の順序は変えません。
- header行は比較にも削除にも含めません。
- `plan_remove_duplicates` が削除予定の行（各行と、同じkeyで残る行の対応つき）を返します。documentは変更しません。
- `apply_duplicate_plan` は、計画し直した結果が計画と一致しない場合（計画後にrowが変わった場合）は拒否します。削除は1つのtransactionにまとめ、Undoは1回です。transactionが既に開始されている場合は拒否します。
- 削除0件なら履歴もdirtyも変えません。
- 1つの `CsvDocument` は1つのphysical sourceです。複数sourceを跨ぐ重複除去は、source別または明示policyが必要なため扱いません。
- Calculation Bindingの追従は #343 の範囲です。

## Split Column / Combine Columnsの実装契約（#314）

実装は `src/process/column_reshape.rs` です。最終確認日: 2026-11-07。

- Splitは `plan_split_column(列, 区切り, 新header列, 元列を残すか)` で計画し、`apply_split_plan` で適用します。区切りは空でない文字列で、出力列数は新headerの個数です。
- 各データ行の値は区切りで最大「出力列数」個に分けます。足りない分は空文字、余りは最後の列へ区切りごと入れます。新しい列は元列の直後に入ります。
- Combineは `plan_combine_columns(列群, separator, 新header, 元列を残すか)` で計画し、`apply_combine_plan` で適用します。列は2個以上で重複不可、結合は指定した列順です。空cellも飛ばさずseparatorで結びます。新しい列は最も右の元列の直後に入ります。元列を削除すると、残る列の相対順は変わりません。
- 比較・結合はraw文字列だけです。header行（0行目）は分割・結合せず、新しい列のheaderに指定したheaderを書きます。
- 新headerは空文字不可で、新header同士、および適用後に残る既存headerと重複できません（削除する元列のheaderは再利用できます）。
- 計画は適用時に作り直して比較し、計画後にcellが変わっていれば拒否します。対象列が範囲外、またはその列を持たない行がある場合も拒否します。
- 列追加・値設定・元列削除を1つのtransactionにまとめ、Undoは1回です。途中で失敗した場合はrollbackし、documentは変更されません。
- 検証ruleのtarget indexは `insert_columns`/`delete_columns` と同じ規則で追従します。新しい値が規則に反する場合は全体を拒否します。
- `plan_transform` の `structure_changes` は適用順の列変更です。Splitは元列の直後への列追加と、元列を削除する場合の列削除です。Combineは最も右の元列の直後への列追加と、元列を削除する場合の右の列からの削除です。
- 呼び出し側は `commit_transform` が成功した後に、この一覧を依存先へ渡します。失敗時は渡しません。
- View設定・Calculation Bindingのidentity再解決は構造変更通知（#343）の範囲で、未接続です。View設定の再解決規則と、Undo/Redo時の通知は未定義です。
- 1つの `CsvDocument` は1つのphysical sourceです。source間の列結合は扱いません。

## View Sort順を正本へ反映（#312）

実装は `src/process/sort_rows.rs` です。最終確認日: 2026-11-08。

- Sort keyは `SortKey { column, direction, kind }` で、先頭が最優先です。比較方式は `Raw`（raw文字列のバイト順。暗黙の型推論をしない）と `Number`（明示的に数値として比較）です。
- `Number` で有限の数値として読めないcell（空・文字・NaN・無限大）は、方向に関係なく末尾の未解決グループへ元の順で置きます。
- `plan_sort_rows` がdocumentを変更せずに `RowOrderPlan`（新しい行順）を作ります。計画だけではCSVもdirty状態も変わりません。
- 対象はheader行を除く全データ行です。Filterで隠れた行も並べ替えに含め、行を削除せず、失いません。
- 同順位は元の行順を保つstable sortです。
- `apply_row_order_plan` は計画を作り直して一致を確認し、古い計画を拒否します。全行を置き換えて検証し、1回のUndoで記録します。並びが変わらないなら何も記録しません。
- `CsvDocument` は1つのphysical sourceなので、この反映はsingle sourceだけです。複数sourceにまたがるViewは `reject_multi_source(source_count)` で拒否し、source内の並び替えか、行を明示的に移す別Commandを使います。
- View Sort設定そのもの（`view.sort.*`）の保存・GUI接続は別Issueの範囲です。ここでは同じkeyを受け取って行順へ反映するcoreだけを提供します。

## GUI（#316）

状態: 実装済み（`src/gui/transform_panel.rs`）。最終確認日: 2027-01-01。

### 範囲

| 区分 | 内容 |
| --- | --- |
| 対象 | 単一の `CsvDocument` に対する、View順の反映、Trim、大文字小文字変換、Split Column、Combine Columns、Remove Duplicates |
| 対象外（後続Issue） | Filter結果の削除（`delete_filtered_rows`）、`danger` フラグと危険操作の分離表示、source別件数のpreview |
| 対象外（他のIssue） | 置換（#258）、複数source、構造変更通知（#343） |

対象外（後続Issue）の3項目は、coreに実装がありません。#316とは別のIssueを作成し、core、preview、Commandをまとめて扱います。#316では、無効なCommandや空の処理を先に登録しません。このため、Issue本文の「filtered rows delete」は#316では満たしません。

### previewの置き場所

- Commandを実行すると、modalのpreviewパネルを開きます。別windowは作りません。部品は `egui::Modal` で、全操作が共通の1つを使います。
- 理由は、計画を作ってから確定するまで、表の編集とView操作を止められるためです。
- パネルを開いている間のfocusは `Modal` です。他のworkspace commandは実行しません。

パネルは上から次の順に並べます。

1. 操作名と「CSVの値を書き換えます。表示だけの並べ替え・絞り込みとは異なります。」の説明
2. 操作別の入力欄
3. 「プレビュー」ボタン
4. 件数（変更cell、移動する行、削除row、追加column、削除column。0の項目は出しません）
5. 変更前と変更後のsample（先頭から最大20件。残りは「ほかN件」と表示します）
6. validation違反（cellの番地と理由）と拒否理由
7. stale警告
8. 「確定」と「キャンセル」

| Command | 入力欄と初期値 | sample |
| --- | --- | --- |
| View順を反映 | なし。現在のViewの並べ替え列と方向を読み取り専用で表示します | 元の行番号、新しい行番号、並べ替え列の値 |
| Trim | 対象（選択列・選択範囲）、位置（両側・先頭・末尾。初期値は両側） | cellの番地、変更前、変更後 |
| 大文字小文字 | 対象（選択列・選択範囲）、方向（大文字・小文字） | cellの番地、変更前、変更後 |
| Split | 列（初期値は選択列）、区切り、新header（追加と削除ができる一覧。初期は2個）、元列を残すか（初期値は残す） | 行番号、元の値、分割後の各値 |
| Combine | 列（順序を指定できる一覧）、separator、新header、元列を残すか（初期値は残す） | 行番号、元の各値、結合後の値 |
| Remove Duplicates | key列（複数選択。初期値は選択列）、残す行（最初・最後。初期値は最初） | 削除する行番号、残る行番号、削除する行の値 |

- View順の反映は、絞り込みで隠れた行も対象です。パネルにその旨を表示します。
- 並べ替えが無いViewでは、View順の反映のパネルに「並べ替えが指定されていません」と表示し、確定を無効にします。
- 並べ替えkeyは、表示の並べ替えと同じ列・方向・`Raw` 比較にします。画面の順と確定後の順が一致します。

### 計画と確定

1. 「プレビュー」は `plan_transform` を1回だけ呼びます。入力中に自動で再計画しません。全cellの検証が、入力のたびに走ることを避けるためです。
2. 入力を変えたら、計画とpreviewを捨てます。
3. 「確定」は、計画があり、validationが成功し、変更があり、staleでない場合だけ有効です。無効のときは、理由を1行で表示します。
4. 「確定」は `commit_transform` だけを呼びます。成功したらパネルを閉じ、下部に件数を1行で示します。1回のUndoで戻せます。
5. `commit_transform` が失敗したら、パネルを閉じずに理由を表示し、計画を捨てます。
6. 「キャンセル」とEscは、何も変えずに閉じます。
7. `plan_transform` が入力を拒否したら、理由をパネル内に表示します。

stale判定は、`plan.stamp()` と `CsvDocument::transform_stamp()` の比較です。外部変更の再読込などで不一致になったら、「表が変わりました。プレビューをやり直してください。」と警告し、確定を無効にします。

### previewは計画から作る

GUIは、件数、sample、違反を自分で計算しません。表示するのは `TransformPlan` の内容だけです。

現在の `TransformPlan` は、置換以外の変更前後を公開していません。#316では、coreに次を追加します。

- `TransformPreview` に、移動する行数 `moved_rows` を追加します。View順の反映では、現在の `changed_cells`（移動行数×列数の概算）を表示しません。
- `TransformPreview` に、操作別のsample `samples`（最大20件）と全件数を追加します。各sampleは、行番号、列番号（該当する場合）、変更前の値の一覧、変更後の値の一覧、残る行番号（重複除去だけ）と、新しい行番号（View順の反映だけ）を持ちます。View順の反映の `changed_cells` は0です。
- sampleは `plan_transform` が、計画と同じdocumentから作ります。

### CommandとAlt KeyTips

メニューは **編集 → データ整形** のサブメニューにまとめます。最上位のメニューは増やしません。表示メニューには置きません。表示メニューは非破壊の操作の場所だからです。

| Command ID | 表示名 | Alt経路 |
| --- | --- | --- |
| `data.order.apply_view` | 現在の並べ順をCSVに反映 | Alt, E, D, O |
| `data.text.trim` | 空白を除去 | Alt, E, D, T |
| `data.text.case` | 大文字・小文字を変換 | Alt, E, D, C |
| `data.column.split` | 列を分割 | Alt, E, D, S |
| `data.column.combine` | 列を結合 | Alt, E, D, J |
| `data.rows.remove_duplicates` | 重複行を削除 | Alt, E, D, D |

- `E, D` は階層だけで、Commandを割り当てません。後続の `data.delete.filtered_rows` も、この階層の下に置きます。
- 専用ショートカットは割り当てません。
- 適用範囲は、Table Editorの通常focusです。有効条件は、CSVがあり、未適用のCSV textが無いことです。選択列が無いなどの不足は、パネル内で示します。
- 表示名・説明・分類は、他のCommandと同じく翻訳カタログから引きます。分類は「編集」です。
- Alt KeyTipsは登録されたAlt経路をたどって実行します。6つの経路の到達はKeyTipsのテストで確認します。

### テスト

- 6つのCommandが登録され、IDとAlt経路が衝突しないこと。
- キーボードだけで、入力、プレビュー、確定、キャンセルができること。
- previewの件数とsampleが、確定後の内容と一致すること（core）。
- キャンセル、validation失敗、staleで、正本・履歴・dirtyが変わらないこと。
- 重複除去は、確定前に削除件数が表示されること。
- 確定後のUndoが1回で戻ること。
