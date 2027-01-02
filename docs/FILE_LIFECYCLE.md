# New / Open / Save As ファイルライフサイクル契約

## 要約

- 目的: 新しいCSVを作成し、編集し、名前を付けて保存する導線の契約を定めます。New CSV、first Save、Save As、Save Copy、Transition Guard、path safetyを対象にします。
- 状態: 確定（#331の設計トラッカーで採用案を決定。#332〜#335は実装済み）。
- 採用案: Save AsとSave Copyを別Commandに分け、保存先の選択・上書き確認・未保存作業の判定を、Command層の1か所（Transition Guard）に集めます。GUI・CLI・DSLは同じCommandを呼びます。
- 依存: #333はこの契約と#332の`CsvDocument`を前提にします。#334・#335（New Project）はTransition Guardを共有するため、Guardの本体は#333の最初の工程で作ります。
- 最終確認日: 2026-12-25
- 関連文書: [PERSISTENCE_CONTRACT.md](PERSISTENCE_CONTRACT.md)（保存先・上書き・同一実体）、[SESSION_STATE_TRANSITIONS.md](SESSION_STATE_TRANSITIONS.md)（未保存判定の単一化）、[COMMAND_REGISTRY.md](COMMAND_REGISTRY.md)（Command・Alt KeyTips）、[PROJECT_API_AND_INIT_DSL.md](PROJECT_API_AND_INIT_DSL.md)（New Project）。
- 対象外: 既存CSVのOpen、Export（別契約）、暗号化保存、New Projectの初期構成（#334の設計）。

## 目的

Rowlyを起動してから新しいCSVを作成し、編集し、名前を付けて保存できる基本導線を定義します。

## 設計判断

### 検討した案

| 案 | 内容 | 利点 | 欠点 | 判定 |
| --- | --- | --- | --- | --- |
| A（採用） | `file.save_as`（保存先を付け替える）と`file.save_copy`（コピーだけ作る）を別Commandにし、Transition GuardはCommand層の1関数にする | AGENTS.md原則2・3に沿う。GUI・CLI・DSLが同じ経路を使う。Alt KeyTipsで別々に到達できる | Commandが増える | 採用 |
| B | `file.save_as --mode copy\|rebind`のように1Commandへまとめる | Command数が少ない | 「backingが変わるか」が引数の値に隠れ、誤操作しやすい。Alt KeyTipsで区別できない。本契約の「Save Copy」と「Save As」を分けるという前提に反する | 却下 |
| C | 各GUI handlerが上書き確認と未保存判定を持つ | 実装が小さく見える | 入口によって挙動が変わる。SESSION_STATE_TRANSITIONS.md 5の「個別handlerで独自のdirty判定を書いてはならない」に反する | 却下 |

### 採用理由

- AGENTS.md原則2（GUI・CLI・DSLは同じCommand Registryを通す）と原則3（全GUI操作はAlt KeyTipsから到達できるCommand）を満たします。
- SESSION_STATE_TRANSITIONS.md 5の「同じ遷移判定を使う」を、Transition Guardを1関数にすることで守れます。
- 依存順は#332（完了）→ #333（Guard・Command・GUI）→ #334・#335（New Projectがそのまま使う）で、後続Issueを止めません。

## New CSV

新規CSVは最初から勝手なtemporary fileを正本にしません。

session内に保存先未割当のcanonical documentを作ります。

```text
Backing
├─ Unassigned
└─ File(path, generation)
```

Unassignedでもcanonical table / Undo / validation等は通常どおり動作します。

## 初期table

無限空白sheetは作りません。

New CSV時に:

- 空table
- 初期row/column数
- optional header row

を明示して作成できるようにします。

1.0 GUI既定は小さな有限tableを作るか、0行0列から『行/列を追加』で始められる設計にします。

存在しない100万セルを仮想生成しません。

## first Save

BackingがUnassignedの状態で `file.save` を実行した場合、Save As相当のpath選択が必要です。

- GUIでは保存先のpath選択を開き、選ばれたpathで`file.save_as`と同じ処理を行います。
- 対話なしCLIではpath未指定ならInteractionRequired相当errorです。
- 既存fileが選ばれた場合は、上書き確認を得るまで保存しません（後述の「Save As」）。

## Save As

Save Asはcanonical contentを別pathへ保存し、そのpathを新しいbackingとして採用します。

成功時:

- canonical contentは同じ
- document/session identityは維持
- backing locator / generation更新
- dirtyをcleanへ

旧fileは削除しません。

### 保存先が既に存在する場合

- 既存fileへは黙って上書きしません。`DestinationExists`相当のerrorを返します。
- 上書きするには、利用者が確認した後に、呼び出し側が上書きを明示する引数（CLIでは`--overwrite`相当）を渡します。GUIでは確認ダイアログの「上書き」で同じ引数を付けます。
- 現在のbackingと同じ実体へのSave Asは、通常の`file.save`（expected generation付きreplace）と同じ扱いにします。

## Save Copy

『コピーを保存』とSave Asを分けます。

```text
file.save_as      -> 新pathを今後のbackingにする
file.save_copy    -> copyだけ作り現在backingは変えない
```

Exportとも区別します。

- Save Copyは現在のbacking・generation・dirty状態を変えません。
- Save Copyの保存先が現在のbackingと同一実体の場合は拒否します（`file.save`を使うよう案内します）。
- 既存fileへの上書きは、Save Asと同じく明示的な上書き指定を要求します。
- Save Copyのcore操作（`save_copy`）は#332に含まれていません。#333の範囲に含め、Command・GUIを接続する前に作ります。

## New during unsaved work

New CSV / New ProjectもTransition Guardを通します。

未適用Code、未保存CSV、Conflict等を無確認で破棄しません。

### Transition Guardの契約

- Guardは「現在のsessionを捨てる可能性がある操作」の入口で1回だけ呼びます。対象はNew CSV、New Project、Open CSV、Open Project、Close、Quit、Project source切替です（SESSION_STATE_TRANSITIONS.md 5）。
- Guardの戻り値は次の3つに限ります。
  - `Clean`: 破棄してよい
  - `NeedsConfirmation(一覧)`: 未保存・未適用の項目を示し、利用者の確認を待つ
  - `Blocked(理由)`: Conflictなどにより、確認でも進めない
- 利用者が破棄を選ぶまで、sessionとbackingには一切触れません。
- GUIの確認画面は、Open、新規作成、New Project、source切替で共通です（#216）。破棄と取消に加え、保存で全項目を解消できる場合（保存先があり、未適用の作業が無く、計算定義はProjectを開いているとき）は保存も選べます。保存に成功して未保存が無くなった場合だけ続けます。
- Projectのmanifest・生成設定の未保存状態は、計算定義の未保存と同じ項目として扱います。
- 計算パネルの適用していない入力中の式は、選択cellを移すと読み直す一時的な入力として扱い、確認の対象にしません。

## path safety

Save As / Save CopyはPERSISTENCE_CONTRACT.mdへ従います。

- existing destination overwrite確認（上記の明示的な上書き指定）
- input alias safety（入力と同一実体の出力を拒否する。PERSISTENCE_CONTRACT.md「同一実体の検出」）
- temporary + atomic replace
- lossless-or-error

## New Project

Project作成はCSV作成とは別Commandです。

既存CSVをProjectへ追加する場合もsource identity / project rootを明示します。

New Projectの初期構成は[PROJECT_API_AND_INIT_DSL.md](PROJECT_API_AND_INIT_DSL.md)の#334設計に従います。Transition Guardは本文書の契約をそのまま使います。

GUI（#335、`src/gui/new_project.rs`）の動きは次のとおりです。

- `project.new`（File → New Project、Ctrl+Shift+N、F → P）は、Guardを通してから入力画面を開きます。
- 置き先のfolderと名前はpathの文字入力で指定します。作成する項目をpreviewし、衝突などのerrorは画面内に表示して入力を残します。上書きの操作はありません。
- 現在のCSVの追加は任意です。保存先未割当のCSVと、`.rowlyx` の一時workspace内のCSVは追加できません。
- sourceを追加した場合は作成したprojectを開きます。sourceの無いprojectは現状のGUIで開けないため、現在のsessionを保ち、作成先を表示します。

## コマンド

```text
file.new_csv
project.new
file.save
file.save_as
file.save_copy
```

全GUI操作をAltから辿れます。

- 各CommandはCommand Registryに1つずつ登録し、GUIはそのCommandを呼びます（[COMMAND_REGISTRY.md](COMMAND_REGISTRY.md)）。
- Command IDは登録後に変更しません。

## 依存と実装順序

| 順 | Issue | 内容 | 先行条件 |
| --- | --- | --- | --- |
| 1 | #332 | 保存先未割当の`CsvDocument`、`save_first`、`save_as`（実装済み） | なし |
| 2 | #333 | Transition Guard（1関数）→ `save_copy` core → `file.new_csv`・`file.save_as`・`file.save_copy`のCommand登録とAlt KeyTips接続（実装済み） | #332 |
| 3 | #334 | New Projectの初期構成（DSL・project tree） | #333のGuard |
| 4 | #335 | New ProjectのCommand登録とAlt KeyTips接続 | #334 |

#333と#334は、Guardの関数シグネチャが決まれば並行できます。#334はCSV用のGUIに依存しません。

## テスト

- New CSVでdisk fileを勝手に作らない
- Unassigned documentの編集/Undo
- first Saveがpathを要求
- Save As後にnew backingへSave
- Save Copy後もold backing維持
- Save Copyが現在backingと同一実体なら拒否する
- 既存pathへのSave Asは明示的な上書き指定なしに拒否する
- unsaved work中NewでTransition Guard（`Clean` / `NeedsConfirmation` / `Blocked`の3分岐）

この日本語版をファイルライフサイクルの正本とします。

## 未決事項

- Close・Quit（ウィンドウを閉じる操作）は、ウィンドウの閉じる要求（close_requested）をTransition Guardの`Discard`で判定します。`Clean`なら閉じ、`NeedsConfirmation`なら閉じる要求を取り消して共通の確認画面を開き、利用者が破棄を選んだ後だけ閉じます。`Blocked`なら閉じずに理由を表示します。
- Alt KeyTipsの打鍵による実行は、共通のKeyTips実装(`src/gui/keytips.rs`)が行います。New Projectは Alt → F → P です。

## Transition Guardの実装契約（#333）

状態: 実装済み（`src/process/transition_guard.rs`の`transition_guard` / `save_as` / `save_copy`、`CsvDocument::save_copy`）。

- `save_copy`の戻り値は`Result<(), DocumentError>`です。
- 競合draftは、local側の値が現在のtableへ再適用されていない場合に`Blocked`とします。
- projectのsourceとして開いたdocumentのSave Asは、保存先がprojectのfolder内か外かで動きを分けます（`save_as_project_source`）。
  - project外はExportです。コピーを書くだけで、projectは変えません（backing・manifestは元のままで、新しいfileはprojectに入りません）。
  - project内は参照を付け替えます。CSVの保存とmanifestのsource path更新（相対path）を行い、どちらかに失敗した場合は両方とも変更前に戻します。元のCSVは変更しません。
  - `.rowlyx`のprojectのfolderは、session中の展開先workspaceです。
- Save Copyはbackingもprojectも変更しません。
- Windowsのhard linkは、同一実体として検出しません。

## 保存先未割当documentの実装契約（#332）

状態: 実装済み（`CsvDocument::new_unassigned` / `new_blank` / `backing_path` / `is_unassigned`）。確認日: 2026-11-06。

- 新規documentはBacking `Unassigned`で作り、diskにfileも一時fileも作らない。編集・Undo・Redo・検証は保存先があるdocumentと同じに動く。
- `new_blank(data_rows, columns, headers)`は行数・列数を明示した有限の空tableを作る。見出し行は任意で、個数は列数と同じでなければerror。0行0列も可。cell総数は100,000以下に限り、存在しない大量のcellを仮想的に作らない。
- `save` / `save_metadata`は保存先が無いと`DocumentError::SaveRequiresPath`で拒否する（対話なしでpathを自動で決めない）。拒否してもfileは作られず、編集内容とdirty状態は失われない。外部変更の確認は対象外（`refresh_if_external_change`は`false`）。
- `save_first(path)`は初回Save用で、まだ存在しない新しいpathにだけ書き、既存のfile（dangling symlinkを含む）は`DestinationExists`で拒否する。書き込みでbackingが決まりcleanになり、以後の`save`は新しいbackingへ書く。存在確認と書き込みの間に別processが同じpathを作る競合は防げない。既存fileを上書きしてよい場合は、利用者の確認を得た呼び出し側が`save_as`を使う。`path()`は保存先未割当のとき空のpathを返すので、保存先の有無は`backing_path()`（`None`なら未割当）または`is_unassigned()`で確かめる。
- 対象外: GUIの`file.new_csv`・path選択UI、Transition Guard、`file.save_copy`、既存の保存先を上書きする確認、New Project（後続Issue）。これらは#333・#334・#335で扱います。
