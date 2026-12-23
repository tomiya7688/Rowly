use eframe::egui::{self, Align2, Color32, FontId, Response, Sense, Stroke, Vec2};

use super::theme::{self, Palette};

/// セル内の文字の左右の余白（px）
const TEXT_INSET: f32 = theme::SPACE_1 + 2.0;

// {
//   責務: [CellStyle: 表の1マスの見た目（背景・太字・折り返し・文字色）を束ねる]
//   フィールド: [fill: 背景色, bold: 太字にするか, wrap: 折り返すか, color: 文字色, size: 文字サイズ]
// }
#[derive(Clone, Copy, Debug)]
pub struct CellStyle {
    pub fill: Color32,
    pub bold: bool,
    pub wrap: bool,
    pub color: Color32,
    pub size: f32,
}

// {
//   責務: [palette_of: 現在の明暗に対応する配色トークンを返す]
//   引数: [ui: 描画先]
//   戻り値: [&'static Palette: 配色]
// }
pub fn palette_of(ui: &egui::Ui) -> &'static Palette {
    theme::palette_for(ui.ctx().theme())
}

// {
//   責務: [flat_cell: 枠なしの1マスを描き、右と下に細い区切り線を引く]
//   処理: [指定サイズを確保し、背景・文字・区切り線を順に描く。値は変更しない]
//   引数: [ui: 描画先, size: マスの大きさ, text: 表示する文字, style: 見た目]
//   戻り値: [Response: クリック・ダブルクリックを受けた応答]
// }
pub fn flat_cell(ui: &mut egui::Ui, size: Vec2, text: &str, style: CellStyle) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let palette = palette_of(ui);
    let fill = if response.hovered() && style.fill == palette.work {
        palette.band
    } else {
        style.fill
    };
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, fill);
    let font = FontId::proportional(style.size);
    // 太字用のフォントは同梱していないため、0.6pxずらして2回描いて太く見せる
    let passes: &[f32] = if style.bold { &[0.0, 0.6] } else { &[0.0] };
    for dx in passes {
        let shift = Vec2::new(*dx, 0.0);
        if style.wrap {
            let galley = painter.layout(
                text.to_owned(),
                font.clone(),
                style.color,
                (size.x - TEXT_INSET * 2.0).max(1.0),
            );
            painter.galley(
                rect.min + Vec2::new(TEXT_INSET, theme::SPACE_1 / 2.0) + shift,
                galley,
                style.color,
            );
        } else {
            painter.text(
                rect.left_center() + Vec2::new(TEXT_INSET, 0.0) + shift,
                Align2::LEFT_CENTER,
                text,
                font.clone(),
                style.color,
            );
        }
    }
    let line = Stroke::new(1.0_f32, palette.line);
    ui.painter()
        .line_segment([rect.right_top(), rect.right_bottom()], line);
    ui.painter()
        .line_segment([rect.left_bottom(), rect.right_bottom()], line);
    response
}

// {
//   責務: [text_width: 指定サイズの文字列の描画幅を返す]
//   引数: [ui: 描画先, text: 文字列, size: 文字サイズ]
//   戻り値: [f32: 幅（px）]
// }
pub fn text_width(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::WHITE)
        .size()
        .x
}
