use crate::db::format_note_timestamp;
use crate::icons::*;
use crate::state::*;
use crate::theme::*;
use objc2_app_kit::NSGraphicsContext;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

/// Shared geometry for the embedded NSTextView scroll frame so CoreGraphics ruled paper lines
/// and the native AppKit editor align to the exact sub-pixel across every SizePreset & font size.
pub struct NoteLayout {
    pub scale: f64,
    pub band_h: f64,
    pub pad_x: f64,
    pub text_x: f64,
    pub text_y: f64,
    pub text_w: f64,
    pub text_h: f64,
    pub font_size: f64,
    pub line_height: f64,
    pub curl: f64,
}

pub fn note_layout(
    width: f64,
    height: f64,
    preset: SizePreset,
    user_font_size: f64,
    style: HandwritingStyle,
) -> NoteLayout {
    let scale = (width / 268.0).clamp(0.84, 1.24);
    let band_h = 33.0 * scale;
    let pad_x = 14.0 * scale;
    let text_y = band_h + 9.0 * scale;
    let bottom_margin = 26.0 * scale;
    let font_size = user_font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
    let line_height = (font_size * style.line_height_ratio()).round().max(16.0);
    let curl = preset.peel_curl();
    NoteLayout {
        scale,
        band_h,
        pad_x,
        text_x: pad_x,
        text_y,
        text_w: (width - pad_x * 2.0).max(80.0),
        text_h: (height - text_y - bottom_margin).max(60.0),
        font_size,
        line_height,
        curl,
    }
}

pub fn render_sticky(state: &mut AppState, width: f64, height: f64) {
    state.hit_targets.clear();

    let paper_color = state.active_paper_color();
    let theme = PaperTheme::resolve(state.config.night_mode, paper_color, state.config.opacity);

    if state.config.size_preset.is_pill() {
        render_mini_pill(state, &theme, width, height);
        return;
    }

    let layout = note_layout(
        width,
        height,
        state.config.size_preset,
        state.config.font_size,
        state.config.handwriting,
    );
    let corner_r = state.config.size_preset.corner_radius();

    // 1. Physical paper sticky-note sheet (adhesive top strip, paper grain, ruled lines, peel silhouette)
    render_paper_surface(
        state,
        &theme,
        width,
        height,
        corner_r,
        &layout,
        state.config.view_mode == ViewMode::Note,
    );

    // 2. Active view content
    match state.config.view_mode {
        ViewMode::Note => render_note_view(state, &theme, width, height, &layout),
        ViewMode::Stack => render_stack_view(state, &theme, width, height, &layout),
    }

    // 3. Peeled bottom-right paper corner flap (clickable to flip to next/prev note!)
    draw_peeled_corner_flap(
        0.0,
        0.0,
        width,
        height,
        layout.curl,
        theme.curl_light,
        theme.curl_shade,
        theme.curl_border,
        theme.curl_shadow,
    );

    let peel_rect = Rect::new(
        width - layout.curl - 4.0,
        height - layout.curl - 4.0,
        layout.curl + 4.0,
        layout.curl + 4.0,
    );
    state.hit_targets.push(HitTarget {
        rect: peel_rect,
        action: Action::NextNote,
        secondary_action: Some(Action::PrevNote),
    });

    // 4. Hover-only minimalist StandBy chrome capsules (fade completely away at rest!)
    if state.hover_alpha > 0.01 {
        render_hover_chrome(state, &theme, width, height, layout.scale, state.hover_alpha);
    }
}

// ============================================================================
// PAPER STICKY-NOTE SURFACE (Adhesive Strip + Paper Grain + Ruled Lines)
// ============================================================================

fn render_paper_surface(
    state: &AppState,
    theme: &PaperTheme,
    width: f64,
    height: f64,
    corner_r: f64,
    layout: &NoteLayout,
    draw_rules: bool,
) {
    let silhouette = sticky_note_silhouette(0.0, 0.0, width, height, corner_r, layout.curl);

    if let Some(ctx) = NSGraphicsContext::currentContext() {
        ctx.saveGraphicsState();
        silhouette.addClip();

        // A. Base warm paper vertical lighting gradient
        fill_path_gradient(&silhouette, theme.paper_top, theme.paper_bottom, 90.0);

        // B. Subtle organic tactile paper fiber tooth
        draw_paper_grain(width, height, layout.band_h, theme);

        // C. Faint stationery ruled lines dynamically aligned to the active text size!
        if draw_rules && !theme.is_ghost {
            let mut ry = layout.text_y + layout.line_height - 2.0 * layout.scale;
            let max_y = height - 20.0 * layout.scale;
            while ry < max_y {
                let right_end = if ry > height - layout.curl - 8.0 {
                    width - layout.curl - 8.0 * layout.scale
                } else {
                    width - layout.pad_x
                };
                draw_line(
                    layout.pad_x,
                    ry,
                    right_end.max(layout.pad_x + 20.0),
                    ry,
                    0.65,
                    theme.rule_line,
                );
                ry += layout.line_height;
            }
        }

        // D. Top adhesive sticky band (darker satin glue strip where the sticky note adheres)
        let band_rect = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width, layout.band_h));
        let band_path = objc2_app_kit::NSBezierPath::bezierPathWithRect(band_rect);
        fill_path_gradient(&band_path, theme.adhesive_top, theme.adhesive_bottom, 90.0);

        draw_line(
            0.0,
            0.75,
            width,
            0.75,
            1.1,
            theme.adhesive_highlight.with_alpha(theme.adhesive_highlight.a * 0.75),
        );

        draw_line(
            0.0,
            layout.band_h,
            width,
            layout.band_h,
            0.9,
            theme.adhesive_crease,
        );
        let seam_shadow = CGRect::new(
            CGPoint::new(0.0, layout.band_h + 0.5),
            CGSize::new(width, 4.5 * layout.scale),
        );
        let seam_path = objc2_app_kit::NSBezierPath::bezierPathWithRect(seam_shadow);
        fill_path_gradient(
            &seam_path,
            theme.adhesive_crease.with_alpha(theme.adhesive_crease.a * 0.55),
            theme.adhesive_crease.with_alpha(0.0),
            90.0,
        );
        draw_line(
            0.0,
            layout.band_h + 1.0,
            width,
            layout.band_h + 1.0,
            0.6,
            theme.adhesive_highlight.with_alpha(theme.adhesive_highlight.a * 0.55),
        );

        // E. Translucent frosted sticky-tape tab at top center (visible at rest, fades on hover!)
        let rest_alpha = (1.0 - state.hover_alpha * 1.35).clamp(0.0, 1.0);
        if rest_alpha > 0.04 {
            let tape_w = 50.0 * layout.scale;
            let tape_h = 10.0 * layout.scale;
            let tape_x = (width - tape_w) * 0.5;
            fill_rounded_rect(
                tape_x,
                -3.0,
                tape_w,
                tape_h + 3.0,
                3.0 * layout.scale,
                theme.tape_fill.with_alpha(theme.tape_fill.a * rest_alpha),
            );
            draw_line(
                tape_x + 2.0,
                tape_h - 0.5,
                tape_x + tape_w - 2.0,
                tape_h - 0.5,
                0.7,
                theme.tape_border.with_alpha(theme.tape_border.a * rest_alpha),
            );
        }

        ctx.restoreGraphicsState();
    }

    // F. Crisp paper cut edge hairline (accent-tinted when Click-Through Ghost is active)
    let edge_col = if state.click_through {
        theme.accent.with_alpha(0.75)
    } else {
        theme.paper_border
    };
    silhouette.setLineWidth(if state.click_through { 1.3 } else { 0.85 });
    edge_col.set_stroke();
    silhouette.stroke();
}

fn draw_paper_grain(width: f64, height: f64, start_y: f64, theme: &PaperTheme) {
    if theme.is_ghost {
        return;
    }
    let mut seed: u32 = 0x5A17_C9E3;
    let mut next_u32 = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed
    };

    for i in 0..56 {
        let fx = (next_u32() % 1000) as f64 / 1000.0 * width;
        let fy = start_y + (next_u32() % 1000) as f64 / 1000.0 * (height - start_y);
        let len = 4.0 + (next_u32() % 12) as f64;
        let dy = ((next_u32() % 5) as f64 - 2.0) * 0.25;
        let col = if i % 2 == 0 {
            theme.grain_dark
        } else {
            theme.grain_light
        };
        draw_line(fx, fy, fx + len, fy + dy, 0.7, col);
    }
}

// ============================================================================
// VIEW 1: ACTIVE STICKY NOTE VIEW
// ============================================================================

fn render_note_view(
    state: &mut AppState,
    theme: &PaperTheme,
    width: f64,
    height: f64,
    layout: &NoteLayout,
) {
    let scale = layout.scale;
    let note = state.active_note().clone();
    let note_count = state.notes.len();
    let note_idx = state.active_note_index() + 1;

    // Subtle resting metadata inside the top adhesive strip (fades cleanly when hover capsules appear)
    let rest_alpha = (1.0 - state.hover_alpha * 1.4).clamp(0.0, 1.0);
    if rest_alpha > 0.04 {
        let meta_font = apple_font(9.6 * scale, Weight::Semibold, FontDesign::Rounded);
        let header_ink = if theme.night_mode {
            theme.ink_secondary.with_alpha(0.75 * rest_alpha)
        } else if theme.is_ghost {
            theme.ink_primary.with_alpha(0.74 * rest_alpha)
        } else {
            theme.ink_primary.with_alpha(0.56 * rest_alpha)
        };
        let left_tag = if note_count > 1 {
            format!("Sticky · {note_idx}/{note_count}")
        } else {
            "Sticky".to_string()
        };
        draw_text_left_mid(
            &left_tag,
            layout.pad_x,
            layout.band_h * 0.5,
            width * 0.42,
            &meta_font,
            header_ink,
            0.1,
        );

        let ts = format_note_timestamp(note.updated_at);
        if !ts.is_empty() {
            let ts_font = apple_font(9.2 * scale, Weight::Medium, FontDesign::Tabular);
            draw_text_right_mid(
                &ts,
                width - layout.pad_x,
                layout.band_h * 0.5,
                68.0 * scale,
                &ts_font,
                header_ink,
                0.1,
            );
        }
    }

    // Main paper writing hit-target (clicking anywhere on paper body focuses NSTextView)
    let body_rect = Rect::new(
        layout.text_x - 4.0,
        layout.text_y - 4.0,
        layout.text_w + 8.0,
        layout.text_h + 4.0,
    );
    state.hit_targets.push(HitTarget {
        rect: body_rect,
        action: Action::FocusEditor,
        secondary_action: None,
    });

    // Empty-note invitation placeholder or offline preview text rendered in active handwriting
    let hw_font = handwriting_font(state.config.handwriting, layout.font_size);
    if note.content.is_empty() && !state.editing {
        let ph_rect = CGRect::new(
            CGPoint::new(layout.text_x + 4.0, layout.text_y + 1.0),
            CGSize::new(layout.text_w - 8.0, layout.line_height * 2.5),
        );
        draw_text_with_line_height(
            "Write or press ⌘V to paste...",
            ph_rect,
            &hw_font,
            theme.ink_placeholder,
            Align::Left,
            0.0,
            false,
            Some(layout.line_height),
            None,
        );
    } else if state.render_text_in_canvas {
        let text_rect = CGRect::new(
            CGPoint::new(layout.text_x + 4.0, layout.text_y),
            CGSize::new(layout.text_w - 8.0, layout.text_h),
        );
        draw_text_with_line_height(
            &note.content,
            text_rect,
            &hw_font,
            theme.ink_primary,
            Align::Left,
            0.0,
            false,
            Some(layout.line_height),
            None,
        );
    }

    // Bottom hover-revealed quick controls: [Copy] [A- | 15 | A+] [Sound 🔊]
    let copy_alpha = if state.copy_flash_secs > 0.0 {
        (state.copy_flash_secs * 2.0).clamp(0.0, 1.0)
    } else {
        state.hover_alpha
    };
    if copy_alpha > 0.04 {
        let pill_h = 18.0 * scale;
        let py = height - pill_h - 6.0 * scale;
        let mut bx = layout.pad_x;

        // 1. Copy pill
        let is_copied = state.copy_flash_secs > 0.0;
        let copy_w = if is_copied { 54.0 * scale } else { 44.0 * scale };
        let copy_rect = Rect::new(bx, py, copy_w, pill_h);
        let hovered = copy_rect.contains(state.cursor_x, state.cursor_y);

        fill_rounded_rect(
            bx,
            py,
            copy_w,
            pill_h,
            pill_h * 0.5,
            theme
                .chrome_bg
                .with_alpha((if hovered || is_copied { 0.88 } else { 0.78 }) * copy_alpha),
        );
        stroke_rounded_rect(
            bx,
            py,
            copy_w,
            pill_h,
            pill_h * 0.5,
            0.7,
            theme.chrome_border.with_alpha(0.28 * copy_alpha),
        );

        let f = apple_font(8.9 * scale, Weight::Semibold, FontDesign::Default);
        if is_copied {
            draw_text_centered_at(
                "Copied",
                bx + copy_w * 0.5,
                py + pill_h * 0.5,
                copy_w,
                &f,
                theme.accent.with_alpha(copy_alpha),
                0.1,
                None,
            );
        } else {
            draw_copy_icon(
                bx + 10.0 * scale,
                py + pill_h * 0.5,
                8.5 * scale,
                theme.chrome_text.with_alpha(0.88 * copy_alpha),
            );
            draw_text_left_mid(
                "Copy",
                bx + 17.5 * scale,
                py + pill_h * 0.5,
                copy_w - 18.0 * scale,
                &f,
                theme.chrome_text.with_alpha(0.90 * copy_alpha),
                0.05,
            );
        }
        state.hit_targets.push(HitTarget {
            rect: copy_rect,
            action: Action::CopyActiveNote,
            secondary_action: None,
        });
        bx += copy_w + 5.0 * scale;

        // 2. Text size stepper pill [A- | 15 | A+] (click center number to reset)
        if state.hover_alpha > 0.04 {
            let ha = state.hover_alpha;
            let seg_btn_w = 22.0 * scale;
            let mid_w = 24.0 * scale;
            let size_w = seg_btn_w * 2.0 + mid_w;

            fill_rounded_rect(
                bx,
                py,
                size_w,
                pill_h,
                pill_h * 0.5,
                theme.chrome_bg.with_alpha(0.80 * ha),
            );
            stroke_rounded_rect(
                bx,
                py,
                size_w,
                pill_h,
                pill_h * 0.5,
                0.7,
                theme.chrome_border.with_alpha(0.28 * ha),
            );

            // A- button
            let dec_rect = Rect::new(bx, py, seg_btn_w, pill_h);
            if dec_rect.contains(state.cursor_x, state.cursor_y) {
                fill_rounded_rect(
                    bx + 1.5,
                    py + 1.5,
                    seg_btn_w - 2.0,
                    pill_h - 3.0,
                    (pill_h - 3.0) * 0.5,
                    theme.chrome_hover.with_alpha(0.32 * ha),
                );
            }
            draw_text_centered_at(
                "A−",
                bx + seg_btn_w * 0.5,
                py + pill_h * 0.5,
                seg_btn_w,
                &f,
                theme.chrome_text.with_alpha(0.90 * ha),
                0.0,
                None,
            );
            state.hit_targets.push(HitTarget {
                rect: dec_rect,
                action: Action::DecreaseFontSize,
                secondary_action: Some(Action::ResetFontSize),
            });

            // Center pt readout (click to reset to 15pt)
            let mid_rect = Rect::new(bx + seg_btn_w, py, mid_w, pill_h);
            let num_font = apple_font(8.8 * scale, Weight::Bold, FontDesign::Tabular);
            draw_text_centered_at(
                &format!("{}", state.config.font_size.round() as i32),
                bx + seg_btn_w + mid_w * 0.5,
                py + pill_h * 0.5,
                mid_w,
                &num_font,
                theme.accent.with_alpha(ha),
                0.0,
                None,
            );
            state.hit_targets.push(HitTarget {
                rect: mid_rect,
                action: Action::ResetFontSize,
                secondary_action: None,
            });

            // A+ button
            let inc_x = bx + seg_btn_w + mid_w;
            let inc_rect = Rect::new(inc_x, py, seg_btn_w, pill_h);
            if inc_rect.contains(state.cursor_x, state.cursor_y) {
                fill_rounded_rect(
                    inc_x + 0.5,
                    py + 1.5,
                    seg_btn_w - 2.0,
                    pill_h - 3.0,
                    (pill_h - 3.0) * 0.5,
                    theme.chrome_hover.with_alpha(0.32 * ha),
                );
            }
            draw_text_centered_at(
                "A+",
                inc_x + seg_btn_w * 0.5,
                py + pill_h * 0.5,
                seg_btn_w,
                &f,
                theme.chrome_text.with_alpha(0.90 * ha),
                0.0,
                None,
            );
            state.hit_targets.push(HitTarget {
                rect: inc_rect,
                action: Action::IncreaseFontSize,
                secondary_action: Some(Action::ResetFontSize),
            });
            bx += size_w + 5.0 * scale;

            // 3. Checklist toggle circle (adds/removes ☐ checkboxes on active/selected lines)
            let chk_rect = Rect::new(bx, py, pill_h, pill_h);
            let chk_hov = chk_rect.contains(state.cursor_x, state.cursor_y);
            fill_circle(
                bx + pill_h * 0.5,
                py + pill_h * 0.5,
                pill_h * 0.5,
                theme.chrome_bg.with_alpha((if chk_hov { 0.90 } else { 0.78 }) * ha),
            );
            stroke_circle(
                bx + pill_h * 0.5,
                py + pill_h * 0.5,
                pill_h * 0.5,
                0.7,
                theme.chrome_border.with_alpha(0.28 * ha),
            );
            draw_checkbox_icon(
                bx + pill_h * 0.5,
                py + pill_h * 0.5,
                8.8 * scale,
                theme.accent.with_alpha(ha),
            );
            state.hit_targets.push(HitTarget {
                rect: chk_rect,
                action: Action::ToggleChecklist,
                secondary_action: None,
            });
            bx += pill_h + 5.0 * scale;

            // 4. Compact Apple Sound toggle circle
            let snd_rect = Rect::new(bx, py, pill_h, pill_h);
            let snd_hov = snd_rect.contains(state.cursor_x, state.cursor_y);
            fill_circle(
                bx + pill_h * 0.5,
                py + pill_h * 0.5,
                pill_h * 0.5,
                theme.chrome_bg.with_alpha((if snd_hov { 0.90 } else { 0.78 }) * ha),
            );
            stroke_circle(
                bx + pill_h * 0.5,
                py + pill_h * 0.5,
                pill_h * 0.5,
                0.7,
                theme.chrome_border.with_alpha(0.28 * ha),
            );
            draw_sound_icon(
                bx + pill_h * 0.5,
                py + pill_h * 0.5,
                8.5 * scale,
                theme.chrome_text.with_alpha(
                    (if state.config.sound_enabled { 0.88 } else { 0.42 }) * ha,
                ),
                state.config.sound_enabled,
            );
            state.hit_targets.push(HitTarget {
                rect: snd_rect,
                action: Action::ToggleSound,
                secondary_action: None,
            });
        }
    }
}

// ============================================================================
// VIEW 2: STICKY NOTES STACK (Miniature Color-Coded Square Paper Notes Grid)
// ============================================================================

fn render_stack_view(
    state: &mut AppState,
    theme: &PaperTheme,
    width: f64,
    height: f64,
    layout: &NoteLayout,
) {
    let scale = layout.scale;
    let pad_x = 12.0 * scale;
    let top_y = layout.band_h + 9.0 * scale;
    let bottom_pad = 16.0 * scale;
    let gap = 8.0 * scale;
    let cols = 2usize;
    let card_w = (width - pad_x * 2.0 - gap) / cols as f64;
    let card_h = 84.0 * scale;
    let max_y = height - bottom_pad;

    let rest_alpha = (1.0 - state.hover_alpha * 1.4).clamp(0.0, 1.0);
    if rest_alpha > 0.04 {
        let meta_font = apple_font(9.8 * scale, Weight::Bold, FontDesign::Rounded);
        draw_text_left_mid(
            &format!("Stack · {}", state.notes.len()),
            pad_x,
            layout.band_h * 0.5,
            width * 0.6,
            &meta_font,
            theme.ink_primary.with_alpha(0.62 * rest_alpha),
            0.1,
        );
    }

    let notes_snapshot = state.notes.clone();
    let start_idx = state.stack_scroll * cols;

    let title_font = handwriting_font(state.config.handwriting, 11.8 * scale);
    let sub_font = handwriting_font(state.config.handwriting, 10.4 * scale);
    let ts_font = apple_font(8.5 * scale, Weight::Medium, FontDesign::Tabular);

    let mut y = top_y;
    for chunk in notes_snapshot.iter().skip(start_idx).collect::<Vec<_>>().chunks(cols) {
        if y + card_h > max_y + 2.0 {
            let more_font = apple_font(9.5 * scale, Weight::Bold, FontDesign::Tabular);
            draw_text_centered_at(
                "···",
                width * 0.5,
                height - 9.0 * scale,
                36.0,
                &more_font,
                theme.ink_secondary,
                1.2,
                None,
            );
            break;
        }

        for (col_i, note) in chunk.iter().enumerate() {
            let cx = pad_x + (col_i as f64) * (card_w + gap);
            let card_rect = Rect::new(cx, y, card_w, card_h);
            let hovered = card_rect.contains(state.cursor_x, state.cursor_y);
            let is_active = note.id == state.active_note_id;

            let card_color = PaperColor::from_str(&note.color);
            let card_theme = PaperTheme::resolve(
                state.config.night_mode,
                card_color,
                if state.config.opacity < 0.35 {
                    0.34
                } else {
                    0.96
                },
            );

            let card_r = 7.0 * scale;
            let mini_curl = 12.0 * scale;
            let card_path = sticky_note_silhouette(cx, y, card_w, card_h, card_r, mini_curl);

            if let Some(ctx) = NSGraphicsContext::currentContext() {
                ctx.saveGraphicsState();
                card_path.addClip();

                fill_path_gradient(&card_path, card_theme.paper_top, card_theme.paper_bottom, 90.0);

                let mini_band_h = 12.0 * scale;
                let mb = CGRect::new(CGPoint::new(cx, y), CGSize::new(card_w, mini_band_h));
                let mb_path = objc2_app_kit::NSBezierPath::bezierPathWithRect(mb);
                fill_path_gradient(
                    &mb_path,
                    card_theme.adhesive_top,
                    card_theme.adhesive_bottom,
                    90.0,
                );

                ctx.restoreGraphicsState();
            }

            card_path.setLineWidth(if is_active { 1.6 } else if hovered { 1.2 } else { 0.75 });
            if is_active {
                card_theme.ink_primary.with_alpha(0.65).set_stroke();
            } else {
                card_theme.paper_border.set_stroke();
            }
            card_path.stroke();

            draw_peeled_corner_flap(
                cx,
                y,
                card_w,
                card_h,
                mini_curl,
                card_theme.curl_light,
                card_theme.curl_shade,
                card_theme.curl_border,
                card_theme.curl_shadow,
            );

            let text_pad = 7.5 * scale;
            let del_reserve = if hovered { 16.0 * scale } else { 4.0 * scale };
            draw_text_left_mid(
                note.first_line(),
                cx + text_pad,
                y + 27.0 * scale,
                card_w - text_pad * 2.0 - del_reserve,
                &title_font,
                card_theme.ink_primary,
                0.0,
            );

            if let Some(second) = note.second_line() {
                draw_text_left_mid(
                    second,
                    cx + text_pad,
                    y + 47.0 * scale,
                    card_w - text_pad * 2.0 - 8.0 * scale,
                    &sub_font,
                    card_theme.ink_secondary,
                    0.0,
                );
            }

            let ts = format_note_timestamp(note.updated_at);
            draw_text_left_mid(
                &ts,
                cx + text_pad,
                y + card_h - 10.5 * scale,
                60.0 * scale,
                &ts_font,
                card_theme.ink_secondary.with_alpha(0.70),
                0.1,
            );

            state.hit_targets.push(HitTarget {
                rect: card_rect,
                action: Action::SelectNote(note.id),
                secondary_action: None,
            });

            if hovered {
                let del_cx = cx + card_w - 10.0 * scale;
                let del_cy = y + 25.0 * scale;
                let del_rect = Rect::new(
                    del_cx - 8.5 * scale,
                    del_cy - 8.5 * scale,
                    17.0 * scale,
                    17.0 * scale,
                );
                let del_hov = del_rect.contains(state.cursor_x, state.cursor_y);
                draw_close_icon(
                    del_cx,
                    del_cy,
                    6.8 * scale,
                    if del_hov {
                        theme.danger_red
                    } else {
                        card_theme.ink_secondary
                    },
                );
                state.hit_targets.push(HitTarget {
                    rect: del_rect,
                    action: Action::DeleteNote(note.id),
                    secondary_action: None,
                });
            }
        }

        y += card_h + gap;
    }
}

// ============================================================================
// MINI PILL MODE (Compact 260 x 44 floating sticky strip capsule)
// ============================================================================

fn render_mini_pill(state: &mut AppState, theme: &PaperTheme, width: f64, height: f64) {
    let r = height * 0.5;
    let cy = height * 0.5;

    let rect = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width, height));
    let pill_path = objc2_app_kit::NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, r, r);

    if let Some(ctx) = NSGraphicsContext::currentContext() {
        ctx.saveGraphicsState();
        pill_path.addClip();

        fill_path_gradient(&pill_path, theme.paper_top, theme.paper_bottom, 90.0);

        let tab_rect = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(32.0, height));
        let tab_path = objc2_app_kit::NSBezierPath::bezierPathWithRect(tab_rect);
        fill_path_gradient(&tab_path, theme.adhesive_top, theme.adhesive_bottom, 90.0);
        draw_line(32.0, 0.0, 32.0, height, 0.85, theme.adhesive_crease);

        ctx.restoreGraphicsState();
    }

    let edge_col = if state.click_through {
        theme.accent.with_alpha(0.75)
    } else {
        theme.paper_border
    };
    stroke_rounded_rect(
        0.5,
        0.5,
        width - 1.0,
        height - 1.0,
        r - 0.5,
        if state.click_through { 1.2 } else { 0.85 },
        edge_col,
    );

    // 1. Left color-cycle dot inside the adhesive tab
    let dot_cx = 17.0;
    let dot_rect = Rect::new(dot_cx - 10.5, cy - 10.5, 21.0, 21.0);
    if dot_rect.contains(state.cursor_x, state.cursor_y) {
        fill_circle(dot_cx, cy, 9.5, theme.chrome_bg.with_alpha(0.28));
    }
    fill_circle(dot_cx, cy, 4.8, theme.accent);
    stroke_circle(dot_cx, cy, 6.4, 0.95, theme.ink_primary.with_alpha(0.45));
    state.hit_targets.push(HitTarget {
        rect: dot_rect,
        action: Action::CycleColor,
        secondary_action: Some(Action::ToggleNightMode),
    });

    // 2. Active note preview line in the user's chosen handwriting!
    let preview = state.active_note().first_line().to_string();
    let title_font = handwriting_font(state.config.handwriting, 13.0);
    draw_text_left_mid(
        &preview,
        40.0,
        cy,
        width - 128.0,
        &title_font,
        theme.ink_primary,
        0.0,
    );

    // 3. Right pill controls: [+ New] [Ghost ◐] [Expand ⤢]
    let btn_sz = 20.0;
    let gap = 4.5;
    let mut rx = width - 12.0 - btn_sz;

    // Expand back to square sticky note
    {
        let r = Rect::new(rx, cy - btn_sz * 0.5, btn_sz, btn_sz);
        fill_circle(
            rx + btn_sz * 0.5,
            cy,
            btn_sz * 0.5,
            if r.contains(state.cursor_x, state.cursor_y) {
                theme.chrome_bg.with_alpha(0.88)
            } else {
                theme.chrome_bg.with_alpha(0.74)
            },
        );
        draw_size_icon(rx + btn_sz * 0.5, cy, 9.5, theme.accent);
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::TogglePill,
            secondary_action: None,
        });
        rx -= btn_sz + gap;
    }

    // Opacity / Ghost toggle (right-click = Click-Through!)
    {
        let r = Rect::new(rx, cy - btn_sz * 0.5, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) || theme.is_ghost {
            fill_circle(
                rx + btn_sz * 0.5,
                cy,
                btn_sz * 0.5,
                theme.chrome_bg.with_alpha(if theme.is_ghost { 0.80 } else { 0.28 }),
            );
        }
        draw_opacity_icon(
            rx + btn_sz * 0.5,
            cy,
            9.5,
            if theme.is_ghost {
                theme.accent
            } else {
                theme.ink_primary.with_alpha(0.84)
            },
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleOpacity,
            secondary_action: Some(Action::ToggleClickThrough),
        });
        rx -= btn_sz + gap;
    }

    // Quick-add '+' new sticky note
    {
        let r = Rect::new(rx, cy - btn_sz * 0.5, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(rx + btn_sz * 0.5, cy, btn_sz * 0.5, theme.chrome_bg.with_alpha(0.24));
        }
        draw_plus_icon(rx + btn_sz * 0.5, cy, 9.5, theme.ink_primary.with_alpha(0.88));
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::NewNote,
            secondary_action: None,
        });
    }
}

// ============================================================================
// HOVER-ONLY STANDBY CHROME CAPSULES (Tailored cleanly for Compact Square Note!)
// ============================================================================

fn render_hover_chrome(
    state: &mut AppState,
    theme: &PaperTheme,
    width: f64,
    height: f64,
    scale: f64,
    alpha: f64,
) {
    let bar_h = 21.0 * scale;
    let bar_y = 6.0 * scale;
    let side_pad = 10.0 * scale;

    // Left compact capsule: [Note/Stack toggle] [+ New]
    let toggle_w = 42.0 * scale;
    let add_w = 22.0 * scale;
    let left_w = toggle_w + add_w + 4.0 * scale;
    fill_rounded_rect(
        side_pad,
        bar_y,
        left_w,
        bar_h,
        bar_h * 0.5,
        theme.chrome_bg.with_alpha(theme.chrome_bg.a * alpha),
    );
    stroke_rounded_rect(
        side_pad,
        bar_y,
        left_w,
        bar_h,
        bar_h * 0.5,
        0.75,
        theme.chrome_border.with_alpha(0.28 * alpha),
    );

    let tab_font = apple_font(9.2 * scale, Weight::Semibold, FontDesign::Default);

    // Toggle Note <-> Stack
    {
        let tx = side_pad + 2.0 * scale;
        let rect = Rect::new(tx, bar_y, toggle_w, bar_h);
        let hovered = rect.contains(state.cursor_x, state.cursor_y);
        let in_stack = state.config.view_mode == ViewMode::Stack;
        if in_stack {
            fill_rounded_rect(
                tx + 1.0,
                bar_y + 2.0,
                toggle_w - 2.0,
                bar_h - 4.0,
                (bar_h - 4.0) * 0.5,
                theme.accent_dim.with_alpha(0.42 * alpha),
            );
        } else if hovered {
            fill_rounded_rect(
                tx + 1.0,
                bar_y + 2.0,
                toggle_w - 2.0,
                bar_h - 4.0,
                (bar_h - 4.0) * 0.5,
                theme.chrome_hover.with_alpha(0.26 * alpha),
            );
        }
        let label = if in_stack { "Note" } else { "Stack" };
        let col = if in_stack {
            theme.accent.with_alpha(alpha)
        } else {
            theme.chrome_text.with_alpha(0.88 * alpha)
        };
        draw_text_centered_at(
            label,
            tx + toggle_w * 0.5,
            bar_y + bar_h * 0.5,
            toggle_w,
            &tab_font,
            col,
            0.05,
            None,
        );
        state.hit_targets.push(HitTarget {
            rect,
            action: Action::SetView(state.config.view_mode.toggle()),
            secondary_action: None,
        });
    }

    // '+' New Sticky Note button
    {
        let px = side_pad + 2.0 * scale + toggle_w;
        let rect = Rect::new(px, bar_y, add_w, bar_h);
        let hovered = rect.contains(state.cursor_x, state.cursor_y);
        if hovered {
            fill_circle(
                px + add_w * 0.5,
                bar_y + bar_h * 0.5,
                (bar_h - 4.0) * 0.5,
                theme.accent_dim.with_alpha(0.45 * alpha),
            );
        }
        draw_plus_icon(
            px + add_w * 0.5,
            bar_y + bar_h * 0.5,
            8.5 * scale,
            theme.accent.with_alpha(alpha),
        );
        state.hit_targets.push(HitTarget {
            rect,
            action: Action::NewNote,
            secondary_action: None,
        });
    }

    // Right compact capsule: 7 crisp controls
    // [Night ☾] [Color ●] [Handwriting Aa] [Ghost ◐] [Mini Pill ▭] [Size ⤢] [Hide ×]
    let btn_sz = 18.5 * scale;
    let btn_gap = 2.0 * scale;
    let btn_count = 7usize;
    let right_w =
        (btn_count as f64) * btn_sz + ((btn_count - 1) as f64) * btn_gap + 8.0 * scale;
    let right_x = width - side_pad - right_w;

    fill_rounded_rect(
        right_x,
        bar_y,
        right_w,
        bar_h,
        bar_h * 0.5,
        theme.chrome_bg.with_alpha(theme.chrome_bg.a * alpha),
    );
    stroke_rounded_rect(
        right_x,
        bar_y,
        right_w,
        bar_h,
        bar_h * 0.5,
        0.75,
        theme.chrome_border.with_alpha(0.28 * alpha),
    );

    let b_cy = bar_y + bar_h * 0.5;
    let mut bx = right_x + 4.0 * scale;

    // 1. Night Mode
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) || state.config.night_mode {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.46,
                if state.config.night_mode {
                    theme.accent.with_alpha(0.28 * alpha)
                } else {
                    theme.chrome_hover.with_alpha(0.28 * alpha)
                },
            );
        }
        draw_moon(
            bx + btn_sz * 0.5,
            b_cy,
            9.5 * scale,
            if state.config.night_mode {
                theme.accent.with_alpha(alpha)
            } else {
                theme.chrome_text.with_alpha(0.86 * alpha)
            },
            state.config.night_mode,
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::ToggleNightMode,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 2. Single Paper Color-Cycle Dot (exact StandBy Gold #C69A34 default!)
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.46,
                theme.chrome_hover.with_alpha(0.28 * alpha),
            );
        }
        let (ar, ag, ab) = state.active_paper_color().rgb();
        fill_circle(bx + btn_sz * 0.5, b_cy, 4.1 * scale, Rgba::new(ar, ag, ab, alpha));
        stroke_circle(
            bx + btn_sz * 0.5,
            b_cy,
            5.4 * scale,
            0.9,
            theme.chrome_text.with_alpha(0.55 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleColor,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 3. Handwriting Style Cycle ('Aa')
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.46,
                theme.chrome_hover.with_alpha(0.28 * alpha),
            );
        }
        let aa_font = apple_font(9.2 * scale, Weight::Bold, FontDesign::Rounded);
        draw_text_centered_at(
            "Aa",
            bx + btn_sz * 0.5,
            b_cy,
            btn_sz,
            &aa_font,
            theme.chrome_text.with_alpha(0.92 * alpha),
            -0.2,
            None,
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleHandwriting,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 4. Opacity / Ghost Read-Through (Left-click cycles opacity; Right-click = Click-Through!)
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) || theme.is_ghost {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.46,
                if theme.is_ghost {
                    theme.accent.with_alpha(0.28 * alpha)
                } else {
                    theme.chrome_hover.with_alpha(0.28 * alpha)
                },
            );
        }
        draw_opacity_icon(
            bx + btn_sz * 0.5,
            b_cy,
            9.2 * scale,
            if theme.is_ghost {
                theme.accent.with_alpha(alpha)
            } else {
                theme.chrome_text.with_alpha(0.86 * alpha)
            },
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleOpacity,
            secondary_action: Some(Action::ToggleClickThrough),
        });
        bx += btn_sz + btn_gap;
    }

    // 5. Minimize to Mini Pill
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.46,
                theme.chrome_hover.with_alpha(0.28 * alpha),
            );
        }
        draw_pill_icon(
            bx + btn_sz * 0.5,
            b_cy,
            9.6 * scale,
            theme.chrome_text.with_alpha(0.86 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::TogglePill,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 6. Cycle Square Size (Compact 228 / Standard 268 / Large 324)
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.46,
                theme.chrome_hover.with_alpha(0.28 * alpha),
            );
        }
        draw_size_icon(
            bx + btn_sz * 0.5,
            b_cy,
            9.2 * scale,
            theme.chrome_text.with_alpha(0.86 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleSize,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 7. Hide to Menu Bar
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.46,
                theme.danger_red.with_alpha(0.36 * alpha),
            );
        }
        draw_close_icon(
            bx + btn_sz * 0.5,
            b_cy,
            8.6 * scale,
            theme.chrome_text.with_alpha(0.86 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::HideWindow,
            secondary_action: None,
        });
    }

    // Subtle Apple drag-handle bar at very bottom center when in Stack view
    if state.config.view_mode == ViewMode::Stack {
        let pill_w = 38.0 * scale;
        let pill_h = 3.0 * scale;
        fill_rounded_rect(
            (width - pill_w) * 0.5,
            height - 7.0 * scale,
            pill_w,
            pill_h,
            pill_h * 0.5,
            theme.ink_primary.with_alpha(0.24 * alpha),
        );
    }
}
