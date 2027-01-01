use rowly::process::{
    CsvDocument,
    view_layout::{DormantColumnReason, ViewLayout, ViewLayoutError},
};
use tempfile::tempdir;

// {
//   "責務": { "headers": "文字列の配列を見出し列にする" },
//   "処理": ["各要素をStringへ変換する"],
//   "引数": { "names": "見出し名" },
//   "戻り値": { "headers": "見出しの一覧" }
// }
fn headers(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

// {
//   "責務": { "sample_layout": "非表示・列順・幅・固定を持つレイアウトを作る" },
//   "処理": ["各指定を設定する"],
//   "引数": {},
//   "戻り値": { "layout": "検証用レイアウト" }
// }
fn sample_layout() -> ViewLayout {
    let mut layout = ViewLayout::default();
    layout.hide_column("b");
    layout.set_column_order(headers(&["c", "a"])).unwrap();
    layout.set_column_width("a", 120.0).unwrap();
    layout.set_freeze(1, 1);
    layout
}

// {
//   "責務": { "visible": "解決結果の物理列位置を表示順で取り出す" },
//   "処理": ["レイアウトを解決して列位置を集める"],
//   "引数": { "layout": "対象レイアウト", "names": "現在の見出し" },
//   "戻り値": { "columns": "物理列位置" }
// }
fn visible(layout: &ViewLayout, names: &[&str]) -> Vec<usize> {
    let resolved = layout.resolve(&headers(names), 10);
    resolved.columns.iter().map(|c| c.column).collect()
}

// {
//   "責務": { "layout_does_not_change_csv": "レイアウトを適用してもCSVが変わらないことを検証する" },
//   "処理": ["CSVを作る", "レイアウトを解決する", "fileの内容と行を比較する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn layout_does_not_change_csv() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("v.csv");
    let table = vec![headers(&["a", "b", "c"]), headers(&["001", " x ", ""])];
    let document = CsvDocument::create(&path, table.clone()).unwrap();
    let before = std::fs::read(&path).unwrap();

    let resolved = sample_layout().resolve(&table[0], 1);

    assert_eq!(resolved.columns.len(), 2);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(!document.is_dirty());
    assert!(document.rows().eq(table.iter().map(Vec::as_slice)));
}

// {
//   "責務": { "settings_follow_headers_after_reorder": "物理列の並びが変わっても同じ見出しへ設定が効くことを検証する" },
//   "処理": ["並びの異なる2つの見出しへ解決して列位置と幅を比較する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn settings_follow_headers_after_reorder() {
    let layout = sample_layout();
    assert_eq!(visible(&layout, &["a", "b", "c", "d"]), [2, 0, 3]);
    assert_eq!(visible(&layout, &["d", "c", "b", "a"]), [1, 3, 0]);

    let resolved = layout.resolve(&headers(&["d", "c", "b", "a"]), 10);
    assert_eq!(resolved.columns[1].width, Some(120.0));
    assert_eq!((resolved.frozen_rows, resolved.frozen_columns), (1, 1));
    assert!(resolved.dormant.is_empty());
}

// {
//   "責務": { "missing_column_is_dormant_and_revives": "消えた列の指定だけが休眠し、戻れば復活することを検証する" },
//   "処理": ["列が欠けた見出しへ解決する", "列が戻った見出しへ解決する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn missing_column_is_dormant_and_revives() {
    let layout = sample_layout();
    let resolved = layout.resolve(&headers(&["b", "c"]), 10);
    assert_eq!(resolved.dormant.len(), 1);
    assert_eq!(resolved.dormant["a"], DormantColumnReason::Missing);
    assert_eq!(visible(&layout, &["b", "c"]), [1]);
    assert_eq!(visible(&layout, &["a", "b", "c"]), [2, 0]);
}

// {
//   "責務": { "duplicate_header_is_ambiguous": "重複する見出しには設定を適用せず休眠することを検証する" },
//   "処理": ["重複見出しへ解決する"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn duplicate_header_is_ambiguous() {
    let resolved = sample_layout().resolve(&headers(&["a", "a", "c"]), 10);
    assert_eq!(resolved.dormant["a"], DormantColumnReason::Ambiguous);
    assert_eq!(resolved.columns.len(), 3);
    assert!(resolved.columns.iter().all(|c| c.width.is_none()));
}

// {
//   "責務": { "show_clear_and_limits": "再表示・幅の解除・固定数の丸め・不正値の拒否を検証する" },
//   "処理": ["指定を戻す", "範囲外の固定数と幅と列順を与える"],
//   "引数": {},
//   "戻り値": []
// }
#[test]
fn show_clear_and_limits() {
    let mut layout = sample_layout();
    layout.show_column("b");
    layout.clear_column_width("a");
    layout.set_freeze(9, 9);

    let resolved = layout.resolve(&headers(&["a", "b", "c"]), 2);
    assert_eq!(resolved.columns.len(), 3);
    assert!(resolved.columns.iter().all(|c| c.width.is_none()));
    assert_eq!((resolved.frozen_rows, resolved.frozen_columns), (2, 3));

    for width in [0.0, -1.0, f32::NAN, f32::INFINITY, 10_001.0] {
        assert_eq!(
            layout.set_column_width("a", width),
            Err(ViewLayoutError::InvalidColumnWidth)
        );
    }
    let before = layout.clone();
    assert_eq!(
        layout.set_column_order(headers(&["a", "a"])),
        Err(ViewLayoutError::DuplicateOrder)
    );
    assert_eq!(layout, before);
}
