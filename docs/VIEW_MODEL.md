# View表示・絞り込み・並べ替えの設計契約

## 要約

- 目的: CSV正本を変えずに表示を調整するViewの契約と、列レイアウトのGUI操作を定めます。
- 状態: 契約は確定です。列レイアウトのGUIは実装済みです（残る差は[現行との差と確認](#現行との差と確認)）。Filter、Sort、コピーは未実装です。
- 最終確認日: 2027-01-01
- 関連文書: [GUIの土台](GUI_FOUNDATIONS.md)、[Command Registry](COMMAND_REGISTRY.md)、[GUI UX](GUI_UX_DESIGN.md)、[データモデルの原則](DATA_MODEL_PRINCIPLES.md)

## 目的

ViewはCSV正本を書き換えず、同じデータを目的に応じて見やすくするための層です。

Filter、Sort、列の並び、非表示、幅、固定、表示形式、同値セルの視覚結合をView設定として扱います。

**表示のためにCSVの行順・列順・値・空欄を変更しません。**

## 絶対条件

1. Filterで行を削除しない。
2. SortでCSVの行順を並べ替えない。
3. 列非表示でCSVの列を削除しない。
4. 列順変更でCSVの列順を変更しない。
5. 表示形式でraw valueを書き換えない。
6. 視覚結合で値を空欄化しない。
7. View上の行・セルから元のphysical source / row / cellへ必ず戻れる。

## Viewの処理順

```text
Canonical CSV / Logical Table
        ↓
行の参照元を解決
        ↓
Filter
        ↓
安定Sort
        ↓
列の表示順 / 非表示
        ↓
表示形式
        ↓
同値セルの視覚結合
        ↓
固定行・固定列 / viewport
        ↓
描画
```

FilterやSortは行のprovenanceを変えません。

## 行の識別

View上の表示行番号を永続identityにしません。

各表示行は少なくとも次へ戻れる必要があります。

```text
ViewRow
├─ logical table identity
├─ source_id / SourceInstanceId
├─ physical record identity
└─ current raw row
```

SortやFilterで表示位置が変わっても、同じphysical rowを指し続けます。

## Filter

Filterは三値で評価します。

```text
一致
不一致
未解決
```

`未解決` は、参照列が消えた、derived resultがstale/error、型解釈に失敗した等です。

既定では未解決行を黙って隠しません。別枠または警告付きで表示します。

### 1.0のFilter対象

- raw文字列
- 明示された列型によるNumber / Boolean等の解釈
- freshなCalculation derived result

表示用にformat済みの文字列だけを根拠にFilterしません。

### 比較

raw文字列では完全一致を基本とし、Contains / StartsWith / EndsWith等を明示できます。

数値比較は列が明示的に数値として解釈される場合だけ行います。暗黙の型推論でFilter結果を変えません。

## Sort

Sortはstable sortとします。

同順位の行は入力順、最終的にはprovenance順を維持し、再描画ごとに順番が揺れないようにします。

複数キーを持てます。

```text
1. status ASC
2. date DESC
3. provenance stable
```

Sort対象もFilterと同様、raw / 明示型 / fresh derived resultを区別します。

stale/errorのderived resultは通常値と混ぜず、未解決グループとして末尾へ安定配置します。

## 列表示

Viewでは次を設定できます。

- 列の表示 / 非表示
- 表示順
- 幅
- 左側固定
- 表示名
- 表示形式

これらはCSV構造を変更しません。

列のidentityは、projectでは一意header等のsemantic identityを優先し、列順変更で設定が別列へ移らないようにします。

参照列が消えた場合は設定を削除せずdormantにし、#69の再解決契約へ従います。

## 固定行・固定列

固定は描画上のviewport設定です。

1.0では先頭N行 / 左N列を基本にします。

固定のために行や列を複製しません。

## レイアウトのGUI（#263）

**要約**: 列の表示/非表示、順序、幅、固定N行/N列、resetを、`表示`メニューと列見出しの右クリックメニューから操作します。レイアウトはViewモードだけに適用し、CSVは一切変更しません。layout coreは#247、Registryは#109、KeyTipsは#113に依存します。

対象外は、表示名と表示形式の編集、名前付きViewの保存操作（[名前付きView](#名前付きview)）、Viewの並びのCSVへの反映です。

### 配置

- `表示`メニューに「列のレイアウト」のグループを置きます。最上位メニューは増やしません。
- 列見出しの右クリックメニューに、非表示、左へ移動、右へ移動、幅の指定、この列まで固定を置きます。対象は右クリックした列です。「列の表示」「レイアウトをリセット」も置きます。
- 両方の入口は同じCommand IDを実行します。右クリックメニュー専用の操作は作りません。
- Viewモード以外では、グループを無効表示にし、「レイアウトはViewモードで使います」と理由を示します。

### モードと選択・コピー・貼り付け

**規則: レイアウトはViewモード（`WorkspaceMode::Viewer`）だけに適用します。Edit（`TableEditor`）は生の表をそのまま表示し、レイアウトを適用しません。** Editへ切り替えてもレイアウトの設定は消えず、Viewへ戻ると再び適用します。現在EditにあるColumnLayoutの幅と折り返し（ドラッグ、ダブルクリック、`view.wrap_all`）は、Edit専用の表示状態として残します。この節のレイアウトとは共有しません。

| 操作 | Viewでの動作 |
| --- | --- |
| 移動・範囲拡張 | 表示中の列を表示順にたどります。非表示列は飛ばします。 |
| 選択中の列を非表示 | 右隣の表示列を選びます。右隣がなければ左隣を選びます。 |
| 列順の変更 | 選択は同じ列を指し続けます。範囲選択は解除し、active cellだけを残します。 |
| コピー | 表示中の列だけを表示順でコピーします。非表示列の値は含めません。 |
| 貼り付け | 対象は表示中の列だけです。非表示列へ書き込む貼り付けは拒否し、「非表示の列には貼り付けられません。列を表示するか、Editで貼り付けてください」と表示します。部分適用はしません。 |
| Editへ切り替え | provenanceで同じ元の行と列のセルへ移ります。 |

1.0のViewはCSVへ書き込まないため（[3モードの責務](GUI_FOUNDATIONS.md#3モードの責務)）、Viewでの貼り付けは全て拒否し、理由をメッセージで示します。将来Viewに書込みを追加する場合も、非表示列への書込みは拒否します。これにより非表示のデータを上書きしません。

### 固定行と固定列

- 固定行は、見出し行を除くデータ行のうち、CSVの元の順で先頭N件です。Viewの上端に常に表示します。
- 固定行はSortの対象から除きます。Filterは固定行を隠しません。Filterの条件に一致しなくても表示します。
- 固定列は、非表示と順序を適用した後の左端N列です。列を移動して境界を越えると、固定される列が変わります。
- Nは0以上の整数で、0は固定なしです。現在の行数や列数を超えるNは値を保持し、存在する分だけ固定します。
- 固定部分が画面より大きい場合は、値を変えず、固定部分もスクロールできるようにして注記を出します。

### 表示できない状態と休眠（dormant）

- 参照する列が見つからない設定は削除せず、dormantとして保持します。列が戻れば再適用します。
- 同じ見出しが複数あるなど、列を一意に特定できない場合も推測せずdormantにします。
- dormantがある間は、表の上に「見つからない列の設定が N件あります」と表示します。「列の表示」dialogには、列名と「休眠中」の状態を一覧表示します。
- dormantの項目は保存の際にも出力します。明示的な`view.layout.reset`だけが削除し、実行後のstatusに削除件数を出します。元に戻せます。
- 保存された設定を読めない場合は、既定のレイアウトで表示し、理由を示します。元の設定は上書きしません。
- 最後の1列を非表示にする操作と、範囲外の幅の指定は拒否し、理由をstatusに出します。幅は見出しが読める下限と画面幅の上限に収めます。
- bare CSVではレイアウトはsession-onlyです。Projectでの保存は[永続化](#永続化)に従います。

### CommandとAlt KeyTips

全てのCommandの適用範囲は、Viewモードの`Workspace` focusです。dialog内の確定と取消は`Modal` focusで完了します。専用ショートカットは割り当てません。対象列は、右クリックの場合はその列、それ以外は選択中の列です。

| 操作 | Command ID | Alt経路 |
| --- | --- | --- |
| 列を非表示 | `view.column.hide` | V → L → H |
| 列の表示（一覧dialog） | `view.column.show` | V → L → S |
| 全ての列を表示 | `view.column.show_all` | V → L → A |
| 列を左へ移動 | `view.column.move_left` | V → L → B |
| 列を右へ移動 | `view.column.move_right` | V → L → F |
| 列幅の指定（数値dialog） | `view.column.width.set` | V → L → W |
| 固定する行数（数値dialog） | `view.freeze.rows.set` | V → L → R |
| 固定する列数（数値dialog） | `view.freeze.columns.set` | V → L → C |
| レイアウトをリセット | `view.layout.reset` | V → L → X |
| レイアウトを元に戻す | `view.layout.undo` | V → L → Z |

- 「この列まで固定」は、`view.freeze.columns.set`に列数を引数で渡します。dialogは開きません。
- `view.layout.reset`は1つのCommandで、表示、順序、幅、固定、dormant項目をまとめて既定に戻します。Filter、Sort、CSVは変えません。
- レイアウトの各操作は1回を1単位として、`view.layout.undo`で戻せます。履歴はsession内だけで、CSVの`edit.undo`とは分けます。redoは1.0の対象外です。
- 登録時の衝突検証で経路が重なる場合は、経路だけを調整し、IDは変えません。

### 現行との差と確認

Viewer（`src/gui/view_grid.rs`、`src/gui/view_layout.rs`）は、レイアウトの適用と、対象列の選択（セルのクリックと左右キー）を持ちます。次は未実装です。

- 範囲選択、上下キーの移動、コピー、Sort、Filter。固定行がSortとFilterを受けない規則は、これらを実装するときに適用します。
- Projectへのレイアウトの保存と読込。現在はProjectでもsession-onlyです。
- Viewモードへ切り替えるCommandは`mode.view`です。Alt経路は`V → V`（表示メニューの「ビューアー」と同じ）です。Editへは`mode.edit`（`V → E`）、Codeへは`mode.code`（`V → C`）を使います。いずれも専用のCtrlショートカットは割り当てません。
- 切替のCommandは、Viewモードの表示先だけを変えます。CSVも、レイアウトも、Filter・Sortも変えません。
- 切替のAlt経路は登録時の衝突検証の対象です。`V → V`がviewの他のCommandと重なる場合は、切替の経路だけを調整し、IDは変えません。

受け入れ確認は次のとおりです。

- どの操作でもCSVの列構造と値が変わらないこと。
- キーボードだけで全操作ができ、Alt到達性テストが通ること。
- 非表示列がある状態のコピーと貼り付けで、非表示の値が出力も上書きもされないこと。
- SortとFilterを適用しても固定行が上端に残ること。
- 見つからない列の設定が、再保存後も残ること。

## 名前付きView

一連のView設定を名前付きで保存できます。

```text
ViewProfile
├─ name
├─ filters
├─ sort_keys
├─ column_layout
├─ formatting
├─ grouping
└─ freeze
```

bare CSVではsession-onlyです。

Projectではgenerated init DSLへ保存し、user.rlyを上書きしません。

### active View

Projectは複数の名前付きViewを持てますが、active ViewはUI状態です。

active Viewをprojectへ保存するかは設定として明示し、CSV正本とは無関係です。

## ViewとEditの関係

1.0ではViewのFilter / SortはViewだけに適用します。

Editへ切り替えたとき、View上の表示順をそのままCSV行順として扱いません。

Viewで選択した行からEditへ移動する場合はprovenanceを使って元のcanonical rowへ移動します。

将来『Viewの並びをデータへ反映』を提供する場合は、明示的なデータ変更Commandとして別機能にします。

## コピー

曖昧にしません。

- raw CSVをコピー
- Viewに表示している文字列をコピー

を別Commandとして扱います。

表示形式を適用した値をコピーしただけでCSV値が変わったことにはしません。

## コマンド

例:

```text
view.filter.add
view.filter.clear
view.sort.add
view.sort.clear
view.column.hide
view.column.show
view.column.show_all
view.column.move_left
view.column.move_right
view.column.width.set
view.freeze.rows.set
view.freeze.columns.set
view.layout.reset
view.layout.undo
view.profile.activate
view.profile.save
view.profile.delete
```

GUIに出す操作は全てAlt KeyTipsから到達可能にします。

## 永続化

View設定はCSV外です。

Project内では #60 のgenerated init DSLを使います。

保存失敗時はstagingを保持し、CSV保存成功とView設定保存成功を混同しません。

## 外部変更

外部変更後は設定を全resetしません。

source / header / logical identityごとに再解決し、壊れた項目だけdormantへ移します。

## 性能

Filter / Sortは大規模CSVでも全コピーを前提にしません。

初期実装ではrow index/provenanceの配列をView側に作り、canonical rowsを複製しない構造を優先します。

## テスト

- FilterでCSV行数・値が変わらない
- SortでCSV行順が変わらない
- 複数キーSortがstable
- stale derived filterが行を黙って消さない
- 列非表示 / 並べ替え / 幅変更でCSV不変
- View選択からphysical provenanceへ戻れる
- project再openで名前付きViewを復元
- missing columnだけdormantになり他設定を維持

## View layout coreの実装契約（#247）

状態: 実装済み（`src/process/view_layout.rs`）。確認日: 2027-01-01。

- `ViewLayout`は、非表示・列順・列幅・固定行数・固定列数のView設定です。`CsvDocument`を受け取らず、CSVは変わりません。
- 列は見出しで指定します。`resolve(headers, row_count)`が現在の物理列位置へ引き直すため、列順が変わっても同じ列に効きます。
- 表示順は、列順に指定した列が先で、指定の無い列は物理順で後ろに続きます。非表示の列は順序と幅の指定を保ちます。
- 見出しが無い指定は`Missing`、同じ見出しが複数ある指定は`Ambiguous`として休眠します。指定は捨てず、解決できるようになれば再び効きます。重複する見出しの列は、非表示と幅を適用せず表示します。
- 固定は先頭N表示行と左N表示列（非表示を除いた後）で、行数・列数を超える指定は解決時に丸めます。
- 列幅は論理pixelで、正で有限、10,000以下です。
- 対象外: Projectへの保存、GUI・Command登録、grouping。

この日本語版をView表示契約の正本とします。