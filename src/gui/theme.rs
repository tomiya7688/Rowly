use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextStyle, Theme};

/// 余白の基本単位（px）。余白は 4、8、12、16 の倍数だけを使う。
pub const SPACE_1: f32 = 4.0;
/// 余白 8px。
pub const SPACE_2: f32 = 8.0;
/// 余白 12px。
#[allow(dead_code)]
pub const SPACE_3: f32 = 12.0;
/// 余白 16px。
pub const SPACE_4: f32 = 16.0;
/// 本文の文字サイズ（px）。
pub const FONT_BODY: f32 = 14.0;
/// 補助の文字サイズ（px）。
pub const FONT_CAPTION: f32 = 12.0;
/// 画面見出しの文字サイズ（px）。
pub const FONT_HEADING: f32 = 18.0;
/// 全ボタン共通の高さ（px）。
pub const BUTTON_HEIGHT: f32 = 28.0;
/// 角丸（px）。
pub const ROUNDING: f32 = 4.0;
/// 通常文字に求める最小コントラスト比（WCAG AA）。
#[cfg(test)]
pub const MIN_CONTRAST: f32 = 4.5;

// {
//   責務: [Palette: 明暗1組分の配色トークン（背景3段階・文字2段階・強調色1つ）を保持する]
//   フィールド: [work: 作業面, band: 上下の帯, emphasis: 選択・ホバーの強調面, header: 表ヘッダー背景, line: 表の区切り線, text: 通常の文字, subtext: 補助の文字, accent: 強調色]
// }
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub work: Color32,
    pub band: Color32,
    pub emphasis: Color32,
    pub header: Color32,
    pub line: Color32,
    pub text: Color32,
    pub subtext: Color32,
    pub accent: Color32,
}

/// 明るい画面の配色。
pub const LIGHT: Palette = Palette {
    work: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    band: Color32::from_rgb(0xF3, 0xF4, 0xF6),
    emphasis: Color32::from_rgb(0xDC, 0xE6, 0xF5),
    header: Color32::from_rgb(0xE4, 0xE7, 0xEC),
    line: Color32::from_rgb(0xD3, 0xD8, 0xDF),
    text: Color32::from_rgb(0x1F, 0x23, 0x28),
    subtext: Color32::from_rgb(0x57, 0x60, 0x6A),
    accent: Color32::from_rgb(0x0A, 0x5A, 0xB0),
};

/// 暗い画面の配色。
pub const DARK: Palette = Palette {
    work: Color32::from_rgb(0x1B, 0x1E, 0x23),
    band: Color32::from_rgb(0x26, 0x2A, 0x31),
    emphasis: Color32::from_rgb(0x36, 0x3D, 0x4A),
    header: Color32::from_rgb(0x2F, 0x34, 0x3D),
    line: Color32::from_rgb(0x3C, 0x42, 0x4D),
    text: Color32::from_rgb(0xE6, 0xE8, 0xEB),
    subtext: Color32::from_rgb(0xA9, 0xB0, 0xBA),
    accent: Color32::from_rgb(0x6C, 0xB0, 0xFF),
};

// {
//   責務: [palette_for: テーマ種別に対応する配色を返す]
//   引数: [theme: 明または暗]
//   戻り値: [&'static Palette: 配色トークン]
// }
pub fn palette_for(theme: Theme) -> &'static Palette {
    match theme {
        Theme::Light => &LIGHT,
        Theme::Dark => &DARK,
    }
}

// {
//   責務: [apply: 明暗両方のStyleへ配色・余白・文字サイズ・ボタン高さを設定する]
//   処理: [各テーマのVisuals、Spacing、TextStyleを上書きする]
//   引数: [ctx: egui描画文脈]
//   副作用: [ctxの両テーマのスタイルを書き換える]
// }
pub fn apply(ctx: &egui::Context) {
    for theme in [Theme::Light, Theme::Dark] {
        let palette = palette_for(theme);
        ctx.style_mut_of(theme, |style| apply_to_style(style, theme, palette));
    }
}

// {
//   責務: [apply_to_style: 1つのStyleへトークンを反映する]
//   引数: [style: 変更対象, theme: 明暗, palette: 配色]
// }
fn apply_to_style(style: &mut egui::Style, theme: Theme, palette: &Palette) {
    style.text_styles = [
        (
            TextStyle::Body,
            FontId::new(FONT_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(FONT_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(FONT_HEADING, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(FONT_CAPTION, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(FONT_BODY, FontFamily::Monospace),
        ),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(SPACE_2, SPACE_1);
    style.spacing.button_padding = egui::vec2(SPACE_2, SPACE_1);
    style.spacing.menu_margin = egui::Margin::same(SPACE_1 as i8);
    style.spacing.interact_size.y = BUTTON_HEIGHT;
    let visuals = &mut style.visuals;
    visuals.dark_mode = theme == Theme::Dark;
    visuals.override_text_color = Some(palette.text);
    visuals.panel_fill = palette.band;
    visuals.window_fill = palette.band;
    visuals.extreme_bg_color = palette.work;
    visuals.faint_bg_color = palette.header;
    visuals.hyperlink_color = palette.accent;
    visuals.selection.bg_fill = palette.emphasis;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);
    let rounding = egui::CornerRadius::same(ROUNDING as u8);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.band;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.emphasis);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    for (state, fill) in [
        (&mut widgets.inactive, palette.header),
        (&mut widgets.hovered, palette.emphasis),
        (&mut widgets.active, palette.emphasis),
        (&mut widgets.open, palette.emphasis),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, palette.emphasis);
        state.fg_stroke = Stroke::new(1.0_f32, palette.text);
        state.corner_radius = rounding;
    }
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.accent);
    widgets.active.bg_stroke = Stroke::new(2.0_f32, palette.accent);
    widgets.noninteractive.corner_radius = rounding;
}

// {
//   責務: [contrast_ratio: 2色のWCAG相対輝度によるコントラスト比を返す]
//   引数: [a, b: 比較する色]
//   戻り値: [f32: 1.0以上のコントラスト比]
// }
#[cfg(test)]
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

// {
//   責務: [luminance: sRGB色のWCAG相対輝度を計算する]
//   引数: [color: 対象色]
//   戻り値: [f32: 0.0から1.0の相対輝度]
// }
#[cfg(test)]
fn luminance(color: Color32) -> f32 {
    let lin = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(color.r()) + 0.7152 * lin(color.g()) + 0.0722 * lin(color.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    // {
    //   責務: [text_pairs_meet_wcag_aa: 文字と背景の全組が4.5:1以上であることを確かめる]
    // }
    #[test]
    fn text_pairs_meet_wcag_aa() {
        for (name, p) in [("light", &LIGHT), ("dark", &DARK)] {
            for bg in [p.work, p.band, p.emphasis, p.header] {
                for fg in [p.text, p.subtext] {
                    let ratio = contrast_ratio(fg, bg);
                    assert!(ratio >= MIN_CONTRAST, "{name}: {fg:?} on {bg:?} = {ratio}");
                }
            }
            let ratio = contrast_ratio(p.accent, p.work);
            assert!(ratio >= MIN_CONTRAST, "{name}: accent on work = {ratio}");
            let ratio = contrast_ratio(p.accent, p.band);
            assert!(ratio >= MIN_CONTRAST, "{name}: accent on band = {ratio}");
        }
    }

    // {
    //   責務: [spacing_tokens_are_multiples_of_four: 余白トークンが4の倍数であることを確かめる]
    // }
    #[test]
    fn spacing_tokens_are_multiples_of_four() {
        for v in [SPACE_1, SPACE_2, SPACE_3, SPACE_4, BUTTON_HEIGHT] {
            assert_eq!(v % 4.0, 0.0);
        }
    }
}
