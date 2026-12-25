# 印刷・PDF・ページ出力の設計契約

## 要約

- Viewで整えた表・Pivot・Chartを印刷・PDFへ出す契約です。印刷設定はCSV正本ではなく、CSVへは何も書きません。
- 状態: 確定（1.0の契約）。確認日: 2026-12-25。設計トラッカーは #306 です。
- 決定: previewと PDF は同じ描画モデル（rendered page model）を入力にします。stale・error・pendingの派生結果を含む出力は、previewでは印を付けて描き、確定（`print.execute` / `export.pdf`）では拒否します。確定はStateStampが一致するpreviewだけを受け付けます。
- 関連文書: [`CHARTS.md`](CHARTS.md)（Chartのfreshness）、[`AGGREGATION_PIVOT.md`](AGGREGATION_PIVOT.md)（Pivotのfreshness）、[`VIEW_MODEL.md`](VIEW_MODEL.md)（View）、[`COMMAND_REGISTRY.md`](COMMAND_REGISTRY.md)（Commandと状態印）、[`SESSION_STATE_TRANSITIONS.md`](SESSION_STATE_TRANSITIONS.md)（StateStamp）。
- 適用範囲: 出力対象、Page Setup、stale、preview、Command境界、テスト観点。
- 対象外: 描画の細部と実装（#308）、PDFファイルの生成（#309）、GUIの配置（#310）。それぞれの設計は本書の「1.0の実装順序と依存」に従います。

## 目的

Viewで整えた表やChartを印刷・PDFへ出せるようにします。

印刷設定はCSV正本ではありません。

## 出力対象

- raw table
- current View
- named View
- Group By / Pivot result
- Chart

を明示的に選びます。

## Page Setup

1.0で:

- portrait / landscape
- paper size
- margins
- scale
- fit width
- header/footer
- repeat header row
- page break preview

を設計対象にします。

## CSVと分離

page breakやmarginのために空行をCSVへ挿入しません。

印刷用の列幅調整でCSV列を変更しません。

## PDF

PDFはrendered outputです。previewとPDFは同じ描画モデル（rendered page model）から作り、別経路で値や改ページを計算しません。

CSV canonical Saveとは別Command:

```text
print.preview
print.execute
export.pdf
```

- `print.preview` は描画モデルを作り、StateStampを付けて返します。CSVを変更しません。
- `print.execute` と `export.pdf` は、確定時点のStateStampが同じpreviewだけを受け付けます。
- 3つのCommandはCommand Registryを通し、GUI・CLI・DSLで同じ境界を使います（[`COMMAND_REGISTRY.md`](COMMAND_REGISTRY.md)）。

## Viewとの関係

current View出力ではFilter / Sort / column layout / formatting / groupingを反映できます。

visual groupingでunderlying dataを削除しません。

## stale data

freshでないderived result（stale・error・pending）が出力対象に含まれる場合、次のように扱います。

| 操作 | 扱い |
| --- | --- |
| `print.preview` | 描画します。該当セルに stale・error・pending の印を付け、件数を画面に表示します。 |
| `print.execute` | 拒否します。errorには該当セルの件数と位置を含めます。 |
| `export.pdf` | 拒否します。`print.execute` と同じ扱いです。 |

- 利用者は `calculation.recalculate` で再計算し、preview を取り直してから確定します。
- 1.0では、stale を含んだまま確定する上書き手段を設けません。
- 古い計算値を正常帳票として黙って出力しません。

## print preview

previewは出力時のStateStampを持ちます。StateStampの構成は [`COMMAND_REGISTRY.md`](COMMAND_REGISTRY.md) の状態印に従います。

確定時にStateStampを現在値と比べ、一致しない場合は確定を拒否して「古いpreviewです。再previewしてください」と示します。

データ変更後に古いpreviewをそのまま印刷しません。

## header/footer

page number、file/project名、View名等を表示できます。

CSV cellへ書き込みません。

## keyboard

Print Preview / Page Setup / Export PDFの全操作をAltから辿れます。

dialog内部もkeyboard-onlyで完結します。

## テスト

- print設定でCSV不変
- View filter/sort反映
- stale preview再利用拒否
- derived stale warning
- PDF exportでcanonical dirty不変

この日本語版を印刷・PDFの正本とします。

## 判断記録（#306）

出力の扱いに関する選択肢と、採用・却下の理由を記録します。

| 案 | 内容 | 判定 | 理由 |
| --- | --- | --- | --- |
| A | previewとPDFが同じ描画モデルを使う。staleは既定で確定拒否し、previewには印を付ける。確定はStateStamp一致を要求する | 採用 | 紙やPDFは後から取り消せない。previewとPDFの値・改ページのずれを防げる。#307の純粋な`paginate`を両方で使える |
| B | stale を警告だけにして出力を許す | 却下 | 古い数値が正常帳票として配布されるおそれがある。AGENTS.mdの原則1（表示・計算結果を暗黙に扱わない）に反する |
| C | previewとPDFを別々の経路で描画する | 却下 | 同じViewでも改ページや値がずれる。テストが二重になり、保守の負担が増える |

決定の影響:

- #308・#309・#310の依存が1本の描画モデルに集まるため、どのIssueも他方の描画を再実装しません。
- CSVの正本、View、派生結果のfreshnessは既存の契約（[`VIEW_MODEL.md`](VIEW_MODEL.md)、[`CHARTS.md`](CHARTS.md)、[`AGGREGATION_PIVOT.md`](AGGREGATION_PIVOT.md)）をそのまま使い、本書で新しい状態は増やしません。

## 1.0の実装順序と依存（#308〜#310）

| 順 | Issue | 作るもの | 前提 | 次の作業への引き渡し |
| --- | --- | --- | --- | --- |
| 0 | #307 | Page Setupモデルとページ分割計算 | 済み（下記の実装契約） | `paginate`と`PageSetup`を入力として使う |
| 1 | #308 | 描画モデル、`print.preview`、StateStamp確認、stale印 | #307 | 描画モデルの型と`print.execute`の拒否条件を#309へ渡す |
| 2 | #309 | `export.pdf`（描画モデルからのPDF出力）、Chartの出力 | #308の描画モデル、Chart・Pivotの既存出力 | PDFのCommand IDとエラー種別を#310へ渡す |
| 3 | #310 | Print / Page Setup / PDF Export のGUI | #308・#309のCommand ID | GUIはCommandを呼ぶだけにし、独自の計算をしない |

- #309は#308の描画モデルが統合されてから着手します。同じファイルを#308と#309が同時に編集しないようにします。
- #310は、Alt KeyTipsで全操作に到達でき、dialog内部もkeyboard-onlyで完結することを受け入れ条件にします。

## 未決事項

- PDF内のChartを、ベクタで出すかラスタで出すか。推奨はベクタ優先です。判断は#309で行い、結果を本書へ書き戻します。

## Page Setupモデルとページ分割計算の実装契約（#307）

状態: 実装済み（`src/process/print_layout.rs`、`src/process/print_layout/setup.rs`）。確認日: 2026-11-06。

- `PageSetup`は向き・用紙（A3/A4/A5/B4/B5/Letter/Legal/任意mm）・余白・倍率（固定10〜400%または幅に合わせる）・見出し行の繰り返し・ページ順・ヘッダー/フッターを持つ。CSVの正本ではなくView / print stateで、CSVには何も書かない。
- `paginate(setup, table)`は純粋な計算で、`CsvDocument`を受け取らない。表の寸法（列幅mm・行高mm・見出し行数）はViewの表示設定から呼び出し側が渡す。ページ分割のためにCSVへ空行を足さず、印刷用の列幅もCSVへ書かない。
- 長さは整数のマイクロメートル、倍率はベーシスポイントで計算し、同じ入力なら常に同じページ数・同じ境界になる。
- 幅に合わせるは表の総幅が本文幅を超える場合だけ縮小し（下限10%）、拡大はしない。列は左から詰めて列方向に、行は上から詰めて行方向にページを分ける。
- 見出し行は2ページ目以降の先頭に繰り返し、その高さだけ本文の高さを減らす。見出し行がページ高さ以上なら繰り返しを取りやめ`header_repeat_skipped`で知らせる。
- 1ページに収まらない列・行は単独で1ページを占め、`oversized_columns` / `oversized_rows`に記録する（黙って切り捨てない）。行または列が無い表はページ0。
- ヘッダー/フッターは左・中央・右の文字列で、`{page}` `{pages}` `{file}` `{view}`を展開する。空でないときだけ本文の高さから8mmを取り分ける。
- 1つの長さ（用紙・余白・列幅・行高）は100,000mm以下、行数は1億以下に限り、超える値はoverflowさせずerrorにする。幅に合わせるは、列ごとの切り上げが累積して1ページ幅を溢れる場合に、列数分の余裕を見込んだ倍率へ下げ、最小倍率に達しない限り列を分けない。
- 対象外: 実際の描画・PDF出力、preview、StateStamp、stale警告、keyboard操作（印刷・PDF出力の後続Issue）。