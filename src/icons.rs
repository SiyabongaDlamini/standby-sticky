use crate::theme::Rgba;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSBezierPath, NSGradient, NSLineCapStyle, NSLineJoinStyle};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use std::f64::consts::{FRAC_PI_2, TAU};

pub fn fill_rounded_rect(x: f64, y: f64, w: f64, h: f64, r: f64, color: Rgba) {
    let rect = CGRect::new(CGPoint::new(x, y), CGSize::new(w, h));
    let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, r, r);
    color.set_fill();
    path.fill();
}

pub fn stroke_rounded_rect(x: f64, y: f64, w: f64, h: f64, r: f64, width: f64, color: Rgba) {
    let rect = CGRect::new(CGPoint::new(x, y), CGSize::new(w, h));
    let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, r, r);
    path.setLineWidth(width);
    color.set_stroke();
    path.stroke();
}

pub fn fill_circle(cx: f64, cy: f64, radius: f64, color: Rgba) {
    let rect = CGRect::new(
        CGPoint::new(cx - radius, cy - radius),
        CGSize::new(radius * 2.0, radius * 2.0),
    );
    let path = NSBezierPath::bezierPathWithOvalInRect(rect);
    color.set_fill();
    path.fill();
}

pub fn stroke_circle(cx: f64, cy: f64, radius: f64, width: f64, color: Rgba) {
    let rect = CGRect::new(
        CGPoint::new(cx - radius, cy - radius),
        CGSize::new(radius * 2.0, radius * 2.0),
    );
    let path = NSBezierPath::bezierPathWithOvalInRect(rect);
    path.setLineWidth(width);
    color.set_stroke();
    path.stroke();
}

pub fn draw_line(x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgba) {
    let path = NSBezierPath::bezierPath();
    path.setLineWidth(width);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.moveToPoint(CGPoint::new(x1, y1));
    path.lineToPoint(CGPoint::new(x2, y2));
    color.set_stroke();
    path.stroke();
}

pub fn fill_path_gradient(path: &NSBezierPath, start: Rgba, end: Rgba, angle_deg: f64) {
    let c1 = start.to_ns_color();
    let c2 = end.to_ns_color();
    if let Some(grad) = NSGradient::initWithStartingColor_endingColor(NSGradient::alloc(), &c1, &c2)
    {
        grad.drawInBezierPath_angle(path, angle_deg);
    } else {
        start.set_fill();
        path.fill();
    }
}

/// Builds the iconic sticky-note silhouette with softly cut stationery corners on top-left,
/// top-right, and bottom-left, plus a physical peeled-up diagonal fold cutout at bottom-right.
/// Coordinates are flipped (y increases downward).
pub fn sticky_note_silhouette(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    corner_r: f64,
    curl: f64,
) -> Retained<NSBezierPath> {
    let r = corner_r.min(w * 0.2).min(h * 0.2);
    let c = curl.min(w * 0.25).min(h * 0.35);
    let x1 = x + w;
    let y1 = y + h;
    // Kappa for smooth quarter-circle cubic Bezier approximation
    let k = r * 0.5522847498;

    let path = NSBezierPath::bezierPath();
    // Start top-left after corner arc
    path.moveToPoint(CGPoint::new(x + r, y));
    // Top edge to top-right
    path.lineToPoint(CGPoint::new(x1 - r, y));
    path.curveToPoint_controlPoint1_controlPoint2(
        CGPoint::new(x1, y + r),
        CGPoint::new(x1 - r + k, y),
        CGPoint::new(x1, y + r - k),
    );
    // Right edge down to peel start
    path.lineToPoint(CGPoint::new(x1, y1 - c));
    // Subtle organic paper curve along the folded diagonal cut
    path.curveToPoint_controlPoint1_controlPoint2(
        CGPoint::new(x1 - c, y1),
        CGPoint::new(x1 - c * 0.30, y1 - c * 0.28),
        CGPoint::new(x1 - c * 0.70, y1 - c * 0.02),
    );
    // Bottom edge left to bottom-left corner
    path.lineToPoint(CGPoint::new(x + r, y1));
    path.curveToPoint_controlPoint1_controlPoint2(
        CGPoint::new(x, y1 - r),
        CGPoint::new(x + r - k, y1),
        CGPoint::new(x, y1 - r + k),
    );
    // Left edge up to top-left corner
    path.lineToPoint(CGPoint::new(x, y + r));
    path.curveToPoint_controlPoint1_controlPoint2(
        CGPoint::new(x + r, y),
        CGPoint::new(x, y + r - k),
        CGPoint::new(x + r - k, y),
    );
    path.closePath();
    path
}

/// Renders the lifted paper flap and soft layered cast shadow at the bottom-right peeled corner.
pub fn draw_peeled_corner_flap(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    curl: f64,
    light: Rgba,
    shade: Rgba,
    border: Rgba,
    shadow: Rgba,
) {
    let c = curl.min(w * 0.25).min(h * 0.35);
    let x1 = x + w;
    let y1 = y + h;
    let fold_x = x1 - c;
    let fold_y = y1 - c;

    // 1. Soft multi-layer cast shadow resting on the paper surface behind the lifted corner
    for (spread, alpha_mul) in [(5.5, 0.24), (3.0, 0.42), (1.3, 0.65)] {
        let sh = NSBezierPath::bezierPath();
        sh.moveToPoint(CGPoint::new(x1 - 0.5, fold_y - spread * 0.55));
        sh.curveToPoint_controlPoint1_controlPoint2(
            CGPoint::new(fold_x - spread * 1.15, fold_y - spread * 0.95),
            CGPoint::new(x1 - c * 0.55, fold_y - spread * 0.85),
            CGPoint::new(fold_x - spread * 0.55, fold_y - spread * 0.95),
        );
        sh.curveToPoint_controlPoint1_controlPoint2(
            CGPoint::new(fold_x - spread * 0.45, y1 - 0.5),
            CGPoint::new(fold_x - spread * 1.05, y1 - c * 0.45),
            CGPoint::new(fold_x - spread * 0.65, y1 - 0.5),
        );
        sh.lineToPoint(CGPoint::new(fold_x, y1));
        sh.curveToPoint_controlPoint1_controlPoint2(
            CGPoint::new(x1, fold_y),
            CGPoint::new(x1 - c * 0.70, y1 - c * 0.02),
            CGPoint::new(x1 - c * 0.30, y1 - c * 0.28),
        );
        sh.closePath();
        shadow.with_alpha(shadow.a * alpha_mul).set_fill();
        sh.fill();
    }

    // 2. Curled paper underside flap (slightly rounded paper tip curving inward)
    let tip_x = fold_x + c * 0.14;
    let tip_y = fold_y + c * 0.14;
    let flap = NSBezierPath::bezierPath();
    flap.moveToPoint(CGPoint::new(x1, fold_y));
    // Top edge of lifted flap curling softly toward the inner tip
    flap.curveToPoint_controlPoint1_controlPoint2(
        CGPoint::new(tip_x, tip_y),
        CGPoint::new(x1 - c * 0.36, fold_y + c * 0.14),
        CGPoint::new(tip_x + c * 0.26, tip_y - c * 0.03),
    );
    // Left edge of lifted flap down to bottom paper rim
    flap.curveToPoint_controlPoint1_controlPoint2(
        CGPoint::new(fold_x, y1),
        CGPoint::new(tip_x - c * 0.03, tip_y + c * 0.28),
        CGPoint::new(fold_x + c * 0.14, y1 - c * 0.36),
    );
    // Outer diagonal rim back to right edge
    flap.curveToPoint_controlPoint1_controlPoint2(
        CGPoint::new(x1, fold_y),
        CGPoint::new(x1 - c * 0.70, y1 - c * 0.02),
        CGPoint::new(x1 - c * 0.30, y1 - c * 0.28),
    );
    flap.closePath();

    // Gradient angled diagonally so the outer fold catches light and inner crease shades softly
    fill_path_gradient(&flap, light, shade, 135.0);

    flap.setLineWidth(0.75);
    border.set_stroke();
    flap.stroke();
}

/// Pure vector Crescent Moon (identical to StandBy Kanban Night Mode icon)
pub fn draw_moon(cx: f64, cy: f64, size: f64, color: Rgba, filled: bool) {
    let r = size * 0.43;
    let dx = r * 0.48;
    let dy = -r * 0.28;
    let r_in = r * 0.84;

    let d = (dx * dx + dy * dy).sqrt();
    let a = (r * r - r_in * r_in + d * d) / (2.0 * d);
    let h = (r * r - a * a).max(0.0).sqrt();
    let xm = cx + a * dx / d;
    let ym = cy + a * dy / d;
    let ix1 = xm + h * (-dy / d);
    let iy1 = ym + h * (dx / d);
    let ix2 = xm - h * (-dy / d);
    let iy2 = ym - h * (dx / d);

    let icx = cx + dx;
    let icy = cy + dy;

    let norm = |mut ang: f64| {
        while ang < 0.0 {
            ang += TAU;
        }
        while ang >= TAU {
            ang -= TAU;
        }
        ang
    };
    let o1 = norm((iy1 - cy).atan2(ix1 - cx));
    let mut o2 = norm((iy2 - cy).atan2(ix2 - cx));
    let md = norm((-dy).atan2(-dx));
    let ccw_contains = if o2 >= o1 {
        md >= o1 && md <= o2
    } else {
        md >= o1 || md <= o2
    };
    if ccw_contains {
        if o2 < o1 {
            o2 += TAU;
        }
    } else if o2 > o1 {
        o2 -= TAU;
    }

    let path = NSBezierPath::bezierPath();
    path.setLineWidth((size * 0.13).max(1.2));
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);

    let steps = 24;
    for i in 0..=steps {
        let ang = o1 + (i as f64 / steps as f64) * (o2 - o1);
        let pt = CGPoint::new(cx + r * ang.cos(), cy + r * ang.sin());
        if i == 0 {
            path.moveToPoint(pt);
        } else {
            path.lineToPoint(pt);
        }
    }

    let i2 = norm((iy2 - icy).atan2(ix2 - icx));
    let mut i1 = norm((iy1 - icy).atan2(ix1 - icx));
    let mut diff = i1 - i2;
    if diff > std::f64::consts::PI {
        diff -= TAU;
    } else if diff < -std::f64::consts::PI {
        diff += TAU;
    }
    i1 = i2 + diff;
    for i in 1..=steps {
        let ang = i2 + (i as f64 / steps as f64) * (i1 - i2);
        path.lineToPoint(CGPoint::new(icx + r_in * ang.cos(), icy + r_in * ang.sin()));
    }
    path.closePath();

    if filled {
        color.set_fill();
        path.fill();
    } else {
        color.set_stroke();
        path.stroke();
    }
}

/// Pure vector Opacity / Ghost icon (half-filled circle)
pub fn draw_opacity_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let r = size * 0.42;
    stroke_circle(cx, cy, r, (size * 0.13).max(1.2), color);
    let path = NSBezierPath::bezierPath();
    let steps = 16;
    for i in 0..=steps {
        let a = FRAC_PI_2 + (i as f64 / steps as f64) * std::f64::consts::PI;
        let pt = CGPoint::new(cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            path.moveToPoint(pt);
        } else {
            path.lineToPoint(pt);
        }
    }
    path.closePath();
    color.set_fill();
    path.fill();
}

/// Pure vector Resize corners icon
pub fn draw_size_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let d = size * 0.38;
    let arm = size * 0.28;
    let lw = (size * 0.13).max(1.2);
    let path = NSBezierPath::bezierPath();
    path.setLineWidth(lw);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);

    path.moveToPoint(CGPoint::new(cx + d - arm, cy - d));
    path.lineToPoint(CGPoint::new(cx + d, cy - d));
    path.lineToPoint(CGPoint::new(cx + d, cy - d + arm));

    path.moveToPoint(CGPoint::new(cx - d + arm, cy + d));
    path.lineToPoint(CGPoint::new(cx - d, cy + d));
    path.lineToPoint(CGPoint::new(cx - d, cy + d - arm));

    color.set_stroke();
    path.stroke();
}

/// Pure vector Speaker / Mute icon
pub fn draw_sound_icon(cx: f64, cy: f64, size: f64, color: Rgba, enabled: bool) {
    let s = size * 0.44;
    let path = NSBezierPath::bezierPath();
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    path.moveToPoint(CGPoint::new(cx - s * 0.85, cy - s * 0.35));
    path.lineToPoint(CGPoint::new(cx - s * 0.35, cy - s * 0.35));
    path.lineToPoint(CGPoint::new(cx + s * 0.18, cy - s * 0.82));
    path.lineToPoint(CGPoint::new(cx + s * 0.18, cy + s * 0.82));
    path.lineToPoint(CGPoint::new(cx - s * 0.35, cy + s * 0.35));
    path.lineToPoint(CGPoint::new(cx - s * 0.85, cy + s * 0.35));
    path.closePath();
    color.set_fill();
    path.fill();

    let lw = (size * 0.12).max(1.1);
    if enabled {
        let wave = NSBezierPath::bezierPath();
        wave.setLineWidth(lw);
        wave.setLineCapStyle(NSLineCapStyle::Round);
        let r = s * 0.52;
        for i in 0..=10 {
            let a = -0.65 + (i as f64 / 10.0) * 1.30;
            let pt = CGPoint::new(cx + s * 0.32 + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                wave.moveToPoint(pt);
            } else {
                wave.lineToPoint(pt);
            }
        }
        color.set_stroke();
        wave.stroke();
    } else {
        draw_line(
            cx + s * 0.40,
            cy - s * 0.36,
            cx + s * 0.92,
            cy + s * 0.36,
            lw,
            color,
        );
        draw_line(
            cx + s * 0.92,
            cy - s * 0.36,
            cx + s * 0.40,
            cy + s * 0.36,
            lw,
            color,
        );
    }
}

/// Pure vector Close 'x' icon
pub fn draw_close_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let d = size * 0.32;
    let lw = (size * 0.14).max(1.25);
    draw_line(cx - d, cy - d, cx + d, cy + d, lw, color);
    draw_line(cx + d, cy - d, cx - d, cy + d, lw, color);
}

/// Pure vector Plus '+' icon
pub fn draw_plus_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let d = size * 0.36;
    let lw = (size * 0.15).max(1.35);
    draw_line(cx - d, cy, cx + d, cy, lw, color);
    draw_line(cx, cy - d, cx, cy + d, lw, color);
}

/// Pure vector Pill minimize icon (sleek capsule outline)
pub fn draw_pill_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let w = size * 0.92;
    let h = size * 0.44;
    stroke_rounded_rect(
        cx - w * 0.5,
        cy - h * 0.5,
        w,
        h,
        h * 0.5,
        (size * 0.12).max(1.2),
        color,
    );
}

/// Pure vector Copy (two overlapping sheets) icon
pub fn draw_copy_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let lw = (size * 0.11).max(1.1);
    let w = size * 0.56;
    let h = size * 0.64;
    let off = size * 0.16;
    stroke_rounded_rect(
        cx - w * 0.5 - off * 0.5,
        cy - h * 0.5 - off * 0.5,
        w,
        h,
        1.6,
        lw,
        color.with_alpha(color.a * 0.72),
    );
    stroke_rounded_rect(
        cx - w * 0.5 + off * 0.7,
        cy - h * 0.5 + off * 0.7,
        w,
        h,
        1.6,
        lw,
        color,
    );
}

/// Pure vector Checklist checkbox icon (for bottom hover bar ☑ toggle)
pub fn draw_checkbox_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let s = size * 0.78;
    let lw = (size * 0.12).max(1.1);
    stroke_rounded_rect(cx - s * 0.5, cy - s * 0.5, s, s, 2.0, lw, color);
    let check = NSBezierPath::bezierPath();
    check.setLineWidth(lw);
    check.setLineCapStyle(NSLineCapStyle::Round);
    check.setLineJoinStyle(NSLineJoinStyle::Round);
    check.moveToPoint(CGPoint::new(cx - s * 0.28, cy + s * 0.02));
    check.lineToPoint(CGPoint::new(cx - s * 0.05, cy + s * 0.24));
    check.lineToPoint(CGPoint::new(cx + s * 0.30, cy - s * 0.22));
    color.set_stroke();
    check.stroke();
}
