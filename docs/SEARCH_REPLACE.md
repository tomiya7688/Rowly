# 検索・置換の設計契約

## 要約

- 目的: 正本CSVを安全に探し、置換対象を確定してから1つの編集操作として適用します。
- 状態: 単一sourceの検索・置換のcoreと、GUI(#259)のRaw値の検索・置換が実装済みです。
- 最終確認日: 2027-01-01
- 関連: #256〜#259、[Command Registry](COMMAND_REGISTRY.md)、[GUIの土台](GUI_FOUNDATIONS.md)、[GUIの使いやすさ](GUI_UX_DESIGN.md)、[Codeモード編集器](CODE_EDITOR.md)

## 目的

Rowlyの検索は正本CSVを安全に探し、置換は対象を事前に確定してから1つの編集操作として適用します。

## 検索と置換を分ける

検索は読み取り専用です。

置換は正本CSVを変更する明示操作です。

検索結果を表示しただけでdirtyにはしません。

## 検索対象

表形式検索の対象:

- 現在source
- logical table
- 現在selection
- Viewで表示中の行
- 明示した列

Codeモードの文字列検索は別です。

Codeでは未適用text bufferを検索し、Edit / Viewではparsed cellを検索します。

## 値の種類

表形式検索は既定でcanonical raw valueを検索します。

View上の表示文字列やfresh derived resultを検索する場合は、検索対象種別を明示します。

```text
Raw
Derived
Displayed
```

Displayed検索は読み取り用です。Displayed文字列をそのままReplace対象のcanonical valueとみなしません。

## 検索方式

1.0で:

- 完全一致
- 部分一致
- 前方一致
- 後方一致
- 大文字小文字を区別
- 大文字小文字を区別しない
- 正規表現

を提供できる設計にします。

canonical valueをUnicode正規化して書き換えません。検索上の比較処理と保存値は分離します。

## SearchResult

各結果は表示位置だけでなく元データへ戻れるidentityを持ちます。

```text
SearchResult
├─ source identity
├─ CellRef / provenance
├─ raw value
├─ match span
└─ view position if available
```

Sort / Filter中でも結果からphysical cellへ戻れます。

## 次を検索 / 前を検索

順序は検索開始時のscopeに従います。

View scopeならView順、raw source scopeならcanonical順です。

検索中にWorkspaceRevisionが変わった場合は、古い結果一覧を無条件に使わず再検索します。

## 置換計画

Replace Allは直接書き始めません。

```text
検索条件
  ↓
ReplacePlan
  ├─ target cell
  ├─ before
  └─ after
  ↓
全件validation
  ↓
StateStamp再確認
  ↓
atomic commit
```

一件でも入力規則違反・target消失・競合があれば既定では全件適用しません。

## scope

Viewで表示中の行だけを置換する場合、plan作成時にView rowをphysical provenanceへ解決します。

commit直前にView / sourceのStateStampが変わっていれば再計画します。

表示行番号をそのままwrite targetにしません。

## 複数source

logical table全体のReplace Allは複数physical CSVを変更できます。

この場合はSessionChangeSet / OperationIdで1操作として扱い、1回のUndoで全sourceを戻します。

片方だけ変更した途中状態を露出しません。

## header

header行を置換対象に含めるかは明示します。

既定ではデータ行だけを対象にし、header変更は別optionにします。

header置換はcolumn identityやView設定へ影響するため、変更通知でStructure扱いにして再解決を行います。

## preview

Replace All前に件数と差分を確認できます。

例:

```text
42 cells will change
B2  old -> new
B8  old -> new
...
```

previewは古いStateStampに対して作られた場合、確定時に再検査します。

## GUI（#259）

検索と置換は、表の直上に必要なときだけ開く1つのパネルで行います。常設の検索欄は置きません。上部を2行に保ち、表を押し下げないためです（[GUIの使いやすさ](GUI_UX_DESIGN.md)）。

### 初期範囲と対象外

- #259の初期範囲は、Raw値の検索とRaw値の置換です。
- Derived値・Displayed値の検索は、後続Issue（要作成）へ分けます。
- 正規表現、logical table全体（#243待ち）は、coreの実装後に追加します。
- Codeモードの文字列検索は `code.search`（[Codeモード編集器](CODE_EDITOR.md)）が担当します。同じパネル部品は再利用できますが、#259の対象外です。表の置換は実行しません。

### 配置

パネルは表ツールバーの直下、表の直上に幅いっぱいで置きます。ダイアログにはせず、開いたまま表を選択・編集できます。

- `search.open` は検索行だけを出します。
- `replace.open` は検索行と置換行を出します。
- 件数と差分のpreviewは、置換行の下に出します。

開いている間は、表の表示領域がパネルの高さだけ狭くなります。閉じると元に戻ります。

### 部品

| 行 | 部品 | 内容と既定値 |
| --- | --- | --- |
| 検索 | 検索語 | 1行の入力欄です。最後の検索語はセッション内だけで保持します。 |
| 検索 | 範囲（scope） | 「シート全体」（既定）、「選択範囲」、「表示中の行」の3択です。 |
| 検索 | 列 | 「全列」（既定）か、列を1つ指定します。 |
| 検索 | 一致方式 | 「部分」（既定）、「完全」、「前方」、「後方」です。 |
| 検索 | 大文字小文字 | 「区別する」の切り替えです。既定はオフです。 |
| 検索 | 対象 | 「Raw値」を文字で表示します。初期は選択肢にしません。 |
| 検索 | 前へ・次へ・閉じる | 結果は「3 / 12件」の形で示します。0件は「見つかりません」と示します。 |
| 置換 | 置換後の文字列 | 空も指定できます。 |
| 置換 | 見出し行も置換 | 切り替えです。既定はオフです。 |
| 置換 | 置換・すべて置換 | 「置換」は現在の結果セル内の一致を置き換え、次の結果へ進みます。 |

「選択範囲」は、その項目を選んだ時点の矩形を保持します。結果への移動で選択が変わっても、範囲は変わりません。「表示中の行」は、実行の直前にphysical rowへ解決します。

検索語が空のときは、一致方式が「完全」の場合だけ実行できます（空セルを対象にします）。

### previewと差分

「すべて置換」は、書き込まずにpreviewを開きます。

- 先頭に「42件のセルが変わります」を示します。
- 各行は「番地、変更前 → 変更後」です。可視の行だけを生成します。
- 空の値は「（空）」と示します。
- 見出し行を変える場合は、列の設定を再解決することを示します。
- 「42件を置換」と「取り消し」を置きます。0件の場合は、置換ボタンを無効にします。
- 検索条件か置換後の文字列を変えた場合は、previewを閉じます。
- 確定時にStateStampが変わっていた場合は、書き込まずに再計画します。新しいpreviewを示し、もう一度確定を求めます。
- validationに失敗した場合は、1件も書き込まず、理由を示します。

### フォーカス

パネル内の入力欄は `CommandFocus::TextInput` です。パネルはモーダルではないため、`Modal` にしません。

| 場面 | 動作 |
| --- | --- |
| `search.open` | 検索語にfocusし、全文を選択します。開いている場合も同じです。 |
| `replace.open` | 検索語が空なら検索語へ、入力済みなら置換後の文字列へfocusします。 |
| 検索語で Enter / Shift+Enter | 次を検索 / 前を検索します。focusは検索語に残します。 |
| 置換後の文字列で Enter | 現在の1件を置換します。「すべて置換」はEnterから直接実行しません。 |
| ボタンで Enter | そのボタンを実行します。 |
| previewを開く | 「取り消し」にfocusします。 |
| previewで Esc | previewだけを閉じ、「すべて置換」ボタンへ戻ります。 |
| パネルで Esc | パネルを閉じます。 |
| IMEの変換中の Enter / Esc | IMEの確定・取消に使い、検索も閉じる操作もしません。 |

パネル内は Tab / Shift+Tab で全部品を移動できます。閉じたときは、開く直前にfocusしていた場所へ戻します。その場所が無い場合は表へ戻します。最後に移動した結果セルは、activeのままにします。

検索欄でのCtrl+Z / Ctrl+Yは、入力欄の取り消しです。CSVの履歴へは送りません。

### Command

| ID | 専用ショートカット | Alt経路 | 有効なmode | 有効条件 |
| --- | --- | --- | --- | --- |
| `search.open` | Ctrl+F | E → F | Edit、View | CSVあり |
| `search.next` | F3 | E → N | Edit、View | CSVあり |
| `search.previous` | Shift+F3 | E → B | Edit、View | CSVあり |
| `replace.open` | Ctrl+H（macOSはCmd+Option+F） | E → C | Edit | CSVあり、未適用CSV textなし |
| `replace.one` | なし | E → O | Edit | 同上 |
| `replace.all` | なし | E → A | Edit | 同上 |

- 全CommandのfocusはWorkspaceとTextInputです。dialog内（Modal）では無効です。
- Alt経路は既存の「編集」メニュー配下です。新しいtop-levelは作りません。既存の E → U / R / H / P と衝突しません。
- 「編集」メニューにも同じ6件を並べます。パネルのボタンも同じIDをdispatchします。
- `search.next` / `search.previous` は、検索語が無い場合はパネルを開きます。
- `replace.one` は、現在の結果が無い場合は次の結果へ移動するだけで、書き込みません。パネルが閉じている場合はパネルを開きます。
- `replace.all` はpreviewを開くまでを行います。確定はpreviewのボタンです。
- 範囲などの設定、閉じる、previewの確定と取り消しはパネルの部品です。Tab、Enter、Escで操作します。
- macOSでは論理CommandをCmdへ対応させますが、Cmd+HはOSの予約キーです（アプリを隠す操作）。そのため、macOSの`replace.open`は Cmd+Option+F に割り当てます。macOSの多くの編集ソフトで「検索と置換」に使われる慣例に合わせるためです。Windows・Linuxの Ctrl+H は変えません。
- Cmd+Option+Fは`search.open`（Cmd+F）と別の押下なので、登録時の衝突検証で重ならないことを確認します。Alt KeyTipsの経路（E → C）は変わりません。

### 依存と実装順

1. #257（検索core）が先です。`search.open`、`search.next`、`search.previous`、`replace.open`、`replace.one` はこれに依存します。
2. `replace.all` とpreviewは、実装済みの `plan_replace`（#258）を使えます。
3. 未接続の操作は、空の処理でRegistryへ登録しません。

## コマンド

```text
search.open
search.next
search.previous
replace.open
replace.one
replace.all
```

Ctrl+F / Ctrl+H等の専用shortcutに加え、Alt KeyTipsから必ず到達可能にします。

## Undo

Replace Oneは1操作。

Replace Allはscope全体で1操作です。

複数sourceでも1つのapplication-level Undo groupです。

## 性能

巨大CSVでは全SearchResultの文字列copyを避け、source identity / CellRef / match span中心に保持します。

正規表現検索で暴走しない実装を選び、利用者入力を評価言語として実行しません。

## テスト

- 検索でCSV不変
- Sort / Filter中の結果が正しいprovenanceへ戻る
- Replace Allのvalidation失敗で部分変更なし
- multi-source Replace Allが1回Undo
- header replaceで設定再解決
- StateStamp変更後の古いpreviewをそのままcommitしない
- Code検索がcanonical CSVを直接変更しない

## 実装状況

#258 のうち単一sourceの置換は `src/process/replace.rs` にあります。`TransformOperation::Replace` として `plan_transform` / `commit_transform` を通るため、StateStamp確認・全件validation・1 Undoは他の変換と同じ経路です。

- 対象は source全体、選択範囲、物理行の一覧（表示行は呼び出し側が解決）、1cellで、列の限定とheaderの指定ができます。
- 一致は完全・部分・前方・後方と大文字小文字の区別です。Replace Oneは指定cell内の一致を置き換えます。
- header変更の有無は `ReplacePlan::changes_header` で返します。通知の接続は未実装です。
- 未実装: logical table全体（複数source。#243 待ち）、正規表現、Viewの変更検知。

GUI（#259）は `src/gui/search_panel.rs` にあります。「見出し行も置換」がオフの間は、検索も見出し行を対象にしません。macOSの置換ショートカットは Cmd+Option+F です（上記の Command 表を正とします）。

検索core（#257）は `src/process/search.rs` にあります。照合は置換と同じ関数を使います。

- 単一source（`CsvDocument::search`。全体・選択範囲・表示行）と論理table（`LogicalTable::search`）を読み取り専用で検索します。列の限定ができます。
- 照合するのはRawだけです。Derived / Displayed / 正規表現の指定はエラーにし、Rawや文字列照合へ読み替えません。
- `SearchResult` はsource、物理 `CellRef`（0行目はheader）、一致byte範囲、View位置を持ちます。raw値は複製せず、`CellRef` から引きます。
- 順序は行（View指定ではView順、他はcanonical順）、列、cell内の出現順です。next / previousは端で折り返しません。
- 状態は `SearchStamp`（documentのStateStampと、呼び出し側が渡すWorkspaceRevision）で比較し、変わった結果のnext / previousは拒否します。論理tableはWorkspaceRevisionだけで判定します。

この日本語版を検索・置換の正本とします。