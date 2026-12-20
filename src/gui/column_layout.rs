use super::{CELL_WIDTH, ROW_HEIGHT};

/// 列幅の絶対的な下限（見出しの測定値が無い場合の保険）
const ABSOLUTE_MIN_WIDTH: f32 = 40.0;

/// 折り返し行数を見積もるときの1文字の幅（pixel）。全角は2文字分
const CHAR_WIDTH: f32 = 8.0;
/// 折り返しで増える1行あたりの高さ（pixel）
const LINE_HEIGHT: f32 = 15.0;
/// セルの文字の左右の余白の合計（pixel）
const TEXT_PADDING: f32 = 16.0;

/// ```text
/// 責務: [
/// wrapped_lines: 文字列を指定幅で折り返したときの行数を見積もる
/// ]
/// 処理: [
/// 1: 改行ごとに区切る
/// 2: 各区切りの文字幅（全角は2倍）を、余白を除いた幅で割って切り上げる
/// 3: 空の区切りも1行と数え、合計を返す
/// ]
/// 引数: [
/// text: セルの文字列
/// width: 列の幅（pixel）
/// ]
/// 戻り値: [
/// usize: 行数（1以上）
/// ]
/// ```
pub fn wrapped_lines(text: &str, width: f32) -> usize {
    let available = (width - TEXT_PADDING).max(CHAR_WIDTH);
    text.split('\n')
        .map(|segment| {
            let units: f32 = segment
                .chars()
                .map(|c| if (c as u32) >= 0x2E80 { 2.0 } else { 1.0 })
                .sum();
            ((units * CHAR_WIDTH / available).ceil() as usize).max(1)
        })
        .sum()
}

/// ```text
/// 責務: [
/// visible_span: 行ごとの高さから、見える範囲の行と前後の余白を求める
/// ]
/// 引数: [
/// heights: 表示行ごとの高さ
/// spacing: 行の間の隙間
/// min: 見える範囲の上端
/// max: 見える範囲の下端
/// ]
/// 戻り値: [
/// (usize, usize, f32, f32): 描く最初の行、最後の次の行、上の余白、下の余白
/// ]
/// ```
pub fn visible_span(heights: &[f32], spacing: f32, min: f32, max: f32) -> (usize, usize, f32, f32) {
    let mut y = 0.0;
    let mut first = heights.len();
    let mut first_top = 0.0;
    let mut last = heights.len();
    let mut last_end = 0.0;
    for (index, height) in heights.iter().enumerate() {
        let end = y + height + spacing;
        if first == heights.len() && end > min {
            first = index;
            first_top = y;
        }
        if first != heights.len() && y >= max {
            last = index;
            last_end = y;
            break;
        }
        y = end;
    }
    if last == heights.len() {
        last_end = y;
    }
    if first == heights.len() {
        return (first, first, y, 0.0);
    }
    (
        first,
        last,
        first_top,
        (y_total(heights, spacing) - last_end).max(0.0),
    )
}

/// ```text
/// 責務: [
/// y_total: 行の高さと隙間の合計を返す
/// ]
/// 引数: [
/// heights: 表示行ごとの高さ
/// spacing: 行の間の隙間
/// ]
/// 戻り値: [
/// f32: 合計の高さ
/// ]
/// ```
fn y_total(heights: &[f32], spacing: f32) -> f32 {
    heights.iter().map(|height| height + spacing).sum()
}

/// ```text
/// 責務: [
/// ColumnLayout: 列ごとの表示幅と折り返しの有無を保持する。表示だけの状態でCSVには書かない
/// ]
/// フィールド: [
/// widths: 列ごとの幅（pixel）。既定は CELL_WIDTH
/// wrap_columns: 列ごとの折り返し指定
/// wrap_all: 表全体の折り返し指定。真なら全列が折り返す
/// ]
/// 補足: [
/// ファイルを開き直すと reset で既定に戻る。保存はしない
/// ]
/// ```
#[derive(Clone, Debug, Default)]
pub struct ColumnLayout {
    widths: Vec<f32>,
    wrap_columns: Vec<bool>,
    wrap_all: bool,
}

impl ColumnLayout {
    /// ```text
    /// 責務: [
    /// ensure: 列数に合わせて幅と折り返しの配列を整える
    /// ]
    /// 処理: [
    /// 1: 足りない列を既定幅・折り返しなしで追加する
    /// 2: 余る列を切り捨てる
    /// ]
    /// 引数: [
    /// column_count: 文書の列数
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する
    /// ]
    /// ```
    pub fn ensure(&mut self, column_count: usize) {
        self.widths.resize(column_count, CELL_WIDTH);
        self.wrap_columns.resize(column_count, false);
    }

    /// ```text
    /// 責務: [
    /// reset: 全列の幅と折り返しを既定に戻す（ファイルを開き直したとき）
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する
    /// ]
    /// ```
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// ```text
    /// 責務: [
    /// width: 列の現在の幅を返す
    /// ]
    /// 引数: [
    /// column: 列（0始まり）。範囲外は既定幅
    /// ]
    /// 戻り値: [
    /// f32: 幅（pixel）
    /// ]
    /// ```
    pub fn width(&self, column: usize) -> f32 {
        self.widths.get(column).copied().unwrap_or(CELL_WIDTH)
    }

    /// ```text
    /// 責務: [
    /// offset: 指定列の左端までの、先頭列からの幅の合計を返す
    /// ]
    /// 引数: [
    /// column: 列（0始まり）
    /// ]
    /// 戻り値: [
    /// f32: 左端の位置（pixel）
    /// ]
    /// ```
    pub fn offset(&self, column: usize) -> f32 {
        (0..column).map(|index| self.width(index)).sum()
    }

    /// ```text
    /// 責務: [
    /// total: 全列の幅の合計を返す
    /// ]
    /// 引数: [
    /// column_count: 列数
    /// ]
    /// 戻り値: [
    /// f32: 合計幅（pixel）
    /// ]
    /// ```
    pub fn total(&self, column_count: usize) -> f32 {
        self.offset(column_count)
    }

    /// ```text
    /// 責務: [
    /// column_at: 横位置から、その位置を含む列を返す
    /// ]
    /// 引数: [
    /// x: 先頭列の左端を0とした横位置（pixel）
    /// column_count: 列数
    /// ]
    /// 戻り値: [
    /// usize: 列（0始まり）。右端を超えると column_count
    /// ]
    /// ```
    pub fn column_at(&self, x: f32, column_count: usize) -> usize {
        let mut end = 0.0;
        for column in 0..column_count {
            end += self.width(column);
            if x < end {
                return column;
            }
        }
        column_count
    }

    /// ```text
    /// 責務: [
    /// clamp_width: 幅を下限と上限の間に収める
    /// ]
    /// 処理: [
    /// 1: 上限が下限より小さければ上限を下限に合わせる（下限を優先）
    /// ]
    /// 引数: [
    /// width: 希望する幅
    /// min: 下限（見出しが読める幅）
    /// max: 上限（画面の幅）
    /// ]
    /// 戻り値: [
    /// f32: 収めた幅
    /// ]
    /// ```
    pub fn clamp_width(width: f32, min: f32, max: f32) -> f32 {
        let min = min.max(ABSOLUTE_MIN_WIDTH);
        width.clamp(min, max.max(min))
    }

    /// ```text
    /// 責務: [
    /// set_width: 1つの列の幅だけを変える。他の列は動かさない
    /// ]
    /// 引数: [
    /// column: 列（0始まり）。範囲外は何もしない
    /// width: 希望する幅
    /// min: 下限
    /// max: 上限
    /// ]
    /// 戻り値: [
    /// f32: 実際に設定した幅
    /// ]
    /// ```
    pub fn set_width(&mut self, column: usize, width: f32, min: f32, max: f32) -> f32 {
        let clamped = Self::clamp_width(width, min, max);
        if let Some(slot) = self.widths.get_mut(column) {
            *slot = clamped;
        }
        clamped
    }

    /// ```text
    /// 責務: [
    /// fit_width: 列の中身の最大幅に合わせて、その列だけの幅を決める
    /// ]
    /// 引数: [
    /// column: 列（0始まり）
    /// content: 中身の最大の文字幅（pixel）
    /// padding: セルの余白（pixel）
    /// min: 下限
    /// max: 上限
    /// ]
    /// 戻り値: [
    /// f32: 実際に設定した幅
    /// ]
    /// ```
    pub fn fit_width(
        &mut self,
        column: usize,
        content: f32,
        padding: f32,
        min: f32,
        max: f32,
    ) -> f32 {
        self.set_width(column, content + padding, min, max)
    }

    /// ```text
    /// 責務: [
    /// is_wrapped: 列が折り返し表示かを返す
    /// ]
    /// 引数: [
    /// column: 列（0始まり）
    /// ]
    /// 戻り値: [
    /// bool: 表全体の指定か列の指定のどちらかが真なら真
    /// ]
    /// ```
    pub fn is_wrapped(&self, column: usize) -> bool {
        self.wrap_all || self.wrap_columns.get(column).copied().unwrap_or(false)
    }

    /// ```text
    /// 責務: [
    /// toggle_column: 1つの列の折り返しを切り替える
    /// ]
    /// 引数: [
    /// column: 列（0始まり）。範囲外は何もしない
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する
    /// ]
    /// ```
    pub fn toggle_column(&mut self, column: usize) {
        if let Some(slot) = self.wrap_columns.get_mut(column) {
            *slot = !*slot;
        }
    }

    /// ```text
    /// 責務: [
    /// any_wrapped: 折り返しの列が1つでもあるかを返す
    /// ]
    /// 引数: [
    /// column_count: 列数
    /// ]
    /// 戻り値: [
    /// bool: 1列でも折り返すなら真
    /// ]
    /// ```
    pub fn any_wrapped(&self, column_count: usize) -> bool {
        self.wrap_all
            || self
                .wrap_columns
                .iter()
                .take(column_count)
                .any(|wrap| *wrap)
    }

    /// ```text
    /// 責務: [
    /// row_height: 1行の高さを、折り返す列の最大行数から決める
    /// ]
    /// 処理: [
    /// 1: 折り返さない列は無視する（行を高くしない）
    /// 2: 折り返す列の行数の最大から高さを求める。1行ならROW_HEIGHT
    /// ]
    /// 引数: [
    /// column_count: 列数
    /// cell: 列からセルの文字列を返す関数
    /// ]
    /// 戻り値: [
    /// f32: 行の高さ（pixel）
    /// ]
    /// ```
    pub fn row_height<'a>(
        &self,
        column_count: usize,
        cell: impl Fn(usize) -> Option<&'a str>,
    ) -> f32 {
        let lines = (0..column_count)
            .filter(|column| self.is_wrapped(*column))
            .filter_map(|column| cell(column).map(|text| wrapped_lines(text, self.width(column))))
            .max()
            .unwrap_or(1);
        ROW_HEIGHT + (lines - 1) as f32 * LINE_HEIGHT
    }

    /// ```text
    /// 責務: [
    /// toggle_all: 表全体の折り返しを切り替える
    /// ]
    /// 戻り値: [
    /// (): 状態だけを更新する
    /// ]
    /// ```
    pub fn toggle_all(&mut self) {
        self.wrap_all = !self.wrap_all;
    }

    /// ```text
    /// 責務: [
    /// wrap_all: 表全体の折り返し指定を返す
    /// ]
    /// 戻り値: [
    /// bool: 表全体で折り返すなら真
    /// ]
    /// ```
    pub fn wrap_all(&self) -> bool {
        self.wrap_all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ```text
    /// 責務: [
    /// sample: 3列を整えた配置を作る
    /// ]
    /// 戻り値: [
    /// ColumnLayout: 3列の既定配置
    /// ]
    /// ```
    fn sample() -> ColumnLayout {
        let mut layout = ColumnLayout::default();
        layout.ensure(3);
        layout
    }

    #[test]
    fn defaults_match_fixed_cell_width() {
        let layout = sample();
        assert_eq!(layout.width(0), CELL_WIDTH);
        assert_eq!(layout.width(99), CELL_WIDTH);
        assert_eq!(layout.total(3), 3.0 * CELL_WIDTH);
        assert!(!layout.is_wrapped(0));
        assert!(!layout.wrap_all());
    }

    #[test]
    fn resize_changes_only_that_column_and_clamps() {
        let mut layout = sample();
        assert_eq!(layout.set_width(1, 200.0, 50.0, 800.0), 200.0);
        assert_eq!(layout.width(0), CELL_WIDTH);
        assert_eq!(layout.width(1), 200.0);
        assert_eq!(layout.width(2), CELL_WIDTH);
        assert_eq!(layout.set_width(1, 10.0, 50.0, 800.0), 50.0);
        assert_eq!(layout.set_width(1, 5000.0, 50.0, 800.0), 800.0);
        // 上限が下限より小さいときは下限を優先する
        assert_eq!(ColumnLayout::clamp_width(10.0, 90.0, 60.0), 90.0);
        // 範囲外の列は何も変えない
        layout.set_width(9, 300.0, 50.0, 800.0);
        assert_eq!(layout.total(3), 800.0 + 2.0 * CELL_WIDTH);
    }

    #[test]
    fn fit_uses_content_plus_padding_within_bounds() {
        let mut layout = sample();
        assert_eq!(layout.fit_width(2, 180.0, 16.0, 50.0, 800.0), 196.0);
        assert_eq!(layout.width(2), 196.0);
        assert_eq!(layout.fit_width(2, 1.0, 16.0, 70.0, 800.0), 70.0);
        assert_eq!(layout.fit_width(2, 5000.0, 16.0, 70.0, 800.0), 800.0);
        assert_eq!(layout.width(0), CELL_WIDTH);
    }

    #[test]
    fn offsets_and_column_lookup_follow_widths() {
        let mut layout = sample();
        layout.set_width(0, 200.0, 50.0, 800.0);
        assert_eq!(layout.offset(0), 0.0);
        assert_eq!(layout.offset(1), 200.0);
        assert_eq!(layout.column_at(199.0, 3), 0);
        assert_eq!(layout.column_at(200.0, 3), 1);
        assert_eq!(layout.column_at(10_000.0, 3), 3);
    }

    #[test]
    fn wrap_toggles_per_column_and_for_whole_table() {
        let mut layout = sample();
        layout.toggle_column(1);
        assert!(!layout.is_wrapped(0));
        assert!(layout.is_wrapped(1));
        layout.toggle_all();
        assert!(layout.is_wrapped(0));
        assert!(layout.wrap_all());
        layout.toggle_all();
        assert!(!layout.is_wrapped(0));
        assert!(layout.is_wrapped(1));
        layout.toggle_column(1);
        assert!(!layout.is_wrapped(1));
    }

    #[test]
    fn row_height_grows_only_for_wrapped_columns() {
        let mut layout = sample();
        let long = "あ".repeat(40);
        let cell = |column: usize| match column {
            0 => Some("a"),
            1 => Some(long.as_str()),
            _ => None,
        };
        // 折り返しなしは長い文字でも伸びない
        assert_eq!(layout.row_height(3, cell), ROW_HEIGHT);
        layout.toggle_column(0);
        assert_eq!(layout.row_height(3, cell), ROW_HEIGHT);
        layout.toggle_column(1);
        assert!(layout.row_height(3, cell) > ROW_HEIGHT);
        assert!(layout.any_wrapped(3));
        assert_eq!(wrapped_lines("a\nb", 120.0), 2);
    }

    #[test]
    fn visible_span_picks_rows_in_view() {
        let heights = [10.0, 10.0, 30.0, 10.0];
        let (first, last, top, bottom) = visible_span(&heights, 0.0, 15.0, 25.0);
        assert_eq!((first, last), (1, 3));
        assert_eq!(top, 10.0);
        assert_eq!(bottom, 10.0);
    }

    #[test]
    fn reset_restores_defaults() {
        let mut layout = sample();
        layout.set_width(0, 300.0, 50.0, 800.0);
        layout.toggle_all();
        layout.reset();
        layout.ensure(3);
        assert_eq!(layout.width(0), CELL_WIDTH);
        assert!(!layout.is_wrapped(0));
    }
}
