//! Crisp HiDPI Canvas2D renderer converting pure `SceneFrame` commands into vector graphics,
//! including custom playing card faces and Staunton-inspired vector chess pieces.

use std::f64::consts::TAU;

use playground_core::{DrawCmd, SceneFrame, TextAlign, TextBaseline};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

pub fn render_scene(canvas: &HtmlCanvasElement, scene: &SceneFrame) {
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio().clamp(1.0, 3.0))
        .unwrap_or(1.0);
    let target_w = (scene.width * dpr).round() as u32;
    let target_h = (scene.height * dpr).round() as u32;
    if canvas.width() != target_w {
        canvas.set_width(target_w);
    }
    if canvas.height() != target_h {
        canvas.set_height(target_h);
    }
    let style = canvas.style();
    let _ = style.set_property("width", &format!("min(100%, {}px)", scene.width));
    let _ = style.set_property("height", "auto");

    let Ok(Some(obj)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = wasm_bindgen::JsCast::dyn_into::<CanvasRenderingContext2d>(obj) else {
        return;
    };

    ctx.save();
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    ctx.set_fill_style_str(&scene.background);
    ctx.fill_rect(0.0, 0.0, scene.width, scene.height);

    for cmd in &scene.commands {
        draw_cmd(&ctx, cmd);
    }
    ctx.restore();
}

fn draw_cmd(ctx: &CanvasRenderingContext2d, cmd: &DrawCmd) {
    match cmd {
        DrawCmd::FillRect { x, y, w, h, color } => {
            ctx.set_fill_style_str(color);
            ctx.fill_rect(*x, *y, *w, *h);
        }
        DrawCmd::StrokeRect {
            x,
            y,
            w,
            h,
            color,
            line_width,
        } => {
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*line_width);
            ctx.stroke_rect(*x, *y, *w, *h);
        }
        DrawCmd::RoundRect {
            x,
            y,
            w,
            h,
            radius,
            fill,
            stroke,
            stroke_width,
        } => {
            path_round_rect(ctx, *x, *y, *w, *h, *radius);
            if let Some(c) = fill {
                ctx.set_fill_style_str(c);
                ctx.fill();
            }
            if let Some(c) = stroke {
                ctx.set_stroke_style_str(c);
                ctx.set_line_width(*stroke_width);
                ctx.stroke();
            }
        }
        DrawCmd::GradientRect {
            x,
            y,
            w,
            h,
            vertical,
            stops,
        } => {
            let (x2, y2) = if *vertical {
                (*x, *y + *h)
            } else {
                (*x + *w, *y)
            };
            let grad = ctx.create_linear_gradient(*x, *y, x2, y2);
            for stop in stops {
                let _ = grad.add_color_stop(stop.offset.clamp(0.0, 1.0) as f32, &stop.color);
            }
            ctx.set_fill_style_canvas_gradient(&grad);
            ctx.fill_rect(*x, *y, *w, *h);
        }
        DrawCmd::Circle {
            cx,
            cy,
            r,
            fill,
            stroke,
            stroke_width,
        } => {
            ctx.begin_path();
            let _ = ctx.arc(*cx, *cy, (*r).max(0.0), 0.0, TAU);
            if let Some(c) = fill {
                ctx.set_fill_style_str(c);
                ctx.fill();
            }
            if let Some(c) = stroke {
                ctx.set_stroke_style_str(c);
                ctx.set_line_width(*stroke_width);
                ctx.stroke();
            }
        }
        DrawCmd::Ring {
            cx,
            cy,
            r,
            start_angle,
            end_angle,
            color,
            line_width,
        } => {
            ctx.begin_path();
            let _ = ctx.arc(*cx, *cy, (*r).max(0.0), *start_angle, *end_angle);
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*line_width);
            ctx.set_line_cap("round");
            ctx.stroke();
            ctx.set_line_cap("butt");
        }
        DrawCmd::ArcSector {
            cx,
            cy,
            r,
            start_angle,
            end_angle,
            fill,
        } => {
            ctx.begin_path();
            ctx.move_to(*cx, *cy);
            let _ = ctx.arc(*cx, *cy, (*r).max(0.0), *start_angle, *end_angle);
            ctx.close_path();
            ctx.set_fill_style_str(fill);
            ctx.fill();
        }
        DrawCmd::Line {
            x1,
            y1,
            x2,
            y2,
            color,
            line_width,
            dashed,
        } => {
            ctx.save();
            if *dashed {
                let arr = js_sys::Array::new();
                arr.push(&wasm_bindgen::JsValue::from_f64(6.0));
                arr.push(&wasm_bindgen::JsValue::from_f64(5.0));
                let _ = ctx.set_line_dash(&arr);
            }
            ctx.begin_path();
            ctx.move_to(*x1, *y1);
            ctx.line_to(*x2, *y2);
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*line_width);
            ctx.set_line_cap("round");
            ctx.stroke();
            ctx.restore();
        }
        DrawCmd::GlowLine {
            x1,
            y1,
            x2,
            y2,
            color,
            core_width,
            halo_width,
        } => {
            ctx.save();
            ctx.set_line_cap("round");
            ctx.set_global_alpha(0.28);
            ctx.begin_path();
            ctx.move_to(*x1, *y1);
            ctx.line_to(*x2, *y2);
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*halo_width);
            ctx.stroke();
            ctx.set_global_alpha(0.95);
            ctx.begin_path();
            ctx.move_to(*x1, *y1);
            ctx.line_to(*x2, *y2);
            ctx.set_line_width(*core_width);
            ctx.stroke();
            ctx.restore();
        }
        DrawCmd::Polyline {
            points,
            color,
            line_width,
            closed,
        } => {
            if points.len() < 2 {
                return;
            }
            ctx.begin_path();
            ctx.move_to(points[0].0, points[0].1);
            for (px, py) in &points[1..] {
                ctx.line_to(*px, *py);
            }
            if *closed {
                ctx.close_path();
            }
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*line_width);
            ctx.set_line_join("round");
            ctx.set_line_cap("round");
            ctx.stroke();
        }
        DrawCmd::Polygon {
            points,
            fill,
            stroke,
            stroke_width,
        } => {
            if points.len() < 3 {
                return;
            }
            ctx.begin_path();
            ctx.move_to(points[0].0, points[0].1);
            for (px, py) in &points[1..] {
                ctx.line_to(*px, *py);
            }
            ctx.close_path();
            if let Some(c) = fill {
                ctx.set_fill_style_str(c);
                ctx.fill();
            }
            if let Some(c) = stroke {
                ctx.set_stroke_style_str(c);
                ctx.set_line_width(*stroke_width);
                ctx.set_line_join("round");
                ctx.stroke();
            }
        }
        DrawCmd::Text {
            x,
            y,
            text,
            color,
            font_size,
            bold,
            mono,
            align,
            baseline,
        } => {
            let weight = if *bold { "700" } else { "500" };
            let family = if *mono {
                "ui-monospace, SFMono-Regular, Menlo, monospace"
            } else {
                "Inter, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
            };
            ctx.set_font(&format!("{weight} {font_size:.1}px {family}"));
            ctx.set_text_align(match align {
                TextAlign::Left => "left",
                TextAlign::Center => "center",
                TextAlign::Right => "right",
            });
            ctx.set_text_baseline(match baseline {
                TextBaseline::Top => "top",
                TextBaseline::Middle => "middle",
                TextBaseline::Bottom => "bottom",
            });
            ctx.set_fill_style_str(color);
            let _ = ctx.fill_text(text, *x, *y);
        }
        DrawCmd::GridLines {
            x,
            y,
            w,
            h,
            cols,
            rows,
            color,
            line_width,
        } => {
            ctx.begin_path();
            if *cols > 0 {
                let cw = *w / (*cols as f64);
                for c in 0..=*cols {
                    let px = *x + cw * (c as f64);
                    ctx.move_to(px, *y);
                    ctx.line_to(px, *y + *h);
                }
            }
            if *rows > 0 {
                let ch = *h / (*rows as f64);
                for r in 0..=*rows {
                    let py = *y + ch * (r as f64);
                    ctx.move_to(*x, py);
                    ctx.line_to(*x + *w, py);
                }
            }
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*line_width);
            ctx.stroke();
        }
        DrawCmd::CardFace {
            x,
            y,
            w,
            h,
            rank,
            suit,
            selected,
            face_up,
        } => draw_card(ctx, *x, *y, *w, *h, *rank, *suit, *selected, *face_up),
        DrawCmd::ChessPiece {
            x,
            y,
            size,
            piece,
            selected,
        } => draw_chess_piece(ctx, *x, *y, *size, *piece, *selected),
    }
}

fn path_round_rect(ctx: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let rad = r.min(w * 0.5).min(h * 0.5).max(0.0);
    ctx.begin_path();
    ctx.move_to(x + rad, y);
    ctx.line_to(x + w - rad, y);
    ctx.quadratic_curve_to(x + w, y, x + w, y + rad);
    ctx.line_to(x + w, y + h - rad);
    ctx.quadratic_curve_to(x + w, y + h, x + w - rad, y + h);
    ctx.line_to(x + rad, y + h);
    ctx.quadratic_curve_to(x, y + h, x, y + h - rad);
    ctx.line_to(x, y + rad);
    ctx.quadratic_curve_to(x, y, x + rad, y);
    ctx.close_path();
}

#[allow(clippy::too_many_arguments)]
fn draw_card(
    ctx: &CanvasRenderingContext2d,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rank: u8,
    suit: u8,
    selected: bool,
    face_up: bool,
) {
    let r = (w * 0.09).clamp(4.0, 8.0);
    if !face_up {
        path_round_rect(ctx, x, y, w, h, r);
        ctx.set_fill_style_str("#212936");
        ctx.fill();
        ctx.set_stroke_style_str("#3c485a");
        ctx.set_line_width(1.5);
        ctx.stroke();
        path_round_rect(ctx, x + 5.0, y + 5.0, w - 10.0, h - 10.0, r * 0.5);
        ctx.set_stroke_style_str("#f6a728");
        ctx.set_line_width(1.0);
        ctx.stroke();
        ctx.begin_path();
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        ctx.move_to(cx, cy - 12.0);
        ctx.line_to(cx + 8.0, cy);
        ctx.line_to(cx, cy + 12.0);
        ctx.line_to(cx - 8.0, cy);
        ctx.close_path();
        ctx.set_fill_style_str("rgba(246,167,40,0.35)");
        ctx.fill();
        return;
    }

    path_round_rect(ctx, x, y, w, h, r);
    ctx.set_fill_style_str("#f7f5f0");
    ctx.fill();
    ctx.set_stroke_style_str(if selected { "#f6a728" } else { "#b9b4a8" });
    ctx.set_line_width(if selected { 3.0 } else { 1.2 });
    ctx.stroke();

    let (suit_str, color) = match suit {
        1 => ("♥", "#c9382e"),
        2 => ("♦", "#c9382e"),
        3 => ("♣", "#1c2026"),
        _ => ("♠", "#1c2026"),
    };
    let rank_str = match rank {
        1 => "A",
        11 => "J",
        12 => "Q",
        13 => "K",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        6 => "6",
        7 => "7",
        8 => "8",
        9 => "9",
        10 => "10",
        _ => "?",
    };

    ctx.set_fill_style_str(color);
    let corner_fs = (w * 0.22).clamp(11.0, 17.0);
    ctx.set_font(&format!("700 {corner_fs:.1}px Inter, sans-serif"));
    ctx.set_text_align("left");
    ctx.set_text_baseline("top");
    let _ = ctx.fill_text(rank_str, x + 5.0, y + 4.0);
    ctx.set_text_align("right");
    let _ = ctx.fill_text(suit_str, x + w - 5.0, y + 3.0);

    let center_fs = (w * 0.44).clamp(18.0, 38.0);
    ctx.set_font(&format!("600 {center_fs:.1}px Inter, sans-serif"));
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    let _ = ctx.fill_text(suit_str, x + w * 0.5, y + h * 0.58);
}

/// Crisp custom Staunton-inspired vector silhouettes for all 12 chess pieces.
fn draw_chess_piece(
    ctx: &CanvasRenderingContext2d,
    x: f64,
    y: f64,
    size: f64,
    piece: char,
    selected: bool,
) {
    let is_white = piece.is_ascii_uppercase();
    let fill = if is_white { "#f6f3eb" } else { "#1f242c" };
    let stroke = if selected {
        "#f6a728"
    } else if is_white {
        "#252a32"
    } else {
        "#dce2ea"
    };
    let s = size * 0.01; // Normalized 0..100 coordinates centered on (50,50)
    ctx.save();
    let _ = ctx.translate(x, y);
    let _ = ctx.scale(s, s);
    ctx.set_fill_style_str(fill);
    ctx.set_stroke_style_str(stroke);
    ctx.set_line_width(if is_white { 3.4 } else { 3.0 });
    ctx.set_line_join("round");
    ctx.set_line_cap("round");

    let kind = piece.to_ascii_lowercase();
    match kind {
        'p' => {
            // Base + neck + spherical head
            ctx.begin_path();
            ctx.move_to(26.0, 86.0);
            ctx.line_to(74.0, 86.0);
            ctx.line_to(68.0, 72.0);
            ctx.line_to(59.0, 62.0);
            ctx.line_to(62.0, 48.0);
            ctx.line_to(38.0, 48.0);
            ctx.line_to(41.0, 62.0);
            ctx.line_to(32.0, 72.0);
            ctx.close_path();
            ctx.fill();
            ctx.stroke();

            ctx.begin_path();
            let _ = ctx.arc(50.0, 34.0, 14.0, 0.0, TAU);
            ctx.fill();
            ctx.stroke();
        }
        'r' => {
            // Battlements + tower body + plinth
            ctx.begin_path();
            ctx.move_to(22.0, 86.0);
            ctx.line_to(78.0, 86.0);
            ctx.line_to(74.0, 74.0);
            ctx.line_to(66.0, 68.0);
            ctx.line_to(64.0, 36.0);
            ctx.line_to(74.0, 28.0);
            ctx.line_to(74.0, 16.0);
            ctx.line_to(62.0, 16.0);
            ctx.line_to(62.0, 24.0);
            ctx.line_to(55.0, 24.0);
            ctx.line_to(55.0, 16.0);
            ctx.line_to(45.0, 16.0);
            ctx.line_to(45.0, 24.0);
            ctx.line_to(38.0, 24.0);
            ctx.line_to(38.0, 16.0);
            ctx.line_to(26.0, 16.0);
            ctx.line_to(26.0, 28.0);
            ctx.line_to(36.0, 36.0);
            ctx.line_to(34.0, 68.0);
            ctx.line_to(26.0, 74.0);
            ctx.close_path();
            ctx.fill();
            ctx.stroke();
        }
        'n' => {
            // Sculpted horse profile
            ctx.begin_path();
            ctx.move_to(24.0, 86.0);
            ctx.line_to(78.0, 86.0);
            ctx.line_to(76.0, 72.0);
            ctx.line_to(69.0, 64.0);
            ctx.line_to(70.0, 44.0);
            ctx.line_to(60.0, 22.0);
            ctx.line_to(48.0, 15.0);
            ctx.line_to(42.0, 24.0);
            ctx.line_to(26.0, 38.0);
            ctx.line_to(22.0, 50.0);
            ctx.line_to(34.0, 54.0);
            ctx.line_to(44.0, 47.0);
            ctx.line_to(42.0, 60.0);
            ctx.line_to(29.0, 72.0);
            ctx.close_path();
            ctx.fill();
            ctx.stroke();
            ctx.begin_path();
            let _ = ctx.arc(44.0, 32.0, 3.0, 0.0, TAU);
            ctx.set_fill_style_str(stroke);
            ctx.fill();
        }
        'b' => {
            // Mitre + base
            ctx.begin_path();
            ctx.move_to(24.0, 86.0);
            ctx.line_to(76.0, 86.0);
            ctx.line_to(69.0, 73.0);
            ctx.line_to(59.0, 64.0);
            ctx.line_to(66.0, 44.0);
            ctx.line_to(50.0, 20.0);
            ctx.line_to(34.0, 44.0);
            ctx.line_to(41.0, 64.0);
            ctx.line_to(31.0, 73.0);
            ctx.close_path();
            ctx.fill();
            ctx.stroke();
            ctx.begin_path();
            let _ = ctx.arc(50.0, 16.0, 6.0, 0.0, TAU);
            ctx.fill();
            ctx.stroke();
            ctx.begin_path();
            ctx.move_to(44.0, 43.0);
            ctx.line_to(56.0, 43.0);
            ctx.move_to(50.0, 35.0);
            ctx.line_to(50.0, 52.0);
            ctx.stroke();
        }
        'q' => {
            // 5-point crown + base
            ctx.begin_path();
            ctx.move_to(22.0, 86.0);
            ctx.line_to(78.0, 86.0);
            ctx.line_to(73.0, 72.0);
            ctx.line_to(82.0, 32.0);
            ctx.line_to(64.0, 48.0);
            ctx.line_to(66.0, 23.0);
            ctx.line_to(50.0, 45.0);
            ctx.line_to(34.0, 23.0);
            ctx.line_to(36.0, 48.0);
            ctx.line_to(18.0, 32.0);
            ctx.line_to(27.0, 72.0);
            ctx.close_path();
            ctx.fill();
            ctx.stroke();
            for (cx, cy) in [
                (18.0, 29.0),
                (34.0, 20.0),
                (50.0, 18.0),
                (66.0, 20.0),
                (82.0, 29.0),
            ] {
                ctx.begin_path();
                let _ = ctx.arc(cx, cy, 4.3, 0.0, TAU);
                ctx.fill();
                ctx.stroke();
            }
            ctx.begin_path();
            ctx.move_to(27.0, 75.0);
            ctx.line_to(73.0, 75.0);
            ctx.stroke();
        }
        'k' => {
            // Cross finial + royal crown + base
            ctx.begin_path();
            ctx.move_to(50.0, 10.0);
            ctx.line_to(50.0, 29.0);
            ctx.move_to(40.0, 18.0);
            ctx.line_to(60.0, 18.0);
            ctx.set_line_width(4.5);
            ctx.stroke();
            ctx.set_line_width(if is_white { 3.4 } else { 3.0 });

            ctx.begin_path();
            ctx.move_to(22.0, 86.0);
            ctx.line_to(78.0, 86.0);
            ctx.line_to(74.0, 72.0);
            ctx.line_to(80.0, 44.0);
            ctx.line_to(68.0, 30.0);
            ctx.line_to(55.0, 33.0);
            ctx.line_to(50.0, 42.0);
            ctx.line_to(45.0, 33.0);
            ctx.line_to(32.0, 30.0);
            ctx.line_to(20.0, 44.0);
            ctx.line_to(26.0, 72.0);
            ctx.close_path();
            ctx.fill();
            ctx.stroke();
            ctx.begin_path();
            ctx.move_to(27.0, 75.0);
            ctx.line_to(73.0, 75.0);
            ctx.stroke();
        }
        _ => {}
    }

    ctx.restore();
}
