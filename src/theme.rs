use crate::state::{HandwritingStyle, PaperColor};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSColor, NSFont, NSFontAttributeName, NSFontDescriptorSystemDesignRounded, NSFontWeight,
    NSFontWeightBlack, NSFontWeightBold, NSFontWeightLight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSForegroundColorAttributeName, NSKernAttributeName,
    NSLineBreakMode, NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSShadow,
    NSShadowAttributeName, NSStringDrawing, NSTextAlignment,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSNumber, NSString};

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Rgba {
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_u8(r: u8, g: u8, b: u8, a: f64) -> Self {
        Self {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
            a,
        }
    }

    pub const fn with_alpha(self, a: f64) -> Self {
        Self { a, ..self }
    }

    pub fn to_ns_color(self) -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(self.r, self.g, self.b, self.a)
    }

    pub fn set_fill(self) {
        self.to_ns_color().setFill();
    }

    pub fn set_stroke(self) {
        self.to_ns_color().setStroke();
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct PaperTheme {
    // Adhesive sticky band at the top of the note
    pub adhesive_top: Rgba,
    pub adhesive_bottom: Rgba,
    pub adhesive_crease: Rgba,
    pub adhesive_highlight: Rgba,

    // Paper sheet gradient & texture
    pub paper_top: Rgba,
    pub paper_bottom: Rgba,
    pub paper_border: Rgba,
    pub rule_line: Rgba,
    pub grain_dark: Rgba,
    pub grain_light: Rgba,

    // Peeled bottom-right paper corner
    pub curl_light: Rgba,
    pub curl_shade: Rgba,
    pub curl_border: Rgba,
    pub curl_shadow: Rgba,

    // Translucent top tape accent (visible at rest)
    pub tape_fill: Rgba,
    pub tape_border: Rgba,

    // Writing ink & muted metadata
    pub ink_primary: Rgba,
    pub ink_secondary: Rgba,
    pub ink_placeholder: Rgba,
    pub selection_bg: Rgba,

    // Hover StandBy chrome capsules (always legible over any paper color)
    pub chrome_bg: Rgba,
    pub chrome_border: Rgba,
    pub chrome_text: Rgba,
    pub chrome_hover: Rgba,
    pub accent: Rgba,
    pub accent_dim: Rgba,
    pub danger_red: Rgba,

    pub night_mode: bool,
    pub is_ghost: bool,
    pub opacity: f64,
}

impl PaperTheme {
    pub fn resolve(night_mode: bool, color: PaperColor, opacity: f64) -> Self {
        let is_ghost = opacity < 0.35;

        if night_mode {
            let red = Rgba::new(1.0, 0.215, 0.176, 1.0);
            let body_a = opacity;
            let band_a = (opacity * 1.04).min(0.98);
            return Self {
                adhesive_top: Rgba::from_u8(52, 9, 9, band_a),
                adhesive_bottom: Rgba::from_u8(38, 6, 6, band_a),
                adhesive_crease: Rgba::new(0.0, 0.0, 0.0, 0.45 * opacity),
                adhesive_highlight: Rgba::new(1.0, 0.28, 0.22, 0.16 * opacity),

                paper_top: Rgba::from_u8(26, 5, 5, body_a),
                paper_bottom: Rgba::from_u8(15, 3, 3, body_a),
                paper_border: Rgba::new(1.0, 0.23, 0.19, if is_ghost { 0.38 } else { 0.24 }),
                rule_line: Rgba::new(1.0, 0.23, 0.19, 0.11 * opacity.max(0.45)),
                grain_dark: Rgba::new(0.0, 0.0, 0.0, 0.10 * opacity),
                grain_light: Rgba::new(1.0, 0.25, 0.20, 0.04 * opacity),

                curl_light: Rgba::from_u8(62, 12, 12, (opacity * 1.05).min(0.96)),
                curl_shade: Rgba::from_u8(32, 6, 6, (opacity * 1.05).min(0.96)),
                curl_border: Rgba::new(1.0, 0.25, 0.20, 0.28),
                curl_shadow: Rgba::new(0.0, 0.0, 0.0, 0.48 * opacity),

                tape_fill: Rgba::new(1.0, 0.24, 0.20, 0.14 * opacity),
                tape_border: Rgba::new(1.0, 0.28, 0.22, 0.22 * opacity),

                ink_primary: red,
                ink_secondary: Rgba::new(1.0, 0.215, 0.176, 0.68),
                ink_placeholder: Rgba::new(1.0, 0.215, 0.176, 0.40),
                selection_bg: Rgba::new(1.0, 0.215, 0.176, 0.28),

                chrome_bg: Rgba::new(0.04, 0.008, 0.008, 0.92),
                chrome_border: Rgba::new(1.0, 0.23, 0.19, 0.30),
                chrome_text: red,
                chrome_hover: Rgba::new(1.0, 0.23, 0.19, 0.22),
                accent: red,
                accent_dim: Rgba::new(1.0, 0.215, 0.176, 0.24),
                danger_red: red,

                night_mode: true,
                is_ghost,
                opacity,
            };
        }

        let (ar, ag, ab) = color.rgb();
        let accent = Rgba::new(ar, ag, ab, 1.0);
        let body_a = opacity;
        let band_a = (opacity * 1.03).min(0.99);
        let curl_a = (opacity * 1.04).min(0.99);

        // Curated physical stationery palettes anchored to StandBy Gold (#C69A34) as default
        let (
            adh_top,
            adh_bot,
            pap_top,
            pap_bot,
            curl_l,
            curl_s,
            ink_p,
            ink_s,
            rule_c,
            border_c,
        ) = match color {
            // 1. Default: Exact StandBy Gold (#C69A34) adhesive strip + warm golden sticky paper
            PaperColor::Gold => (
                Rgba::from_u8(198, 154, 52, band_a),
                Rgba::from_u8(184, 140, 40, band_a),
                Rgba::from_u8(239, 211, 130, body_a),
                Rgba::from_u8(226, 190, 96, body_a),
                Rgba::from_u8(250, 235, 184, curl_a),
                Rgba::from_u8(212, 173, 76, curl_a),
                Rgba::from_u8(35, 25, 6, 0.96),
                Rgba::from_u8(84, 60, 14, 0.72),
                Rgba::from_u8(116, 82, 14, 0.13 * opacity.max(0.45)),
                Rgba::from_u8(146, 108, 26, if is_ghost { 0.42 } else { 0.34 }),
            ),
            // 2. Crisp Ivory / Apple Off-White stationery pad
            PaperColor::White => (
                Rgba::from_u8(226, 223, 214, band_a),
                Rgba::from_u8(214, 210, 200, band_a),
                Rgba::from_u8(250, 248, 242, body_a),
                Rgba::from_u8(240, 237, 228, body_a),
                Rgba::from_u8(255, 255, 253, curl_a),
                Rgba::from_u8(221, 217, 207, curl_a),
                Rgba::from_u8(26, 26, 30, 0.96),
                Rgba::from_u8(88, 86, 94, 0.72),
                Rgba::from_u8(70, 82, 118, 0.10 * opacity.max(0.45)),
                Rgba::from_u8(152, 148, 138, if is_ghost { 0.40 } else { 0.30 }),
            ),
            // 3. Warm Amber / Tangerine sticky pad
            PaperColor::Orange => (
                Rgba::from_u8(236, 142, 12, band_a),
                Rgba::from_u8(220, 127, 6, band_a),
                Rgba::from_u8(255, 212, 140, body_a),
                Rgba::from_u8(249, 190, 99, body_a),
                Rgba::from_u8(255, 234, 196, curl_a),
                Rgba::from_u8(232, 166, 68, curl_a),
                Rgba::from_u8(44, 21, 4, 0.96),
                Rgba::from_u8(102, 54, 10, 0.72),
                Rgba::from_u8(128, 62, 8, 0.11 * opacity.max(0.45)),
                Rgba::from_u8(186, 108, 12, if is_ghost { 0.42 } else { 0.34 }),
            ),
            // 4. Sky / Ice Blue sticky pad
            PaperColor::IceBlue => (
                Rgba::from_u8(74, 184, 234, band_a),
                Rgba::from_u8(56, 168, 220, band_a),
                Rgba::from_u8(196, 237, 255, body_a),
                Rgba::from_u8(164, 222, 250, body_a),
                Rgba::from_u8(232, 248, 255, curl_a),
                Rgba::from_u8(135, 202, 235, curl_a),
                Rgba::from_u8(11, 32, 48, 0.96),
                Rgba::from_u8(34, 76, 104, 0.72),
                Rgba::from_u8(18, 78, 118, 0.11 * opacity.max(0.45)),
                Rgba::from_u8(48, 142, 188, if is_ghost { 0.42 } else { 0.32 }),
            ),
            // 5. Sage / Mint sticky pad
            PaperColor::Mint => (
                Rgba::from_u8(44, 188, 80, band_a),
                Rgba::from_u8(34, 168, 68, band_a),
                Rgba::from_u8(188, 244, 203, body_a),
                Rgba::from_u8(158, 230, 178, body_a),
                Rgba::from_u8(226, 252, 233, curl_a),
                Rgba::from_u8(128, 212, 152, curl_a),
                Rgba::from_u8(10, 36, 18, 0.96),
                Rgba::from_u8(30, 84, 48, 0.72),
                Rgba::from_u8(14, 86, 38, 0.11 * opacity.max(0.45)),
                Rgba::from_u8(38, 150, 68, if is_ghost { 0.42 } else { 0.32 }),
            ),
            // 6. Soft Lilac / Lavender sticky pad
            PaperColor::Lavender => (
                Rgba::from_u8(172, 78, 226, band_a),
                Rgba::from_u8(154, 62, 208, band_a),
                Rgba::from_u8(232, 206, 253, body_a),
                Rgba::from_u8(214, 179, 247, body_a),
                Rgba::from_u8(246, 234, 255, curl_a),
                Rgba::from_u8(190, 148, 232, curl_a),
                Rgba::from_u8(34, 13, 48, 0.96),
                Rgba::from_u8(78, 36, 108, 0.72),
                Rgba::from_u8(84, 28, 126, 0.11 * opacity.max(0.45)),
                Rgba::from_u8(138, 66, 188, if is_ghost { 0.42 } else { 0.32 }),
            ),
            // 7. Blush Rose / Coral sticky pad
            PaperColor::Crimson => (
                Rgba::from_u8(230, 68, 58, band_a),
                Rgba::from_u8(212, 54, 44, band_a),
                Rgba::from_u8(255, 202, 198, body_a),
                Rgba::from_u8(251, 172, 166, body_a),
                Rgba::from_u8(255, 230, 228, curl_a),
                Rgba::from_u8(234, 144, 137, curl_a),
                Rgba::from_u8(46, 11, 9, 0.96),
                Rgba::from_u8(105, 32, 28, 0.72),
                Rgba::from_u8(124, 24, 18, 0.11 * opacity.max(0.45)),
                Rgba::from_u8(186, 56, 48, if is_ghost { 0.42 } else { 0.32 }),
            ),
        };

        // Keep rich stationery ink legible in both solid and Ghost Read-Through modes
        let ink_primary = ink_p;
        let ink_secondary = ink_s;

        Self {
            adhesive_top: adh_top,
            adhesive_bottom: adh_bot,
            adhesive_crease: Rgba::new(0.18, 0.12, 0.02, 0.18 * opacity.max(0.35)),
            adhesive_highlight: Rgba::new(1.0, 1.0, 1.0, 0.32 * opacity),

            paper_top: pap_top,
            paper_bottom: pap_bot,
            paper_border: border_c,
            rule_line: rule_c,
            grain_dark: Rgba::new(0.20, 0.14, 0.04, 0.035 * opacity),
            grain_light: Rgba::new(1.0, 1.0, 1.0, 0.08 * opacity),

            curl_light: curl_l,
            curl_shade: curl_s,
            curl_border: border_c.with_alpha(0.36),
            curl_shadow: Rgba::new(0.12, 0.08, 0.02, 0.24 * opacity),

            tape_fill: Rgba::new(1.0, 0.99, 0.95, 0.34 * opacity),
            tape_border: Rgba::new(1.0, 1.0, 1.0, 0.42 * opacity),

            ink_primary,
            ink_secondary,
            ink_placeholder: ink_secondary.with_alpha(0.55),
            selection_bg: Rgba::new(ar, ag, ab, 0.30),

            chrome_bg: Rgba::new(0.06, 0.06, 0.07, 0.86),
            chrome_border: Rgba::new(1.0, 1.0, 1.0, 0.18),
            chrome_text: Rgba::new(0.97, 0.97, 0.98, 0.96),
            chrome_hover: Rgba::new(1.0, 1.0, 1.0, 0.16),
            accent,
            accent_dim: Rgba::new(ar, ag, ab, 0.28),
            danger_red: Rgba::new(1.0, 0.271, 0.227, 1.0),

            night_mode: false,
            is_ghost,
            opacity,
        }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum FontDesign {
    Default,
    Rounded,
    Tabular,
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum Weight {
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Black,
}

impl Weight {
    fn to_ns(self) -> NSFontWeight {
        unsafe {
            match self {
                Weight::Light => NSFontWeightLight,
                Weight::Regular => NSFontWeightRegular,
                Weight::Medium => NSFontWeightMedium,
                Weight::Semibold => NSFontWeightSemibold,
                Weight::Bold => NSFontWeightBold,
                Weight::Black => NSFontWeightBlack,
            }
        }
    }
}

pub fn apple_font(size: f64, weight: Weight, design: FontDesign) -> Retained<NSFont> {
    let w = weight.to_ns();
    match design {
        FontDesign::Tabular => NSFont::monospacedDigitSystemFontOfSize_weight(size, w),
        FontDesign::Default => NSFont::systemFontOfSize_weight(size, w),
        FontDesign::Rounded => {
            let base = NSFont::systemFontOfSize_weight(size, w);
            let desc = base.fontDescriptor();
            let design_key = unsafe { NSFontDescriptorSystemDesignRounded };
            if let Some(rounded_desc) = desc.fontDescriptorWithDesign(design_key) {
                if let Some(f) = NSFont::fontWithDescriptor_size(&rounded_desc, size) {
                    return f;
                }
            }
            base
        }
    }
}

/// Resolves a curated native macOS handwriting font via AppKit NSFont::fontWithName_size,
/// falling back cleanly to SF Pro Rounded if a font is unavailable.
pub fn handwriting_font(style: HandwritingStyle, base_size: f64) -> Retained<NSFont> {
    let pt = (base_size * style.optical_scale()).clamp(9.0, 36.0);
    let candidates: &[&str] = match style {
        HandwritingStyle::Noteworthy => &["Noteworthy-Light", "Noteworthy-Bold", "Noteworthy"],
        HandwritingStyle::BradleyHand => &["BradleyHandITCTT-Bold", "Bradley Hand"],
        HandwritingStyle::MarkerFelt => &["MarkerFelt-Thin", "MarkerFelt-Wide", "Marker Felt"],
        HandwritingStyle::Chalkboard => &["ChalkboardSE-Regular", "Chalkboard-Regular", "Chalkboard"],
        HandwritingStyle::SnellRoundhand => &["SnellRoundhand-Bold", "SnellRoundhand"],
        HandwritingStyle::Rounded => &[],
    };
    for name in candidates {
        let ns_name = NSString::from_str(name);
        if let Some(font) = NSFont::fontWithName_size(&ns_name, pt) {
            return font;
        }
    }
    apple_font(pt, Weight::Medium, FontDesign::Rounded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_handwriting_styles_resolve_on_macos() {
        for style in HandwritingStyle::ALL {
            let font = handwriting_font(style, 15.0);
            assert!(font.pointSize() >= 10.0);
            if style != HandwritingStyle::Rounded {
                let ps_name = font.fontName().to_string();
                assert!(
                    !ps_name.is_empty(),
                    "Expected valid macOS handwriting font for {:?}",
                    style
                );
            }
        }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub fn draw_text_ex(
    text: &str,
    rect: CGRect,
    font: &NSFont,
    color: Rgba,
    align: Align,
    kern: f64,
    truncate_tail: bool,
    glow: Option<(Rgba, f64)>,
) {
    draw_text_with_line_height(text, rect, font, color, align, kern, truncate_tail, None, glow);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_text_with_line_height(
    text: &str,
    rect: CGRect,
    font: &NSFont,
    color: Rgba,
    align: Align,
    kern: f64,
    truncate_tail: bool,
    line_height: Option<f64>,
    glow: Option<(Rgba, f64)>,
) {
    let ns_str = NSString::from_str(text);
    let ns_color = color.to_ns_color();
    let para = NSMutableParagraphStyle::new();
    para.setAlignment(match align {
        Align::Left => NSTextAlignment::Left,
        Align::Center => NSTextAlignment::Center,
        Align::Right => NSTextAlignment::Right,
    });
    if truncate_tail {
        para.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    } else {
        para.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    }
    if let Some(lh) = line_height {
        para.setMinimumLineHeight(lh);
        para.setMaximumLineHeight(lh);
    }

    let kern_num = NSNumber::new_f64(kern);

    unsafe {
        let mut keys: Vec<&NSString> = vec![
            NSFontAttributeName,
            NSForegroundColorAttributeName,
            NSParagraphStyleAttributeName,
            NSKernAttributeName,
        ];
        let font_obj: &AnyObject = &*(font as *const NSFont as *const AnyObject);
        let color_obj: &AnyObject = &*(&*ns_color as *const NSColor as *const AnyObject);
        let para_obj: &AnyObject = &*(&*para as *const NSMutableParagraphStyle as *const AnyObject);
        let kern_obj: &AnyObject = &*(&*kern_num as *const NSNumber as *const AnyObject);

        let mut vals: Vec<&AnyObject> = vec![font_obj, color_obj, para_obj, kern_obj];

        let shadow_holder;
        if let Some((glow_color, blur)) = glow {
            let sh = NSShadow::new();
            sh.setShadowColor(Some(&glow_color.to_ns_color()));
            sh.setShadowBlurRadius(blur);
            sh.setShadowOffset(CGSize::new(0.0, 0.0));
            shadow_holder = sh;
            keys.push(NSShadowAttributeName);
            let sh_obj: &AnyObject = &*(&*shadow_holder as *const NSShadow as *const AnyObject);
            vals.push(sh_obj);
        }

        let attrs: Retained<NSDictionary<NSString, AnyObject>> =
            NSDictionary::from_slices(&keys, &vals);
        ns_str.drawInRect_withAttributes(rect, Some(&attrs));
    }
}

pub fn draw_text_centered_at(
    text: &str,
    cx: f64,
    cy: f64,
    w: f64,
    font: &NSFont,
    color: Rgba,
    kern: f64,
    glow: Option<(Rgba, f64)>,
) {
    let asc = font.ascender();
    let desc = font.descender().abs();
    let cap = font.capHeight();
    let line_h = (asc + desc).max(font.pointSize() * 1.18);
    let cap_mid_from_top = asc - cap * 0.5;
    let y = cy - cap_mid_from_top;
    let rect = CGRect::new(CGPoint::new(cx - w * 0.5, y), CGSize::new(w, line_h * 1.15));
    draw_text_ex(text, rect, font, color, Align::Center, kern, true, glow);
}

pub fn draw_text_left_mid(
    text: &str,
    x: f64,
    cy: f64,
    w: f64,
    font: &NSFont,
    color: Rgba,
    kern: f64,
) {
    let asc = font.ascender();
    let desc = font.descender().abs();
    let cap = font.capHeight();
    let line_h = (asc + desc).max(font.pointSize() * 1.18);
    let cap_mid_from_top = asc - cap * 0.5;
    let y = cy - cap_mid_from_top - font.pointSize() * 0.08;
    let rect = CGRect::new(CGPoint::new(x, y), CGSize::new(w, line_h * 1.38));
    draw_text_ex(text, rect, font, color, Align::Left, kern, true, None);
}

pub fn draw_text_right_mid(
    text: &str,
    right_x: f64,
    cy: f64,
    w: f64,
    font: &NSFont,
    color: Rgba,
    kern: f64,
) {
    let asc = font.ascender();
    let desc = font.descender().abs();
    let cap = font.capHeight();
    let line_h = (asc + desc).max(font.pointSize() * 1.18);
    let cap_mid_from_top = asc - cap * 0.5;
    let y = cy - cap_mid_from_top - font.pointSize() * 0.08;
    let rect = CGRect::new(CGPoint::new(right_x - w, y), CGSize::new(w, line_h * 1.15));
    draw_text_ex(text, rect, font, color, Align::Right, kern, true, None);
}
