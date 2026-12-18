# GUIの使いやすさの設計（Excelの代わりに使う画面）

この文書は、Rowly のGUIを「Excelの代わりになる画面」ではなく、「Excelを使わなくて済む画面」として設計するための方針です。目標は [WHY_ROWLY.md](WHY_ROWLY.md) の「Excelを世界から消し去る」であり、Excelを代替することではありません。製品の動機は [WHY_ROWLY.md](WHY_ROWLY.md) を正本とし、GUIの土台の契約は [GUI_FOUNDATIONS.md](GUI_FOUNDATIONS.md) を正本とします。

## 要約

Rowly のGUIは、CSVを開いてすぐ編集でき、変更の範囲と保存状態が常に分かる画面にします。Excelの操作を一つずつ移植するのではなく、表データを扱う主な作業（開く、探す、絞る、直す、計算を確認する、保存する）を、迷わず行える順に並べます。

## 目的

- 初めて使う人が、ヘルプを読まずに CSV を開き、1つのセルを直して保存できること。
- Excel を使う人が、普段の操作（コピー、貼り付け、並べ替え、行の追加）を、説明なしで見つけられること。
- 変更内容が見えること。保存前に、何が変わったかを確認できること。
- CSV の生の値と、計算・表示の結果を、画面上で取り違えないこと。

## Excelから引き継ぐもの・引き継がないもの

| 扱い | 内容 |
| --- | --- |
| 引き継ぐ | セル選択、矢印キーでの移動、Ctrl+C/V、Ctrl+Z/Y、列幅の変更、行・列の挿入と削除 |
| 引き継がない | 仮想的な無限シート、セル結合、画面に出るだけの書式を正本として扱うこと、マクロ、数式だけの特別な状態 |
| 作り直す | 数式の表示は「計算の結果」と「CSVの生の値」を並べて見せる。保存・取り消しは、何が変わるかを先に示す |

## Excelを上回るための比較基準

Excelを使わなくて済むには、Excelの利点を理解したうえで、それを上回る必要があります。Excelの画面を比較対象として調べ、次の4つの軸で、Rowlyが上回るかを確認します。

| 軸 | Excelの見るべき点 | Rowlyで上回る基準 |
| --- | --- | --- |
| 使いやすさ | リボン、数式バー、ステータスバー、右クリックメニュー、オートフィルター | 初回の操作が説明なしで完了する。よく使う操作が一手で届く |
| 見た目 | 罫線、列幅、フォント、配色、ダークモード | 日本語の桁揃えが崩れない。ダークとライトの両方で読みやすい |
| 他アプリとの接続性 | コピー＆ペースト、ファイル形式（XLSX、CSV）、Power Query、Office連携 | CSVを正本にし、コピー、CSV、XLSXへの出力が失われない。外部の変更を検知する |
| 機能 | 数式、並べ替え、フィルター、ピボット、グラフ | 計算の結果と生の値を分けて示す。並べ替えとフィルターは、CSVを壊さずに使える |

比較は、Excelで同じ作業（CSVを開く、1セル直す、列で並べ替える、保存する）を行い、手数と迷った回数で記録します。Excelの画面は、利用者の環境で撮ったスクリーンショットを基準にします。

## Excelの公開情報の調査

Excelの画面と操作は公開情報です。次の内容を、比較の出発点にします。

- **リボンのタブ**: 基本は「ホーム」「挿入」「ページレイアウト」「数式」「データ」「校閲」「表示」です。新しい版では「描画」「ヘルプ」も加わります。このうち、データ（並べ替え、フィルター、データの入手）と数式が、表データの作業の中心です。文書の出典: [Microsoft サポート（Excel 2013 への移行）](https://support.microsoft.com/en-us/office/3b461bad-11e4-4969-8d63-929d1e6c336e)
- **選択したときだけ出るタブ**: グラフやピボットテーブルを選んだときに出ます。
- **名前ボックス**: 選択中のセルの番地か、名前を付けた範囲の名前を表示します。
- **数式バー**: 選択中のセルの値か数式を表示し、編集できます。[F2] はセル内の編集を始めるキーです。
- **ステータスバー**: 選んだ範囲の合計などを表示します。表示する項目は一度に7個程度までにすると把握しやすいとされています。出典: [@IT（ステータスバーの Tech TIPS）](https://atmarkit.itmedia.co.jp/ait/articles/2104/15/news017.html)
- **Alt キーのキーヒント**: Alt を押すと、リボンの各操作に文字が出ます。その文字を続けて押すと、操作できます。例は Alt+H（ホーム）と Alt+Q（検索）です。出典: [Microsoft サポート（Excel のキーボード ショートカット）](https://support.microsoft.com/en-us/office/1798d9d5-842a-42b8-9c99-9b7213f0040f)
- **名前の管理**: 数式タブの「定義された名前」から開きます。出典: [Microsoft サポート（名前の管理）](https://support.microsoft.com/ja-JP/excel/use-the-name-manager-in-excel)

Rowly の比較には、この一覧を使います。ショートカットの完全な一覧は、Microsoft の公式ページと、一覧を載せた公開の解説（[Excel Campus](https://excelcampus.com/shortcuts/)）を基準にします。調べきれなかった項目（Ctrl+Shift+矢印の動作など）は、利用者の環境で確かめます。

## 比較する作業の一覧

Excel と Rowly で同じ作業を並べ、手数と迷いを比べます。Excel の手順は、上の公開情報（Microsoft サポートと Exceljet）をもとにしています。画面の画像は参照のためだけに使い、リポジトリには入れません。Rowly の目標は、同じ作業を Excel より少ない手数で、説明なしに完了させることです。

| # | 作業 | Excel の手順（目安） | Rowly の目標 |
| --- | --- | --- | --- |
| 1 | CSV を開く | ファイル → 開く（CSV は文字コードの確認が出る場合がある） | 起動後すぐ開ける。文字化けを検知して知らせる |
| 2 | 1 セルを直す | セルを選び、F2 か数式バーで編集 → Enter | 選ぶだけで入力欄に生の値が出る。Enter で確定 |
| 3 | 列で並べ替える | 列内のセルを選び、「昇順」か「降順」を押す（2手）。出典: [Microsoft サポート（Excel の基本操作）](https://support.microsoft.com/en-us/excel/basic-tasks-in-excel) | 見出しを押すだけで並べ替え。元の CSV は変えず、表示だけを変える |
| 4 | 条件で絞り込む | 表にしてからフィルターを使い、表示する値のチェックを外す。出典: [Microsoft サポート（Excel の基本操作）](https://support.microsoft.com/en-us/excel/basic-tasks-in-excel) | 絞り込み中であることを画面に出し、一手で解除できる |
| 5 | 行を追加する | 行内のセルを選び、ホーム → 挿入 → シート行の挿入（2手）。右クリックからも可能。出典: [Microsoft サポート（行と列の挿入・削除）](https://support.microsoft.com/excel/get-started/insert-or-delete-rows-and-columns-in-excel) | 最終行の下へ、入力するだけで追加できる |
| 6 | 探す | Ctrl+F で検索欄を開き、「次を検索」か「すべて検索」を押す。出典: [Microsoft サポート（検索と置換）](https://support.microsoft.com/en-us/office/find-or-replace-text-and-numbers-on-a-worksheet-0e304ca5-ecef-4808-b90f-fdb42f892e90) | 検索欄が常に見えている。全操作を Command Palette から探せる |
| 7 | 取り消す | Ctrl+Z（クイックアクセスツールバーの「元に戻す」でも可） | Ctrl+Z。取り消しの内容を下部に一行で示す |
| 8 | 保存する | Ctrl+S。初回は保存先とファイル名を選ぶ。出典: [Microsoft サポート（Excel の基本操作）](https://support.microsoft.com/en-us/excel/basic-tasks-in-excel) | Ctrl+S。CSV の生の値をそのまま保存する。変更件数を示す |
| 9 | 表を別アプリへ渡す | Ctrl+C でコピーし、貼り付け先で Ctrl+V。書式や数式も一緒に貼られる。出典: [Microsoft サポート（セルのコピー）](https://support.microsoft.com/en-us/office/copy-cells-5816a5a7-2ee0-4d27-aed7-3a3b9f0a9ed2) | コピーは生の値で渡す。書式が必要なときだけ別の形式を選ぶ |
| 10 | 計算結果を確かめる | セルを選び、数式バーで数式を見る。数式タブには数式の検査の道具がある。出典: [Exceljet（リボンの解説）](https://exceljet.net/videos/a-tour-of-the-excel-ribbon) | 計算結果と生の値を並べて示す |

## 画面の構成

1. **上部**: 開いているファイル名、保存状態（未保存の変更がある、外部で変更された、など）。
2. **中央**: 表。見出し行を固定し、選択中のセルの生の値を入力欄に表示する。
3. **下部**: 選択範囲の件数、計算の結果、操作の結果を伝える一行の文。
4. **Command Palette**: 全ての操作を名前で探せる入口。マウスなしでも同じ操作ができる。

## 操作の原則

- 全てのGUI操作は、Commandとして登録し、Alt KeyTipsとCommand Paletteから到達できること（[COMMAND_REGISTRY.md](COMMAND_REGISTRY.md)）。
- メニューの操作名の右に、そのコマンドのショートカット（例: Ctrl+S）を常に薄く表示する。割り当てが無い操作には何も表示しない。
- Alt KeyTips（例: F、S）は、Alt キーを押している間だけ、操作名の上に表示する（Excel と同じ）。普段の画面には出さない。
- 表示は言語に関係なく同じ文字にする（[LOCALIZATION.md](LOCALIZATION.md) のキー割り当て）。
- 破壊的な操作（行の削除、外部の変更を上書きする保存）は、実行前に件数と影響を示す。
- 日本語を最初から使えること（[GUI_FOUNDATIONS.md](GUI_FOUNDATIONS.md) の日本語フォント）。

## 未決事項

1. **Excel互換のキーを残すか。** 選択肢: (a) 主要なキーはExcelと同じにする、(b) Rowly独自の操作にする。推奨は(a)です。理由は、乗り換えの障壁を下げられるためです。
2. **Ctrl+Space（行・列選択）と日本語IMEの衝突。** 選択肢: (a) Shift+Space/Ctrl+Spaceのまま、(b) 別キー。推奨は(a)で、IME有効時の確認を行います。
3. **Command Paletteの起動キー。** 推奨はCtrl+Shift+Pです。

## 受け入れ条件

- 空の画面から CSV を開き、1つのセルを直して保存するまでが、説明なしで完了すること。
- 全ての操作が、Command Palette から検索して実行できること。
- 未保存の変更の件数が、常に画面に表示されること。

## 関連

- [WHY_ROWLY.md](WHY_ROWLY.md)
- [GUI_FOUNDATIONS.md](GUI_FOUNDATIONS.md)
- [COMMAND_REGISTRY.md](COMMAND_REGISTRY.md)
- [DESIGN_PRINCIPLES.md](DESIGN_PRINCIPLES.md)
