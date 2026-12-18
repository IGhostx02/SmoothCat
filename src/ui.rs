//! The settings window, drawn after the "Smooth Scroll settings redesign v2" canvas
//! (Night background, boxed header, cue L: drifting sparkles and the "Feel the glide" page).
//! Everything is painted by hand at the design's 480 x 720 point size.

use super::*;
use eframe::egui::{pos2, vec2, Align2, FontFamily, FontId, Id, Pos2, Rect, Sense, Shape, Ui};
use egui::epaint::{Mesh, Shadow};
use std::sync::atomic::Ordering::Relaxed;
use crate::update::{self, Upd, REPO, VERSION};

// ---------- palette (Night) ----------

const fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
/// CSS rgba(). Premultiplied in gamma space like a browser: egui's from_rgba_unmultiplied
/// does it in linear space, which makes translucent white several times brighter.
fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    let m = |c: u8| (c as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(m(r), m(g), m(b), (a * 255.0).round() as u8)
}
fn unmul(c: Color32) -> [f32; 4] {
    let a = c.a() as f32;
    let u = |v: u8| if a > 0.0 { v as f32 * 255.0 / a } else { 0.0 };
    [u(c.r()), u(c.g()), u(c.b()), a]
}
const TEXT: Color32 = hex(0xF5F2FF);
const MUTED: Color32 = hex(0xB6ADDE);
const ACCENT: Color32 = hex(0xC8BCFF);
const PINK: Color32 = hex(0xF2B6D0);
const TAG: Color32 = hex(0x46304F);
const TAG_TEXT: Color32 = hex(0xF7C9DD);
const SEL: Color32 = hex(0x3A2F6A);
const MENU: Color32 = hex(0x2D2650);
const PAGE: Color32 = hex(0x2E2754);
const BAR: Color32 = hex(0x463E7C);
const BAR_STRONG: Color32 = hex(0x9B8CF5);
const KNOB_OFF: Color32 = hex(0xCFC7F2);
const WARN_BG: Color32 = hex(0x3D3124);
const WARN_TEXT: Color32 = hex(0xF6D28F);
const BRAND: [(f32, Color32); 2] = [(0.0, hex(0x7F71F1)), (1.0, hex(0x6E63E8))];
fn line_c() -> Color32 { rgba(200, 188, 255, 0.10) }
fn ctrl() -> Color32 { rgba(255, 255, 255, 0.06) }
fn rail() -> Color32 { rgba(255, 255, 255, 0.12) }
fn btn_c() -> Color32 { rgba(255, 255, 255, 0.09) }
fn card_c() -> Color32 { rgba(52, 43, 98, 0.52) } // the glass gradient averaged, for flat surfaces
/// The cards' glass: linear-gradient(145deg, rgba(70,58,130,.40), rgba(30,25,58,.46)).
fn glass(r: Rect) -> impl Fn(Pos2) -> Color32 {
    let s = [(0.0, rgba(70, 58, 130, 0.34)), (1.0, rgba(30, 25, 58, 0.46))];
    move |q| lin(r, 145.0, &s, q)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let (a, b) = (unmul(a), unmul(b));
    let f = |i: usize| (a[i] + (b[i] - a[i]) * t).round().clamp(0.0, 255.0) as u8;
    rgba(f(0), f(1), f(2), f(3) as f32 / 255.0)
}
fn stops(s: &[(f32, Color32)], t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    for w in s.windows(2) {
        if t <= w[1].0 {
            return mix(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0).max(1e-6));
        }
    }
    s[s.len() - 1].1
}
/// CSS `linear-gradient(<deg>, stops)` over `r`, sampled at `p`.
fn lin(r: Rect, deg: f32, s: &[(f32, Color32)], p: Pos2) -> Color32 {
    let a = deg.to_radians();
    let d = vec2(a.sin(), -a.cos());
    let len = (r.width() * a.sin()).abs() + (r.height() * a.cos()).abs();
    stops(s, (p - r.center()).dot(d) / len + 0.5)
}

/// The Night background: a 160deg base with five soft radial tints (bottom layer first).
fn night(r: Rect, p: Pos2) -> Color32 {
    const RADIALS: [(f32, f32, f32, f32, [u8; 3], f32, f32); 5] = [
        (0.70, 0.40, 0.14, 0.00, [255, 143, 200], 0.20, 0.72),
        (0.64, 0.42, 0.66, 0.22, [155, 140, 245], 0.30, 0.72),
        (0.70, 0.52, 1.06, 0.60, [110, 150, 255], 0.24, 0.72),
        (0.60, 0.44, -0.06, 0.76, [216, 197, 255], 0.12, 0.72),
        (0.46, 0.10, 0.34, 0.57, [255, 255, 255], 0.06, 1.00),
    ];
    let b = lin(r, 160.0, &[(0.0, hex(0x211A3E)), (0.48, hex(0x1A1533)), (1.0, hex(0x161B3A))], p);
    let mut c = [b.r() as f32, b.g() as f32, b.b() as f32];
    for &(w, h, x, y, col, a, end) in RADIALS.iter().rev() {
        let (cx, cy) = (r.left() + x * r.width(), r.top() + y * r.height());
        let d = (((p.x - cx) / (w * r.width())).powi(2) + ((p.y - cy) / (h * r.height())).powi(2)).sqrt();
        let k = a * (1.0 - d / end).max(0.0);
        for i in 0..3 {
            c[i] += (col[i] as f32 - c[i]) * k;
        }
    }
    Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)
}

// ---------- painting helpers ----------

fn fnt(size: f32, fam: &str) -> FontId {
    // Fraunces is cut at the optical sizes the design's `font-optical-sizing: auto` lands on
    let fam = match fam {
        "serif" if size < 22.0 => "serif19",
        "serif" if size < 32.0 => "serif26",
        "serif" => "serif38",
        f => f,
    };
    FontId::new(size, FontFamily::Name(fam.into()))
}

fn grid_fill(p: &egui::Painter, r: Rect, nx: usize, ny: usize, f: impl Fn(Pos2) -> Color32) {
    let mut m = Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let q = pos2(r.left() + r.width() * i as f32 / nx as f32, r.top() + r.height() * j as f32 / ny as f32);
            m.colored_vertex(q, f(q));
        }
    }
    let w = nx as u32 + 1;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let a = j * w + i;
            m.add_triangle(a, a + 1, a + w);
            m.add_triangle(a + 1, a + w + 1, a + w);
        }
    }
    p.add(Shape::mesh(m));
}

fn rr_pts(r: Rect, rad: f32) -> Vec<Pos2> {
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut v = Vec::with_capacity(40);
    for (cx, cy, a0) in [(r.right() - rad, r.bottom() - rad, 0.0f32), (r.left() + rad, r.bottom() - rad, 90.0), (r.left() + rad, r.top() + rad, 180.0), (r.right() - rad, r.top() + rad, 270.0)] {
        for i in 0..=8 {
            let a = (a0 + 90.0 * i as f32 / 8.0).to_radians();
            v.push(pos2(cx + rad * a.cos(), cy + rad * a.sin()));
        }
    }
    v
}

/// Rounded rect filled with a colour function, with a half-pixel feathered (anti-aliased) edge
/// like the rest of egui's shapes. (`_opaque` is kept so call sites read the same.)
fn grad_rr(p: &egui::Painter, r: Rect, rad: f32, _opaque: bool, f: impl Fn(Pos2) -> Color32) {
    p.add(Shape::mesh(grad_mesh(p.ctx().pixels_per_point(), r, rad, f)));
}

fn grad_mesh(ppp: f32, r: Rect, rad: f32, f: impl Fn(Pos2) -> Color32) -> Mesh {
    let feather = 0.5 / ppp;
    let inner = rr_pts(r.shrink(feather), (rad - feather).max(0.0));
    let outer = rr_pts(r.expand(feather), rad + feather);
    let mut m = Mesh::default();
    m.colored_vertex(r.center(), f(r.center()));
    for &q in &inner {
        m.colored_vertex(q, f(q));
    }
    for &q in &outer {
        m.colored_vertex(q, Color32::TRANSPARENT);
    }
    let n = inner.len() as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(0, 1 + i, 1 + j);
        m.add_triangle(1 + i, 1 + n + i, 1 + j);
        m.add_triangle(1 + j, 1 + n + i, 1 + n + j);
    }
    m
}

/// The prototype's selection outline: a 1.5 px ring in linear-gradient(120deg, #F2B6D0, #9B8CF5 55%, #6E63E8),
/// drawn over the fill without changing it. Feathered on both edges.
fn selection_ring(p: &egui::Painter, r: Rect, rad: f32) {
    gradient_ring(p, r, rad, 1.0);
}

/// The selection ring's gradient at a given strength (`a` 0..1).
fn gradient_ring(p: &egui::Painter, r: Rect, rad: f32, a: f32) {
    let s = [(0.0, hex(0xF2B6D0)), (0.55, hex(0x9B8CF5)), (1.0, hex(0x6E63E8))];
    let f = |q: Pos2| lin(r, 120.0, &s, q).gamma_multiply(a);
    let (w, fe) = (1.5, 0.5 / p.ctx().pixels_per_point());
    let rings = [(-fe, false), (fe, true), (w - fe, true), (w + fe, false)].map(|(d, on)| (rr_pts(r.shrink(d), (rad - d).max(0.0)), on));
    let n = rings[0].0.len() as u32;
    let mut m = Mesh::default();
    for (pts, on) in &rings {
        for &q in pts {
            m.colored_vertex(q, if *on { f(q) } else { Color32::TRANSPARENT });
        }
    }
    for k in 0..3u32 {
        for i in 0..n {
            let (a, b) = (k * n + i, k * n + (i + 1) % n);
            m.add_triangle(a, b, a + n);
            m.add_triangle(b, b + n, a + n);
        }
    }
    p.add(Shape::mesh(m));
}

/// The update ring: 1.5 px, pink > violet > deep violet > pink (seamless), sliding along the
/// outline; `t` 0..1 is one full tile. Feathered like gradient_ring.
fn flow_ring(p: &egui::Painter, r: Rect, rad: f32, t: f32) {
    let s = [(0.0, PINK), (1.0 / 3.0, hex(0x9B8CF5)), (2.0 / 3.0, hex(0x6E63E8)), (1.0, PINK)];
    let (w, fe) = (1.5, 0.5 / p.ctx().pixels_per_point());
    let raw = [(-fe, false), (fe, true), (w - fe, true), (w + fe, false)].map(|(d, on)| (rr_pts(r.shrink(d), (rad - d).max(0.0)), on));
    // the straight edges are single segments: cut every segment into ~6 pt pieces so the colours can vary along them
    let n0 = raw[0].0.len();
    let ks: Vec<usize> = (0..n0).map(|i| ((raw[0].0[(i + 1) % n0] - raw[0].0[i]).length() / 6.0).ceil().max(1.0) as usize).collect();
    let dense = |pts: &[Pos2]| -> Vec<Pos2> {
        let mut v = Vec::new();
        for i in 0..n0 {
            for j in 0..ks[i] {
                v.push(pts[i].lerp(pts[(i + 1) % n0], j as f32 / ks[i] as f32));
            }
        }
        v
    };
    let rings: Vec<(Vec<Pos2>, bool)> = raw.iter().map(|(pts, on)| (dense(pts.as_slice()), *on)).collect();
    let base = &rings[0].0;
    let n = base.len();
    let mut u = vec![0.0f32; n];
    for i in 1..n {
        u[i] = u[i - 1] + (base[i] - base[i - 1]).length();
    }
    let total = u[n - 1] + (base[0] - base[n - 1]).length();
    let mut m = Mesh::default();
    for (pts, on) in &rings {
        for (i, &q) in pts.iter().enumerate() {
            m.colored_vertex(q, if *on { stops(&s, (u[i] / total - t).rem_euclid(1.0)) } else { Color32::TRANSPARENT });
        }
    }
    let n = n as u32;
    for k in 0..3u32 {
        for i in 0..n {
            let (a, b) = (k * n + i, k * n + (i + 1) % n);
            m.add_triangle(a, b, a + n);
            m.add_triangle(b, b + n, a + n);
        }
    }
    p.add(Shape::mesh(m));
}

/// A texture drawn in a circle (the error cat in the update card).
fn round_image(p: &egui::Painter, tex: egui::TextureId, c: Pos2, r: f32) {
    let mut m = Mesh::with_texture(tex);
    let v = |pos: Pos2, uv: Pos2| egui::epaint::Vertex { pos, uv, color: Color32::WHITE };
    m.vertices.push(v(c, pos2(0.5, 0.5)));
    for i in 0..=48 {
        let a = i as f32 / 48.0 * std::f32::consts::TAU;
        m.vertices.push(v(c + vec2(a.cos(), a.sin()) * r, pos2(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin())));
    }
    for i in 0..48 {
        m.add_triangle(0, 1 + i, 2 + i);
    }
    p.add(Shape::mesh(m));
}

fn chevron_right(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.6_f32, col);
    p.line_segment([c + vec2(-1.8, -3.8), c + vec2(1.8, 0.0)], st);
    p.line_segment([c + vec2(1.8, 0.0), c + vec2(-1.8, 3.8)], st);
}

/// The external-link arrow on the About page's link rows.
fn ext_arrow(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.4_f32, col);
    p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], st);
    p.line_segment([c + vec2(-1.0, -3.5), c + vec2(3.5, -3.5)], st);
    p.line_segment([c + vec2(3.5, -3.5), c + vec2(3.5, 1.0)], st);
}

/// Down arrow over a base line: the download glyph inside the About card (points DOWN on purpose;
/// the one beside the System tab points up).
fn download_glyph(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.7_f32, col);
    p.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 2.5)], st);
    p.line_segment([c + vec2(-3.8, -1.2), c + vec2(0.0, 2.6)], st);
    p.line_segment([c + vec2(0.0, 2.6), c + vec2(3.8, -1.2)], st);
    p.line_segment([c + vec2(-5.0, 6.0), c + vec2(5.0, 6.0)], st);
}

fn open_url(url: &str) {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (op, file) = (w("open"), w(url));
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
}

/// CSS cubic-bezier(x1, y1, x2, y2) easing, solved for x by Newton steps.
fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let c = |a: f32, b: f32, t: f32| 3.0 * a * t * (1.0 - t).powi(2) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let dc = |a: f32, b: f32, t: f32| 3.0 * a * (1.0 - t).powi(2) + 6.0 * (b - a) * t * (1.0 - t) + 3.0 * (1.0 - b) * t * t;
    let mut t = x;
    for _ in 0..8 {
        let d = dc(x1, x2, t);
        if d.abs() < 1e-5 {
            break;
        }
        t = (t - (c(x1, x2, t) - x) / d).clamp(0.0, 1.0);
    }
    c(y1, y2, t)
}
const GLIDE: (f32, f32, f32, f32) = (0.32, 0.72, 0.0, 1.0); // the prototype's pill curve
const EASE: (f32, f32, f32, f32) = (0.25, 0.1, 0.25, 1.0); // CSS `ease`

/// Like egui's animate_value_with_time, but with a CSS easing curve instead of a straight line.
/// Changing the target mid-way restarts from where it is now, so it never jumps.
fn ease_to(ctx: &egui::Context, id: Id, target: f32, secs: f32, curve: (f32, f32, f32, f32)) -> f32 {
    let now = ctx.input(|i| i.time);
    let (from, to, start) = ctx.data(|d| d.get_temp::<(f32, f32, f64)>(id)).unwrap_or((target, target, 0.0));
    let at = |t: f64| from + (to - from) * bezier(curve.0, curve.1, curve.2, curve.3, ((t - start) as f32 / secs).clamp(0.0, 1.0));
    let cur = at(now);
    if (to - target).abs() > 1e-4 {
        ctx.data_mut(|d| d.insert_temp(id, (cur, target, now)));
        ctx.request_repaint();
        return cur;
    }
    if now - start < secs as f64 {
        ctx.request_repaint();
    }
    cur
}

/// 0..1 that eases toward 1 while `on`.
fn ease_bool(ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
    ease_to(ctx, id, on as u8 as f32, secs, EASE)
}

/// The prototype's press feel: shrink to 97% while held (120 ms).
fn pressed_rect(ui: &Ui, resp: &egui::Response, r: Rect) -> Rect {
    let t = ease_to(ui.ctx(), resp.id.with("press"), resp.is_pointer_button_down_on() as u8 as f32, 0.12, (0.2, 0.8, 0.2, 1.0));
    Rect::from_center_size(r.center(), r.size() * (1.0 - 0.03 * t))
}

fn brand_rr(p: &egui::Painter, r: Rect, rad: f32) {
    grad_rr(p, r, rad, true, |q| lin(r, 135.0, &BRAND, q));
}

fn shadow(p: &egui::Painter, r: Rect, rad: f32, y: f32, blur: f32, c: Color32) {
    p.add(Shadow { offset: vec2(0.0, y), blur, spread: 0.0, color: c }.as_shape(r, rad));
}

/// Fills the corners outside a rounded rect with `bg`, so square-clipped content looks rounded.
fn corner_mask(p: &egui::Painter, r: Rect, rad: f32, bg: impl Fn(Pos2) -> Color32) {
    for (corner, c, a0) in [
        (r.right_bottom(), pos2(r.right() - rad, r.bottom() - rad), 0.0f32),
        (r.left_bottom(), pos2(r.left() + rad, r.bottom() - rad), 90.0),
        (r.left_top(), pos2(r.left() + rad, r.top() + rad), 180.0),
        (r.right_top(), pos2(r.right() - rad, r.top() + rad), 270.0),
    ] {
        let mut m = Mesh::default();
        m.colored_vertex(corner, bg(corner));
        for i in 0..=10 {
            let a = (a0 + 90.0 * i as f32 / 10.0).to_radians();
            let q = c + vec2(a.cos(), a.sin()) * rad;
            m.colored_vertex(q, bg(q));
        }
        for i in 1..=10u32 {
            m.add_triangle(0, i, i + 1);
        }
        p.add(Shape::mesh(m));
    }
}

/// The design's four-point sparkle (`M0 -1Q0 0 1 0…`): concave sides, fan-filled from the centre,
/// with a one-pixel feathered rim so small ones stay smooth instead of jagged.
fn star(p: &egui::Painter, c: Pos2, r: f32, rot_deg: f32, col: Color32) {
    star_f(p, c, r, rot_deg, col, 1.0 / p.ctx().pixels_per_point());
}

/// `star` with a chosen rim width: one physical pixel for the shape itself, a few points for a
/// shape-following glow (the design's `drop-shadow(0 0 3px …)`).
fn star_f(p: &egui::Painter, c: Pos2, r: f32, rot_deg: f32, col: Color32, fe: f32) {
    let tips = [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)];
    let (s, co) = rot_deg.to_radians().sin_cos();
    let mut pts = Vec::with_capacity(64);
    for k in 0..4 {
        let (a, b) = (tips[k], tips[(k + 1) % 4]);
        for i in 0..16 {
            let t = i as f32 / 16.0;
            let q = a * (1.0 - t) * (1.0 - t) + b * t * t;
            pts.push(c + vec2(q.x * co - q.y * s, q.x * s + q.y * co) * r);
        }
    }
    let n = pts.len();
    let mut m = Mesh::default();
    // Bright core, softer arms: a flat fill reads as a sticker, this reads as light.
    m.colored_vertex(c, col);
    for &q in &pts {
        m.colored_vertex(q, col.gamma_multiply(1.0 - 0.35 * ((q - c).length() / r).min(1.0)));
    }
    for i in 0..n {
        // outward normal from the neighbours (the shape is star-convex, so this is outward)
        let d = pts[(i + 1) % n] - pts[(i + n - 1) % n];
        let mut nrm = vec2(d.y, -d.x).normalized();
        if nrm.dot(pts[i] - c) < 0.0 {
            nrm = -nrm;
        }
        m.colored_vertex(pts[i] + nrm * fe, Color32::TRANSPARENT);
    }
    let n = n as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(0, 1 + i, 1 + j);
        m.add_triangle(1 + i, 1 + n + i, 1 + j);
        m.add_triangle(1 + j, 1 + n + i, 1 + n + j);
    }
    p.add(Shape::mesh(m));
}

fn cubic(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    (p0.to_vec2() * u * u * u + p1.to_vec2() * 3.0 * u * u * t + p2.to_vec2() * 3.0 * u * t * t + p3.to_vec2() * t * t * t).to_pos2()
}

/// A vertical strip between a sampled curve and `edge(x)`, coloured by `col(y)`.
fn strip(p: &egui::Painter, curve: &[Pos2], edge: impl Fn(f32) -> f32, col: impl Fn(f32) -> Color32) {
    let mut m = Mesh::default();
    for q in curve {
        let e = edge(q.x);
        m.colored_vertex(*q, col(q.y));
        m.colored_vertex(pos2(q.x, e), col(e));
    }
    for i in 0..curve.len().saturating_sub(1) as u32 {
        let a = i * 2;
        m.add_triangle(a, a + 1, a + 2);
        m.add_triangle(a + 1, a + 3, a + 2);
    }
    p.add(Shape::mesh(m));
}

fn sample(segs: &[[Pos2; 4]], o: Vec2, s: f32) -> Vec<Pos2> {
    let mut v = Vec::new();
    for g in segs {
        for i in 0..=24 {
            v.push(o.to_pos2() + cubic(g[0], g[1], g[2], g[3], i as f32 / 24.0).to_vec2() * s);
        }
    }
    v
}

/// Top/bottom of a rounded rect at column `x`.
fn rr_span(r: Rect, rad: f32, x: f32) -> (f32, f32) {
    let dx = (r.left() + rad - x).max(x - (r.right() - rad)).max(0.0).min(rad);
    let dy = rad - (rad * rad - dx * dx).max(0.0).sqrt();
    (r.top() + dy, r.bottom() - dy)
}

fn expand_glyph(p: &egui::Painter, c: Pos2, s: f32, col: Color32) {
    let k = s / 12.0;
    let st = Stroke::new(1.5 * k.max(1.0), col);
    let q = |x: f32, y: f32| c + vec2(x - 6.0, y - 6.0) * k;
    p.line_segment([q(7.5, 1.5), q(10.5, 1.5)], st);
    p.line_segment([q(10.5, 1.5), q(10.5, 4.5)], st);
    p.line_segment([q(10.5, 1.5), q(6.8, 5.2)], st);
    p.line_segment([q(4.5, 10.5), q(1.5, 10.5)], st);
    p.line_segment([q(1.5, 10.5), q(1.5, 7.5)], st);
    p.line_segment([q(1.5, 10.5), q(5.2, 6.8)], st);
}

fn chevron(p: &egui::Painter, c: Pos2, dir: f32, col: Color32, w: f32) {
    // dir 1 = down, -1 = left
    let st = Stroke::new(w, col);
    if dir > 0.0 {
        p.line_segment([c + vec2(-3.5, -1.5), c + vec2(0.0, 2.0)], st);
        p.line_segment([c + vec2(0.0, 2.0), c + vec2(3.5, -1.5)], st);
    } else {
        p.line_segment([c + vec2(2.0, -5.0), c + vec2(-3.0, 0.0)], st);
        p.line_segment([c + vec2(-3.0, 0.0), c + vec2(2.0, 5.0)], st);
    }
}

fn check(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.8_f32, col);
    p.line_segment([c + vec2(-4.0, 0.2), c + vec2(-1.2, 3.0)], st);
    p.line_segment([c + vec2(-1.2, 3.0), c + vec2(4.0, -2.6)], st);
}

// ---------- widgets ----------

fn alloc(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover()).0
}

/// A glass card around `body`; the background is set once the content's height is known.
fn card<R>(ui: &mut Ui, m: egui::Margin, body: impl FnOnce(&mut Ui) -> R) -> R {
    card_r(ui, m, body).0
}

fn card_r<R>(ui: &mut Ui, m: egui::Margin, body: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    let idx = ui.painter().add(Shape::Noop);
    let ir = egui::Frame::none().inner_margin(m).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        body(ui)
    });
    let r = ir.response.rect;
    let sh: Shape = Shadow { offset: vec2(0.0, 8.0), blur: 22.0, spread: 0.0, color: rgba(4, 2, 16, 0.16) }.as_shape(r, 12.0).into();
    let body = Shape::mesh(grad_mesh(ui.ctx().pixels_per_point(), r, 12.0, glass(r)));
    ui.painter().set(idx, Shape::Vec(vec![sh, body]));
    (ir.inner, r)
}

fn sep(p: &egui::Painter, r: Rect) {
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, line_c()));
}

/// Label (14 semibold) over a muted description (12), vertically centred on `cy`.
/// Returns the label's right edge (for the changed-from-Default dot).
fn label_desc(p: &egui::Painter, x: f32, cy: f32, w: f32, label: &str, desc: &str) -> f32 {
    let g = p.layout(desc.into(), fnt(12.0, "reg"), MUTED, w);
    let h = 18.0 + g.size().y;
    let top = cy - h / 2.0;
    let lr = p.text(pos2(x, top + 9.0), Align2::LEFT_CENTER, label, fnt(14.0, "semi"), TEXT);
    p.galley(pos2(x, top + 18.0), g, MUTED);
    lr.right()
}

fn desc_height(ui: &Ui, desc: &str, w: f32) -> f32 {
    18.0 + ui.fonts(|f| f.layout(desc.into(), fnt(12.0, "reg"), MUTED, w).size().y)
}

fn switch(ui: &mut Ui, r: Rect, on: &mut bool) -> bool {
    let resp = ui.interact(r, ui.id().with(("sw", r.min.x as i32, r.min.y as i32)), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let t = ease_bool(ui.ctx(), resp.id, *on, 0.2);
    let p = ui.painter();
    p.rect_filled(r, 12.0, rail());
    if t > 0.0 {
        grad_rr(p, r, 12.0, false, |q| lin(r, 135.0, &BRAND, q).gamma_multiply(t));
    }
    let x = egui::lerp((r.left() + 12.0)..=(r.right() - 12.0), t);
    let kc = pos2(x, r.center().y);
    shadow(p, Rect::from_center_size(kc, vec2(20.0, 20.0)), 10.0, 1.0, 4.0, rgba(20, 10, 70, 0.3));
    p.circle_filled(kc, 10.0, mix(KNOB_OFF, Color32::WHITE, t));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn slider(ui: &mut Ui, r: Rect, v: &mut f32, lo: f32, hi: f32) {
    let resp = ui.interact(r.expand2(vec2(0.0, 6.0)), ui.id().with(("sl", r.min.x as i32, r.min.y as i32)), Sense::click_and_drag());
    if resp.is_pointer_button_down_on() {
        if let Some(pt) = resp.interact_pointer_pos() {
            let f = ((pt.x - r.left() - 9.0) / (r.width() - 18.0)).clamp(0.0, 1.0);
            *v = (lo + f * (hi - lo)).round();
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let f = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
    let p = ui.painter();
    let cy = r.center().y;
    let railr = Rect::from_min_max(pos2(r.left(), cy - 3.0), pos2(r.right(), cy + 3.0));
    p.rect_filled(railr, 3.0, rail());
    let fill = Rect::from_min_max(railr.min, pos2(r.left() + (r.width() - 18.0) * f + 9.0, railr.bottom()));
    grad_rr(p, fill, 3.0, true, |q| lin(fill, 90.0, &[(0.0, hex(0xB3A8FB)), (1.0, hex(0x7A6DF0))], q));
    let kc = pos2(r.left() + 9.0 + (r.width() - 18.0) * f, cy);
    shadow(p, Rect::from_center_size(kc, vec2(18.0, 18.0)), 9.0, 1.0, 5.0, rgba(30, 20, 90, 0.35));
    p.circle_filled(kc, 9.0, Color32::WHITE);
}

fn hover_tint(ui: &Ui, resp: &egui::Response, r: Rect, rad: f32) {
    if resp.hovered() {
        ui.painter().rect_filled(r, rad, rgba(255, 255, 255, if resp.is_pointer_button_down_on() { 0.02 } else { 0.06 }));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

fn primary(ui: &mut Ui, r: Rect, label: &str, size: f32) -> bool {
    let resp = ui.interact(r, ui.id().with(("pr", label, r.min.x as i32, r.min.y as i32)), Sense::click());
    let r = pressed_rect(ui, &resp, r);
    let p = ui.painter();
    let rad = if r.height() >= 40.0 { r.height() / 2.0 } else { 11.0 };
    shadow(p, r, rad, 3.0, 10.0, rgba(90, 76, 220, 0.28));
    brand_rr(p, r, rad);
    hover_tint(ui, &resp, r, rad);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, fnt(size, "semi"), Color32::WHITE);
    resp.clicked()
}

fn plain(ui: &mut Ui, r: Rect, label: &str) -> bool {
    let resp = ui.interact(r, ui.id().with(("pl", label, r.min.x as i32, r.min.y as i32)), Sense::click());
    let r = pressed_rect(ui, &resp, r);
    ui.painter().rect_filled(r, 11.0, btn_c());
    hover_tint(ui, &resp, r, 11.0);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, fnt(13.0, "semi"), TEXT);
    resp.clicked()
}

fn text_w(ui: &Ui, s: &str, f: FontId) -> f32 {
    ui.fonts(|fo| fo.layout_no_wrap(s.into(), f, TEXT).size().x)
}

/// Segmented control with a sliding gradient pill; `sel = None` hides the pill (custom values).
fn segmented(ui: &mut Ui, r: Rect, labels: &[&str], sel: Option<usize>, last: &mut usize, size: f32) -> Option<usize> {
    let n = labels.len() as f32;
    let pad = 4.0;
    let w = (r.width() - pad * 2.0 - 2.0 * (n - 1.0)) / n;
    let p = ui.painter().clone();
    p.rect_filled(r, if r.height() > 38.0 { 13.0 } else { 11.0 }, ctrl());
    if let Some(s) = sel {
        *last = s;
    }
    let id = ui.id().with(("seg", r.min.y as i32));
    let op = ease_bool(ui.ctx(), id.with("op"), sel.is_some(), 0.2);
    if sel.is_some() && op < 0.02 {
        // coming back from Custom: the pill fades in where it lands instead of gliding there
        ui.ctx().data_mut(|d| d.insert_temp(id, (*last as f32, *last as f32, 0.0f64)));
    }
    let x = ease_to(ui.ctx(), id, *last as f32, 0.26, GLIDE);
    let pr = Rect::from_min_size(pos2(r.left() + pad + x * (w + 2.0), r.top() + pad), vec2(w, r.height() - pad * 2.0));
    if op > 0.0 {
        shadow(&p, pr, 9.0, 3.0, 10.0, rgba(90, 76, 220, 0.30 * op));
        grad_rr(&p, pr, if r.height() > 38.0 { 9.0 } else { 8.0 }, false, |q| lin(pr, 135.0, &BRAND, q).gamma_multiply(op));
    }
    let mut out = None;
    for (i, l) in labels.iter().enumerate() {
        let cr = Rect::from_min_size(pos2(r.left() + pad + i as f32 * (w + 2.0), r.top() + pad), vec2(w, r.height() - pad * 2.0));
        let resp = ui.interact(cr, id.with(i), Sense::click());
        if resp.clicked() {
            out = Some(i);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let on = sel == Some(i);
        p.text(cr.center(), Align2::CENTER_CENTER, *l, fnt(size, "semi"), if on { mix(MUTED, Color32::WHITE, op) } else { MUTED });
    }
    out
}

// ---------- the motion settings ----------

struct Spec {
    label: &'static str,
    desc: &'static str,
    lo: f32,
    hi: f32,
    unit: &'static str,
    hints: [(&'static str, &'static str, f32); 2],
}
const SPECS: [Spec; 5] = [
    Spec { label: "Distance per notch", desc: "How far one wheel click moves", lo: 20.0, hi: 600.0, unit: " px", hints: [("Moves too far per click", "Lower distance", -1.0), ("Feels slow across a page", "Raise distance", 1.0)] },
    Spec { label: "Glide length", desc: "How long each glide lasts", lo: 50.0, hi: 1000.0, unit: " ms", hints: [("Feels choppy", "Lengthen glide", 1.0), ("Feels floaty or late", "Shorten glide", -1.0)] },
    Spec { label: "Speed-up window", desc: "Quick clicks within this gap", lo: 0.0, hi: 200.0, unit: " ms", hints: [("Speeds up too easily", "Shorten window", -1.0), ("Fast clicks don't add up", "Lengthen window", 1.0)] },
    Spec { label: "Max speed-up", desc: "Top boost for fast flicks", lo: 1.0, hi: 20.0, unit: "×", hints: [("Flicks overshoot", "Lower max speed-up", -1.0), ("Flicks feel timid", "Raise max speed-up", 1.0)] },
    Spec { label: "Coast", desc: "How long it drifts to a stop", lo: 1.0, hi: 10.0, unit: "×", hints: [("Hard to stop exactly", "Lower coast", -1.0), ("Stops too soon", "Raise coast", 1.0)] },
];
const PRESETS: [(&str, [f32; 5]); 3] = [
    ("Gentle", [100.0, 480.0, 60.0, 4.0, 4.0]),
    ("Default", [120.0, 320.0, 70.0, 7.0, 3.0]),
    ("Snappy", [150.0, 180.0, 50.0, 10.0, 2.0]),
];

fn field(s: &mut Settings, k: usize) -> &mut f32 {
    match k {
        0 => &mut s.step_size,
        1 => &mut s.animation_ms,
        2 => &mut s.accel_delta_ms,
        3 => &mut s.accel_max,
        _ => &mut s.tail_head_ratio,
    }
}
fn vals(s: &Settings) -> [f32; 5] {
    [s.step_size, s.animation_ms, s.accel_delta_ms, s.accel_max, s.tail_head_ratio]
}
fn preset_of(v: [f32; 5]) -> Option<usize> {
    PRESETS.iter().position(|(_, p)| p.iter().zip(v).all(|(a, b)| (a - b).abs() < 0.5))
}

// ---------- sparkles ----------

#[derive(Clone, Copy)]
enum Kind {
    Back,   // behind the cards, drifts across the window and wraps
    Front,  // over the cards, same drift
    Header, // wanders inside the header card, never leaves it
}
struct Star {
    kind: Kind,
    home: Pos2,
    r: f32,
    col: Color32,
    op: f32,
    vel: Vec2,
    spin: f32,
    off: Vec2,
    rot: f32,
    heading: f32,
    speed: f32,
    w: [f32; 4], // turn frequencies and phases (header)
}

fn make_stars() -> Vec<Star> {
    let (c1, c2, c3) = (Color32::from_rgb(244, 240, 255), PINK, ACCENT); // white with a lavender breath, never pure #FFF
    let mut seed = 0x2545_F491u32;
    let mut rnd = move |a: f32, b: f32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        a + (seed as f32 / u32::MAX as f32) * (b - a)
    };
    let back: [(f32, f32, f32, Color32, f32); 10] = [
        (22., 100., 9., c1, 0.9), (44., 126., 5., c2, 0.8), (12., 150., 4., c3, 0.8), (452., 360., 8., c2, 0.85), (430., 392., 4., c1, 0.8),
        (466., 330., 4., c3, 0.8), (30., 560., 7., c3, 0.85), (14., 590., 4., c1, 0.8), (440., 640., 10., c1, 0.9), (462., 616., 5., c2, 0.85),
    ];
    let front: [(f32, f32, f32, Color32); 11] = [
        (9., 9., 6., c1), (471., 8., 5., c2), (6., 300., 4., c2), (474., 250., 5., c1), (8., 470., 5., c3), (473., 505., 4., c2),
        (350., 706., 6., c1), (380., 698., 3., c2), (397., 712., 4., c3), (9., 712., 5., c2), (472., 714., 5., c1),
    ];
    let header: [(f32, f32, f32, Color32, f32); 3] = [(338. + 12., 23. + 10., 9., c1, 0.9), (362. + 12., 45. + 10., 5., c1, 0.8), (366. + 12., 14. + 10., 5., c2, 0.9)];
    let mut v = Vec::new();
    let mut push = |kind, x: f32, y: f32, r: f32, col, op, rnd: &mut dyn FnMut(f32, f32) -> f32| {
        let ang = rnd(-std::f32::consts::PI * 0.32, std::f32::consts::PI * 0.32);
        let sp = rnd(3.2, 10.5) * 1.5 * (0.7 + (2.0 * r).min(20.0) / 20.0 * 0.6);
        v.push(Star {
            kind, home: pos2(x, y), r, col, op,
            vel: vec2(ang.cos() * sp + rnd(-1.1, 1.1), ang.sin() * sp + rnd(-1.1, 1.1)),
            spin: rnd(-1.2, 1.2), off: Vec2::ZERO, rot: 0.0,
            heading: rnd(0.0, std::f32::consts::TAU), speed: rnd(7.0, 11.0),
            w: [std::f32::consts::TAU / rnd(9.0, 17.0), std::f32::consts::TAU / rnd(21.0, 37.0), rnd(0.0, 6.28), rnd(0.0, 6.28)],
        });
    };
    for (x, y, r, c, o) in back {
        push(Kind::Back, x, y, r, c, o, &mut rnd);
    }
    for (x, y, r, c) in front {
        push(Kind::Front, x, y, r, c, 1.0, &mut rnd);
    }
    for (x, y, r, c, o) in header {
        push(Kind::Header, x, y, r, c, o, &mut rnd);
    }
    v
}

fn step_stars(stars: &mut [Star], dt: f32, t: f32) {
    for q in stars {
        match q.kind {
            Kind::Header => {
                // Constant slow speed, heading bends on its own; a soft wall turns it back inside the card.
                let (x0, x1, y0, y1, m) = (12.0 + 246.0, 12.0 + 392.0, 10.0 + 9.0, 10.0 + 55.0, 18.0);
                let p = q.home + q.off;
                let mut turn = 0.5 * (q.w[0] * t + q.w[2]).sin() + 0.3 * (q.w[1] * t + q.w[3]).sin();
                let pen = ((x0 + m - p.x) / m).max((p.x - (x1 - m)) / m).max((y0 + m - p.y) / m).max((p.y - (y1 - m)) / m).clamp(0.0, 1.0);
                if pen > 0.0 {
                    let d = ((y0 + y1) / 2.0 - p.y).atan2((x0 + x1) / 2.0 - p.x) - q.heading;
                    turn += d.sin().atan2(d.cos()) * 2.6 * pen * pen;
                }
                q.heading += turn * dt;
                q.off += vec2(q.heading.cos(), q.heading.sin()) * q.speed * dt;
            }
            _ => {
                q.off += q.vel * dt;
                let a = q.home + q.off;
                let pad = 14.0;
                if a.x > 480.0 + pad {
                    q.off.x = -pad - q.home.x;
                } else if a.x < -pad {
                    q.off.x = 480.0 + pad - q.home.x;
                }
                if a.y > 720.0 + pad {
                    q.off.y = -pad - q.home.y;
                } else if a.y < -pad {
                    q.off.y = 720.0 + pad - q.home.y;
                }
            }
        }
        q.rot += q.spin * dt;
    }
}

fn draw_stars(p: &egui::Painter, stars: &[Star], which: fn(Kind) -> bool, dim: f32) {
    for q in stars.iter().filter(|q| which(q.kind)) {
        let c = q.home + q.off;
        star(p, c, q.r, q.rot, q.col.gamma_multiply(q.op * dim));
    }
}

// ---------- the app ----------

/// A paragraph that opens with a big Fraunces letter in the accent colour, two lines tall, the
/// text wrapping beside it (the design's `float: left` drop cap).
fn drop_cap(ui: &mut Ui, cap: char, rest: &str) {
    let lh = 15.5 * 1.7;
    let w = ui.available_width();
    let capg = ui.painter().layout_no_wrap(cap.to_string(), fnt(54.0, "serif"), ACCENT);
    let indent = capg.size().x + 8.0;
    let layout = |t: &str, width: f32| {
        let fmt = egui::TextFormat { font_id: fnt(15.5, "reg"), color: TEXT, line_height: Some(lh), ..Default::default() };
        let mut job = egui::text::LayoutJob::single_section(t.to_owned(), fmt);
        job.wrap.max_width = width;
        ui.fonts(|f| f.layout_job(job))
    };
    // the first two lines go beside the letter, the rest is rewrapped at full width
    let narrow = layout(rest, w - indent);
    let n: usize = narrow.rows.iter().take(2).map(|r| r.char_count_including_newline()).sum();
    let at = rest.char_indices().nth(n).map_or(rest.len(), |(i, _)| i);
    let (head, tail) = rest.split_at(at);
    let head = layout(head, w - indent);
    let tail = layout(tail.trim_start(), w);
    let base = |g: &egui::Galley, row: usize| g.rows.get(row).and_then(|r| r.glyphs.first()).map_or(0.0, |gl| gl.pos.y);
    let lines = head.rows.len().max(2) as f32;
    let (r, _) = ui.allocate_exact_size(vec2(w, lines * lh + if tail.is_empty() { 0.0 } else { tail.size().y }), Sense::hover());
    let p = ui.painter();
    // letter's baseline on the second line's baseline
    p.galley(r.min + vec2(0.0, base(&head, 1).max(lh + base(&head, 0)) - base(&capg, 0)), capg, ACCENT);
    p.galley(r.min + vec2(indent, 0.0), head, TEXT);
    p.galley(r.min + vec2(0.0, lines * lh), tail, TEXT);
}

/// The Windows "Open" dialog, filtered to programs. Returns just the file name ("chrome.exe").
fn pick_exe() -> Option<String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let w = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let filter: Vec<u16> = [w("Programs (*.exe)"), vec![0], w("*.exe"), vec![0, 0]].concat();
    let title: Vec<u16> = w("Choose an app").into_iter().chain([0]).collect();
    let dir: Vec<u16> = w(r"C:\Program Files").into_iter().chain([0]).collect();
    let me: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 1024];
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = unsafe { FindWindowW(std::ptr::null(), me.as_ptr()) };
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.lpstrInitialDir = dir.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return None; // cancelled
    }
    let path = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]);
    crate::appicon::remember(path.clone().into());
    std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned())
}

/// The Try page's scrollbar: a slim lavender pill kept clear of the page's rounded corners.
/// It shows while the page moves or the pointer is near, fades out after, and can be dragged.
fn page_scrollbar<R>(ui: &Ui, p: &egui::Painter, page: Rect, out: egui::scroll_area::ScrollAreaOutput<R>) {
    let ctx = ui.ctx();
    let (off, cs, vh) = (out.state.offset.y, out.content_size.y, out.inner_rect.height());
    if cs <= vh + 1.0 {
        return;
    }
    let track = Rect::from_min_max(pos2(page.right() - 12.0, page.top() + 18.0), pos2(page.right() - 4.0, page.bottom() - 18.0));
    let len = (track.height() * vh / cs).max(36.0);
    let room = track.height() - len;
    let y = track.top() + room * (off / (cs - vh)).clamp(0.0, 1.0);
    let id = out.id.with("bar");
    let resp = ui.interact(track.expand2(vec2(4.0, 0.0)), id, Sense::click_and_drag());
    let mut st = out.state;
    if resp.dragged() && room > 0.0 {
        st.offset.y = (off + resp.drag_delta().y * (cs - vh) / room).clamp(0.0, cs - vh);
        st.store(ctx, out.id);
    } else if resp.clicked() {
        if let Some(q) = resp.interact_pointer_pos() {
            // click the track: jump there, like Windows' own scrollbars
            st.offset.y = (((q.y - track.top() - len / 2.0) / room.max(1.0)).clamp(0.0, 1.0)) * (cs - vh);
            st.store(ctx, out.id);
        }
    }
    // visible while moving (and 0.8 s after), while hovered or dragged
    let now = ctx.input(|i| i.time);
    let last = ctx.data_mut(|d| {
        let (lo, lt) = d.get_temp::<(f32, f64)>(id).unwrap_or((off, -10.0));
        let lt = if (lo - off).abs() > 0.5 { now } else { lt };
        d.insert_temp(id, (off, lt));
        lt
    });
    let near = resp.hovered() || resp.dragged();
    let show = ease_bool(ctx, id.with("show"), near || now - last < 0.8, 0.18);
    let wide = ease_bool(ctx, id.with("wide"), near, 0.12);
    if now - last < 0.8 {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    if show <= 0.0 {
        return;
    }
    let w = egui::lerp(3.0..=6.0, wide);
    let bar = Rect::from_min_size(pos2(track.right() - w, y), vec2(w, len));
    p.rect_filled(bar, w / 2.0, rgba(155, 140, 245, show * egui::lerp(0.55..=0.85, wide)));
}

/// The usual full-screen icon: four corner brackets, pointing out (enter) or in (`inward`, exit).
fn fs_icon(p: &egui::Painter, c: Pos2, inward: bool, col: Color32, size: f32) {
    let k = Stroke::new(1.3_f32, col);
    let (o, l) = (6.0 * size, 3.5 * size);
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let q = if inward { c + vec2(sx * (o - l), sy * (o - l)) } else { c + vec2(sx * o, sy * o) };
        let d = if inward { 1.0 } else { -1.0 }; // arms point outwards from an inner corner, or inwards from an outer one
        p.line_segment([q, q + vec2(d * sx * l, 0.0)], k);
        p.line_segment([q, q + vec2(0.0, d * sy * l)], k);
    }
}

/// Height of our own title bar, in points.
pub(crate) const TB: f32 = 32.0;

pub(crate) struct App {
    sel: Option<String>, // None = Default profile
    new_app: String,
    autostart: bool,
    _tray: Option<TrayIcon>, // must stay alive
    start_hidden: u8, // eframe force-shows the window after frame 1; hide it on frame 2
    recording: bool,  // waiting for a new hotkey combo
    tab: usize,
    menu_open: bool,
    try_open: bool,
    try_fresh: bool,
    sized_full: bool, // window currently set up for the resizable full view
    expanded: Option<[i32; 4]>, // full view filling the screen: the window rect to go back to
    big: egui::TextureHandle,
    small: egui::TextureHandle,
    surfer: egui::TextureHandle, // page-surfer cat, for the Try page
    // program icons by exe name; None = not found yet (retried every few seconds), at time t
    app_icons: std::cell::RefCell<std::collections::HashMap<String, (Option<egui::TextureHandle>, f64)>>,
    stars: Vec<Star>, // kept here so tab changes and redraws never reset them
    star_t: f32,
    last_time: f64,
    preset_last: usize,
    pv: (f32, f32, f64, bool), // preview offset: from, to, start time, hovering
    seen: Option<[f32; 5]>,    // settings the preview was last tried with
    about: bool,               // the About page is open
    quit_ask: bool,            // the footer is asking "really quit?"
    fake_keys: bool,           // SMOOTHCAT_FAKE_UPDATE=1: F9 steps through the update states
    cat: egui::TextureHandle,  // crying cat for the update error
}

/// The design's fonts, embedded: Figtree for the UI, Fraunces for the "Feel the glide" page
/// (both SIL OFL, cut by assets/make_fonts.py). Segoe UI backs them up for any missing glyph.
fn fonts(ctx: &egui::Context) {
    let mut d = egui::FontDefinitions::default();
    let mut fallback = d.families[&FontFamily::Proportional].clone();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        d.font_data.insert("segoe".into(), egui::FontData::from_owned(bytes));
        fallback.insert(0, "segoe".into());
    }
    let embedded: [(&str, &'static [u8]); 7] = [
        ("reg", include_bytes!("../assets/fonts/Figtree-Regular.ttf")),
        ("semi", include_bytes!("../assets/fonts/Figtree-SemiBold.ttf")),
        ("bold", include_bytes!("../assets/fonts/Figtree-Bold.ttf")),
        ("serif19", include_bytes!("../assets/fonts/Fraunces-SemiBold-19.ttf")),
        ("serif26", include_bytes!("../assets/fonts/Fraunces-SemiBold-26.ttf")),
        ("serif38", include_bytes!("../assets/fonts/Fraunces-SemiBold-38.ttf")),
        ("serifi", include_bytes!("../assets/fonts/Fraunces-Italic.ttf")),
    ];
    for (name, bytes) in embedded {
        d.font_data.insert(name.into(), egui::FontData::from_static(bytes));
        let mut fam = vec![name.to_string()];
        fam.extend(fallback.iter().cloned());
        d.families.insert(FontFamily::Name(name.into()), fam.clone());
        if name == "reg" {
            d.families.insert(FontFamily::Proportional, fam);
        }
    }
    ctx.set_fonts(d);
    let mut v = egui::Visuals::dark();
    v.selection.bg_fill = hex(0x6E63E8);
    v.text_cursor.stroke = Stroke::new(1.5_f32, ACCENT);
    v.widgets.inactive.bg_fill = rgba(155, 140, 245, 0.6); // scrollbar
    v.widgets.hovered.bg_fill = rgba(155, 140, 245, 0.8);
    v.widgets.active.bg_fill = rgba(155, 140, 245, 0.9);
    ctx.set_visuals(v);
    // Scrollbars: a slim lavender pill that floats over the page, no track. egui's stock one
    // paints a near-black track while you scroll and greys the handle with the text colour.
    ctx.style_mut(|s| {
        let sc = &mut s.spacing.scroll;
        *sc = egui::style::ScrollStyle::floating();
        sc.foreground_color = false; // use the lavender bg_fill above, not the text grey
        (sc.dormant_background_opacity, sc.active_background_opacity, sc.interact_background_opacity) = (0.0, 0.0, 0.0);
        (sc.dormant_handle_opacity, sc.active_handle_opacity, sc.interact_handle_opacity) = (0.0, 0.55, 0.85);
        (sc.floating_width, sc.bar_width, sc.bar_outer_margin, sc.bar_inner_margin) = (3.0, 6.0, 3.0, 3.0);
    });
}

/// Endless animations run at ~30 fps; uncapped they draw at the monitor's rate (240 Hz: a whole core).
const FRAME: std::time::Duration = std::time::Duration::from_millis(33);

/// The window the user is working in: not in the tray, minimized, or behind another app.
/// Every endless animation must check this, or it keeps a window nobody sees busy.
/// Asks Windows, because egui's own focus flag can go stale when the window is reopened from the tray.
fn window_in_front() -> bool {
    let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        !h.is_null() && windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() == h && windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(h) == 0
    }
}

/// Windows' "Show animations" setting (off = reduced motion): sparkles then stay put.
fn animations_on() -> bool {
    let mut on: i32 = 1;
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(0x1042 /* SPI_GETCLIENTAREAANIMATION */, 0, &mut on as *mut _ as _, 0) };
    on != 0
}

impl App {
    pub(crate) fn new(cc: &eframe::CreationContext, tray: Option<TrayIcon>, start_hidden: u8) -> Self {
        fonts(&cc.egui_ctx);
        // SMOOTHCAT_FAKE_UPDATE=1 turns on F9 (steps through the update states); a state name such as
        // "available" or "about:error" also starts in it, with "about:" opening the About page.
        let fake = std::env::var("SMOOTHCAT_FAKE_UPDATE").ok();
        let start = fake.as_deref().map(|v| v.trim_start_matches("about:")).and_then(|v| match v {
            "checking" => Some(Upd::Checking),
            "available" => Some(Upd::Available),
            "downloading" => Some(Upd::Downloading(0.64)),
            "ready" => Some(Upd::Ready),
            "error" => Some(Upd::Error),
            _ => None,
        });
        let tex = |name: &str, rgba: &[u8], n: usize| {
            cc.egui_ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([n, n], rgba), egui::TextureOptions::LINEAR)
        };
        update::CTX.set(cc.egui_ctx.clone()).ok();
        if let Some(u) = start {
            update::fake(u);
        }
        App {
            sel: None,
            new_app: String::new(),
            autostart: autostart(),
            _tray: tray,
            start_hidden,
            recording: false,
            tab: 0,
            menu_open: false,
            try_open: false,
            try_fresh: false,
            sized_full: false,
            expanded: None,
            big: tex("big", include_bytes!("../assets/inside.rgba"), 256), // scrollbar-slide cat
            small: tex("small", include_bytes!("../assets/profile.rgba"), 64),
            surfer: tex("surfer", include_bytes!("../assets/surfer.rgba"), 256),
            app_icons: Default::default(),
            stars: make_stars(),
            star_t: 0.0,
            last_time: 0.0,
            preset_last: 1,
            pv: (0.0, 0.0, 0.0, false),
            seen: None,
            about: fake.as_deref().is_some_and(|v| v.starts_with("about:")),
            quit_ask: false,
            fake_keys: fake.is_some(),
            cat: tex("cat", include_bytes!("../assets/error-cat.rgba"), 96),
        }
    }

    fn surfer(&self, p: &egui::Painter, r: Rect) {
        p.image(self.surfer.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    fn icon(&self, p: &egui::Painter, r: Rect, big: bool) {
        let t = if big { &self.big } else { &self.small };
        p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

impl eframe::App for App {
    /// Wheel lines -> points, so egui doesn't smooth our own (already smoothed) scrolling a second time.
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        for e in &mut raw.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = e {
                if matches!(unit, egui::MouseWheelUnit::Line) {
                    *unit = egui::MouseWheelUnit::Point;
                    *delta *= 100.0;
                }
            }
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.start_hidden > 0 {
            self.start_hidden -= 1;
            if self.start_hidden == 0 {
                show_window(false, ctx);
            } else {
                ctx.request_repaint();
            }
        }
        // Closing hides to tray; "Quit" (tray menu or button) really exits.
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if std::mem::take(&mut self.recording) {
                HOTKEY_PAUSED.store(false, Relaxed); // never leave the hotkey switched off
                rearm_hotkey();
            }
            self.menu_open = false;
            self.quit_ask = false;
            show_window(false, ctx);
        }

        let mut cfg = CONFIG.read().unwrap().clone();
        let before = cfg.clone();
        if self.sel.as_ref().is_some_and(|k| !cfg.apps.contains_key(k)) {
            self.sel = None;
        }

        let now = ctx.input(|i| i.time);
        let dt = ((now - self.last_time) as f32).clamp(0.0, 0.05);
        self.last_time = now;
        // Smoothing off freezes every sparkle where it is (no reset); on resumes from there.
        // They also rest while another app is in front: no CPU for a window nobody is using.
        let moving = cfg.enabled && window_in_front() && animations_on();
        if moving {
            self.star_t += dt;
            step_stars(&mut self.stars, dt, self.star_t);
        }
        // Opacity 0.9 on, 0.22 off, faded over 320 ms. Dimmed, never hidden.
        let dim = egui::lerp(0.22..=0.9, ease_bool(ctx, Id::new("stars_dim"), cfg.enabled, 0.32));
        if self.try_open && !self.recording && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.try_open = false;
        }
        if self.about && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.about = false;
        }
        self.tick_update(ctx, now);

        // Everything below is laid out in "content" coordinates: the design's 480 x 720 page with
        // (0, 0) just under our title bar. Every layer but the title bar's is shifted down by TB.
        let scr = ctx.screen_rect();
        let win = Rect::from_min_max(pos2(0.0, -TB), pos2(scr.width(), scr.height() - TB)); // whole window
        let content = Rect::from_min_max(Pos2::ZERO, win.max);
        let shift = egui::emath::TSTransform::from_translation(vec2(0.0, TB));
        let known = [egui::LayerId::background(), egui::LayerId::new(egui::Order::Middle, Id::new("stars")), egui::LayerId::new(egui::Order::Foreground, Id::new("profile_menu"))];
        for l in known.into_iter().chain(ctx.memory(|m| m.layer_ids().collect::<Vec<_>>())) {
            if l.id != Id::new("titlebar") {
                ctx.set_transform_layer(l, shift);
            }
        }
        self.window_mode(ctx, scr);

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            grid_fill(ui.painter(), content, 12, 18, |q| night(win, q));
            if self.try_open {
                self.full_view(ui, &mut cfg, win, content);
            } else {
                draw_stars(ui.painter(), &self.stars, |k| matches!(k, Kind::Back), dim);
                self.header(ui, &mut cfg);
                self.editing_row(ui, &cfg);
                self.tabs(ui);
                let main = Rect::from_min_max(pos2(16.0, 192.0), pos2(464.0, 658.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(main), |ui| {
                    egui::ScrollArea::vertical().id_salt(("main", self.tab)).auto_shrink([false; 2]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 12.0);
                        match self.tab {
                            0 => self.feel(ui, &mut cfg, now),
                            1 => self.behavior(ui, &mut cfg),
                            2 => self.apps(ui, &mut cfg),
                            _ => self.system(ui, &mut cfg),
                        }
                    });
                });
                self.footer(ui);
            }
        });
        if !self.try_open {
            draw_stars(&ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::new("stars"))), &self.stars, |k| matches!(k, Kind::Front), dim);
            if self.menu_open {
                self.profile_menu(ctx, &mut cfg);
            }
        }
        self.about_overlay(ctx, win, content, now, dim);
        self.title_bar(ctx, scr);

        if cfg != before {
            save(&cfg);
            let new_key = cfg.hotkey != before.hotkey;
            *CONFIG.write().unwrap() = cfg.clone();
            if new_key {
                rearm_hotkey();
            }
        }
        // ~30 fps while sparkles drift; otherwise egui repaints on input and main.rs window_heartbeat
        // refreshes twice a second, only while the window is on screen
        if moving {
            ctx.request_repaint_after(FRAME);
        }
    }
}

impl App {
    fn editing(&self) -> &str {
        self.sel.as_deref().unwrap_or("Default (all apps)")
    }

    fn header(&mut self, ui: &mut Ui, cfg: &mut Config) {
        let r = Rect::from_min_size(pos2(12.0, 10.0), vec2(456.0, 64.0));
        let p = ui.painter().clone();
        shadow(&p, r, 18.0, 8.0, 20.0, rgba(4, 2, 16, 0.28));
        grad_rr(&p, r, 18.0, true, |q| lin(r, 125.0, &[(0.0, hex(0x5A4ED6)), (0.45, hex(0x6E63E8)), (1.0, hex(0x9B8CF5))], q));
        // the two soft white waves from the design's header SVG
        let o = r.min.to_vec2();
        let low = sample(&[[pos2(0.0, 50.0), pos2(110.0, 30.0), pos2(250.0, 66.0), pos2(456.0, 24.0)]], o, 1.0);
        strip(&p, &low, |x| rr_span(r, 18.0, x).1, |_| rgba(255, 255, 255, 0.08));
        let high = sample(&[[pos2(230.0, 0.0), pos2(300.0, 22.0), pos2(380.0, 20.0), pos2(456.0, 6.0)]], o, 1.0);
        strip(&p, &high, |x| rr_span(r, 18.0, x).0, |_| rgba(255, 255, 255, 0.10));

        let hd = egui::lerp(0.4..=1.0, ease_bool(ui.ctx(), Id::new("stars_dim_h"), cfg.enabled, 0.32));
        draw_stars(&p, &self.stars, |k| matches!(k, Kind::Header), hd);
        self.icon(&p, Rect::from_min_size(pos2(r.left() + 14.0, r.center().y - 20.0), vec2(40.0, 40.0)), true);
        let x = r.left() + 14.0 + 40.0 + 12.0;
        p.text(pos2(x, r.center().y - 9.0), Align2::LEFT_CENTER, TITLE, fnt(17.0, "bold"), Color32::WHITE);
        let sy = r.center().y + 11.0;
        p.circle_filled(pos2(x + 3.5, sy), 3.5, if cfg.enabled { PINK } else { MUTED });
        let main = if cfg.enabled { "Smoothing is on" } else { "Smoothing is paused" };
        let mr = p.text(pos2(x + 13.0, sy), Align2::LEFT_CENTER, main, fnt(12.5, "semi"), Color32::WHITE);
        let keys = if cfg.hotkey[1] != 0 { hotkey_label(cfg.hotkey) } else { "Open the tray menu".into() };
        let sub = format!("· {keys} {}", if cfg.enabled { "to pause" } else { "to resume" });
        p.text(pos2(mr.right() + 6.0, sy), Align2::LEFT_CENTER, sub, fnt(12.5, "reg"), hex(0xECE8FF));

        // master switch
        let sw = Rect::from_min_size(pos2(r.right() - 14.0 - 56.0, r.center().y - 16.0), vec2(56.0, 32.0));
        let resp = ui.interact(sw, Id::new("master"), Sense::click());
        if resp.clicked() {
            cfg.enabled = !cfg.enabled;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let t = ease_bool(ui.ctx(), resp.id, cfg.enabled, 0.16);
        p.rect_filled(sw, 16.0, mix(rgba(48, 36, 110, 0.55), Color32::WHITE, t));
        let kc = pos2(egui::lerp((sw.left() + 16.0)..=(sw.right() - 16.0), t), sw.center().y);
        let kr = Rect::from_center_size(kc, vec2(26.0, 26.0));
        shadow(&p, kr, 13.0, 2.0, 6.0, rgba(40, 25, 110, 0.40));
        p.circle_filled(kc, 13.0, Color32::WHITE);
        if t > 0.0 {
            grad_rr(&p, kr, 13.0, false, |q| lin(kr, 135.0, &[(0.0, hex(0x9B8CF5)), (1.0, hex(0x6E63E8))], q).gamma_multiply(t));
        }
    }

    fn glyph(&self, p: &egui::Painter, r: Rect, name: Option<&str>) {
        match name {
            None => self.icon(p, r, false),
            Some(n) => {
                if let Some(t) = self.app_icon(p.ctx(), n) {
                    p.rect_filled(r, r.height() * 0.3, rgba(255, 255, 255, 0.06));
                    p.image(t.id(), r.shrink(r.height() * 0.14), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    return;
                }
                p.rect_filled(r, r.height() * 0.3, TAG);
                let l = n.chars().next().unwrap_or('?').to_uppercase().to_string();
                p.text(r.center(), Align2::CENTER_CENTER, l, fnt(r.height() * 0.45, "bold"), TAG_TEXT);
            }
        }
    }

    /// The program's own icon, if its exe can be found (see appicon.rs).
    fn app_icon(&self, ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
        let now = ctx.input(|i| i.time);
        let mut cache = self.app_icons.borrow_mut();
        if let Some((t, at)) = cache.get(name) {
            if t.is_some() || now - at < 5.0 {
                return t.clone();
            }
        }
        let px = 64u32; // sharp at 200 %: rows draw it about 20 pt
        let tex = crate::appicon::exe_path(name).and_then(|path| crate::appicon::icon_rgba(&path, px)).map(|rgba| {
            ctx.load_texture(format!("appicon:{name}"), egui::ColorImage::from_rgba_unmultiplied([px as usize; 2], &rgba), egui::TextureOptions::LINEAR)
        });
        cache.insert(name.to_string(), (tex.clone(), now));
        tex
    }

    fn editing_row(&mut self, ui: &mut Ui, _cfg: &Config) {
        let r = Rect::from_min_size(pos2(16.0, 86.0), vec2(448.0, 44.0));
        let resp = ui.interact(r, Id::new("editing"), Sense::click());
        if resp.clicked() {
            self.menu_open = !self.menu_open;
        }
        let p = ui.painter().clone();
        shadow(&p, r, 14.0, 8.0, 22.0, rgba(4, 2, 16, 0.16));
        p.rect_filled(r, 14.0, card_c());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); // no hover tint on this row, by design
        }
        if self.menu_open {
            selection_ring(&p, r.expand(1.0), 14.0); // CSS: ::before { inset: -1px; border-radius: 14px }
        }
        let cy = r.center().y;
        let er = p.text(pos2(r.left() + 14.0, cy), Align2::LEFT_CENTER, "Editing", fnt(12.0, "reg"), MUTED);
        let g = Rect::from_min_size(pos2(er.right() + 10.0, cy - 11.0), vec2(22.0, 22.0));
        self.glyph(&p, g, self.sel.as_deref());
        p.text(pos2(g.right() + 10.0, cy), Align2::LEFT_CENTER, self.editing(), fnt(14.0, "semi"), TEXT);
        let ch = Rect::from_center_size(pos2(r.right() - 8.0 - 12.0, cy), vec2(24.0, 24.0));
        p.rect_filled(ch, 12.0, btn_c());
        chevron(&p, ch.center(), 1.0, MUTED, 1.6);
        let (scope, bg, fg) = if self.sel.is_some() { ("This app only", TAG, TAG_TEXT) } else { ("All apps", rgba(20, 14, 45, 0.30), MUTED) };
        let w = text_w(ui, scope, fnt(11.0, "semi")) + 14.0;
        let tr = Rect::from_min_size(pos2(ch.left() - 10.0 - w, cy - 8.0), vec2(w, 16.0));
        p.rect_filled(tr, 8.0, bg);
        p.text(tr.center(), Align2::CENTER_CENTER, scope, fnt(11.0, "semi"), fg);
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let r = Rect::from_min_size(pos2(16.0, 142.0), vec2(448.0, 40.0));
        let mut last = self.tab;
        if let Some(i) = segmented(ui, r, &["Feel", "Behavior", "Apps", "System"], Some(self.tab), &mut last, 13.0) {
            self.tab = i;
            self.menu_open = false;
        }
        // a plain pink up arrow beside "System" while an update waits and you are elsewhere
        if self.upd().has_update() && self.tab != 3 {
            let w = (r.width() - 8.0 - 6.0) / 4.0;
            // the prototype: a 9 px box at left: calc(50% + 28px), top: 12px of the tab button
            let o = pos2(r.left() + 4.0 + 3.0 * (w + 2.0) + w / 2.0 + 28.0, r.top() + 4.0 + 12.0);
            let q = |x: f32, y: f32| o + vec2(x, y) * 0.9;
            let st = Stroke::new(1.6_f32, PINK);
            let p = ui.painter();
            p.line_segment([q(5.0, 8.5), q(5.0, 2.5)], st);
            p.add(Shape::line(vec![q(2.5, 4.8), q(5.0, 2.3), q(7.5, 4.8)], st));
            for c in [q(5.0, 8.5), q(2.5, 4.8), q(7.5, 4.8)] {
                p.circle_filled(c, 0.8, PINK); // round caps
            }
            let a = ui.interact(Rect::from_min_size(o, vec2(9.0, 9.0)), Id::new("tab_arrow"), Sense::hover());
            a.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Update available"));
        }
    }

    fn profile_menu(&mut self, ctx: &egui::Context, cfg: &mut Config) {
        let names: Vec<Option<String>> = std::iter::once(None).chain(cfg.apps.keys().cloned().map(Some)).collect();
        let h = 12.0 + names.len() as f32 * 38.0 - 2.0 + 9.0 + 36.0;
        let r = Rect::from_min_size(pos2(16.0, 136.0), vec2(448.0, h));
        let mut close = false;
        egui::Area::new(Id::new("profile_menu")).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
            let p = ui.painter().clone();
            shadow(&p, r, 12.0, 14.0, 34.0, rgba(8, 5, 24, 0.55));
            p.rect_filled(r, 12.0, MENU);
            p.rect_stroke(r, 12.0, Stroke::new(1.0_f32, line_c()));
            let mut y = r.top() + 6.0;
            for n in &names {
                let ir = Rect::from_min_size(pos2(r.left() + 6.0, y), vec2(r.width() - 12.0, 36.0));
                let resp = ui.interact(ir, Id::new(("pm", n.as_deref().unwrap_or(""))), Sense::click());
                let selected = *n == self.sel;
                if selected {
                    p.rect_filled(ir, 8.0, SEL);
                }
                hover_tint(ui, &resp, ir, 8.0);
                let g = Rect::from_min_size(pos2(ir.left() + 8.0, ir.center().y - 10.0), vec2(20.0, 20.0));
                self.glyph(&p, g, n.as_deref());
                p.text(pos2(g.right() + 10.0, ir.center().y), Align2::LEFT_CENTER, n.as_deref().unwrap_or("Default (all apps)"), fnt(14.0, "semi"), TEXT);
                let note = match n {
                    None => "All apps",
                    Some(k) if !cfg.apps[k].enabled => "Off",
                    _ => "",
                };
                p.text(pos2(ir.right() - 34.0, ir.center().y), Align2::RIGHT_CENTER, note, fnt(12.0, "reg"), MUTED);
                if selected {
                    check(&p, pos2(ir.right() - 17.0, ir.center().y), ACCENT);
                }
                if resp.clicked() {
                    self.sel = n.clone();
                    close = true;
                }
                y += 38.0;
            }
            y += 2.0;
            p.hline((r.left() + 12.0)..=(r.right() - 12.0), y, Stroke::new(1.0_f32, line_c()));
            y += 5.0;
            let ar = Rect::from_min_size(pos2(r.left() + 6.0, y), vec2(r.width() - 12.0, 36.0));
            let resp = ui.interact(ar, Id::new("pm_manage"), Sense::click());
            hover_tint(ui, &resp, ar, 8.0);
            let pc = pos2(ar.left() + 18.0, ar.center().y);
            p.line_segment([pc - vec2(5.0, 0.0), pc + vec2(5.0, 0.0)], Stroke::new(1.8_f32, ACCENT));
            p.line_segment([pc - vec2(0.0, 5.0), pc + vec2(0.0, 5.0)], Stroke::new(1.8_f32, ACCENT));
            p.text(pos2(ar.left() + 38.0, ar.center().y), Align2::LEFT_CENTER, "Add or remove app profiles", fnt(13.0, "semi"), ACCENT);
            if resp.clicked() {
                self.tab = 2;
                close = true;
            }
            ui.allocate_rect(r, Sense::hover());
        });
        // a click anywhere else closes it (the Editing row toggles it itself)
        let outside = ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().map(|q| q - vec2(0.0, TB)).is_some_and(|q| !r.contains(q) && !Rect::from_min_size(pos2(16.0, 86.0), vec2(448.0, 44.0)).contains(q)));
        if close || outside {
            self.menu_open = false;
        }
    }

    fn footer(&mut self, ui: &mut Ui) {
        let p = ui.painter().clone();
        p.hline(0.0..=480.0, 668.5, Stroke::new(1.0_f32, line_c()));
        let w = text_w(ui, "Quit", fnt(13.0, "semi")) + 36.0;
        let quit = Rect::from_min_size(pos2(464.0 - w, 677.0), vec2(w, 34.0));
        if !self.quit_ask {
            p.text(pos2(16.0, 694.0), Align2::LEFT_CENTER, "Closing this window keeps scrolling active in the tray.", fnt(12.0, "reg"), MUTED);
            self.quit_ask = plain(ui, quit, "Quit");
            return;
        }
        // Quit stops smoothing everywhere, so the footer asks once: Close keeps it running in the tray,
        // Quit really exits. Esc backs out.
        p.text(pos2(16.0, 694.0), Align2::LEFT_CENTER, "Smooth scrolling stops until you open SmoothCat again.", fnt(12.0, "reg"), TEXT);
        let cw = text_w(ui, "Close", fnt(13.0, "semi")) + 28.0;
        if plain(ui, Rect::from_min_size(pos2(quit.left() - 8.0 - cw, 677.0), vec2(cw, 34.0)), "Close") {
            self.quit_ask = false;
            show_window(false, ui.ctx());
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.quit_ask = false;
        }
        if primary(ui, quit, "Quit", 13.0) {
            std::process::exit(0);
        }
    }

    fn profile<'a>(&self, cfg: &'a mut Config) -> &'a mut Settings {
        match &self.sel {
            Some(k) => cfg.apps.get_mut(k).unwrap(),
            None => &mut cfg.def,
        }
    }

    // ----- Feel -----

    fn feel(&mut self, ui: &mut Ui, cfg: &mut Config, now: f64) {
        let def = cfg.def;
        let is_app = self.sel.is_some();
        let s = *self.profile(cfg);
        let mut ns = s;
        card(ui, egui::Margin::symmetric(16.0, 4.0), |ui| {
            // Preset row
            let r = alloc(ui, 50.0);
            let p = ui.painter().clone();
            let sel = preset_of(vals(&s));
            let lr = label_desc(&p, r.left(), r.center().y, 188.0, "Preset", if sel.is_some() { "Starting points for the feel" } else { "Custom settings" });
            if sel.is_none() {
                let tw = text_w(ui, "Custom", fnt(11.0, "semi")) + 14.0;
                let tr = Rect::from_min_size(pos2(lr + 8.0, r.center().y - 9.0 - 8.0), vec2(tw, 16.0));
                p.rect_filled(tr, 8.0, TAG);
                p.text(tr.center(), Align2::CENTER_CENTER, "Custom", fnt(11.0, "semi"), TAG_TEXT);
            }
            let sr = Rect::from_min_max(pos2(r.left() + 200.0, r.center().y - 18.0), pos2(r.right(), r.center().y + 18.0));
            let labels: Vec<&str> = PRESETS.iter().map(|p| p.0).collect();
            if let Some(i) = segmented(ui, sr, &labels, sel, &mut self.preset_last, 12.0) {
                for (k, v) in PRESETS[i].1.iter().enumerate() {
                    *field(&mut ns, k) = *v;
                }
            }
            sep(&p, r);
            for (k, sp) in SPECS.iter().enumerate() {
                let r = alloc(ui, 50.0);
                let v = *field(&mut ns, k);
                let changed = is_app && (v - vals(&def)[k]).abs() > 0.5;
                let lr = label_desc(&p, r.left(), r.center().y, 188.0, sp.label, sp.desc);
                if changed {
                    p.circle_filled(pos2(lr + 9.0, r.center().y - 8.0), 3.0, PINK);
                }
                let chip = Rect::from_min_size(pos2(r.right() - 60.0, r.center().y - 12.0), vec2(60.0, 24.0));
                let sr = Rect::from_min_max(pos2(r.left() + 200.0, r.center().y - 10.0), pos2(chip.left() - 12.0, r.center().y + 10.0));
                slider(ui, sr, field(&mut ns, k), sp.lo, sp.hi);
                let v = *field(&mut ns, k);
                if changed {
                    p.rect_filled(chip, 8.0, TAG);
                }
                p.text(chip.center(), Align2::CENTER_CENTER, format!("{}{}", v, sp.unit), fnt(13.0, "semi"), if changed { TAG_TEXT } else { TEXT });
                if k < 4 {
                    sep(&p, r);
                }
            }
        });
        // Try it strip
        card(ui, egui::Margin::symmetric(16.0, 0.0), |ui| {
            let r = alloc(ui, 72.0);
            let p = ui.painter().clone();
            label_desc(&p, r.left(), r.center().y, 188.0, "Try it", "Hover to feel it, click to open");
            let b = Rect::from_min_max(pos2(r.left() + 200.0, r.center().y - 26.0), pos2(r.right(), r.center().y + 26.0));
            let resp = ui.interact(b, Id::new("try_box"), Sense::click());
            let hovering = resp.hovered();
            let v = vals(&ns);
            let dist = (v[0] * 0.6).round().min(320.0);
            let dur = (v[1] / 1000.0) as f64;
            let ease = |t: f32| if ns.easing { 1.0 - (1.0 - t).powf(1.0 + v[4] * 0.55) } else { t };
            let cur = {
                let (from, to, start, _) = self.pv;
                let t = (((now - start) / dur.max(0.01)) as f32).clamp(0.0, 1.0);
                from + (to - from) * ease(t)
            };
            if hovering != self.pv.3 {
                self.pv = (cur, if hovering { -dist } else { 0.0 }, now, hovering);
                if !hovering {
                    self.seen = Some(v);
                }
            }
            if now - self.pv.2 < dur {
                ui.ctx().request_repaint();
            }
            if hovering {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.try_open = true;
                self.try_fresh = true;
            }
            p.rect_filled(b, 8.0, PAGE);
            let cp = p.with_clip_rect(b.shrink(1.0));
            const W: [f32; 26] = [62., 100., 92., 100., 74., 100., 86., 100., 58., 100., 96., 80., 100., 66., 100., 90., 100., 72., 100., 84., 100., 60., 100., 94., 100., 70.];
            let mut y = b.top() + 8.0 + cur;
            for (i, w) in W.iter().enumerate() {
                let h = if i % 9 == 0 { 8.0 } else if i % 9 == 5 { 22.0 } else { 4.0 };
                cp.rect_filled(Rect::from_min_size(pos2(b.left() + 10.0, y), vec2((b.width() - 20.0) * w / 100.0, h)), 2.0, if i % 9 == 0 { BAR_STRONG } else { BAR });
                y += h + 5.0;
            }
            p.rect_stroke(b, 8.0, Stroke::new(1.0_f32, line_c()));
            expand_glyph(&p, pos2(b.right() - 6.0 - 5.5, b.top() + 6.0 + 5.5), 11.0, MUTED.gamma_multiply(0.7));
            let show_chip = !hovering && self.seen != Some(v);
            let op = ease_bool(ui.ctx(), Id::new("chip"), show_chip, 0.16);
            if op > 0.0 {
                let tw = text_w(ui, "Hover to try", fnt(10.0, "semi")) + 16.0;
                let cr = Rect::from_center_size(pos2(b.center().x, b.bottom() - 6.0 - 10.0), vec2(tw, 20.0));
                grad_rr(&p, cr, 10.0, false, |q| lin(cr, 135.0, &BRAND, q).gamma_multiply(op));
                p.text(cr.center(), Align2::CENTER_CENTER, "Hover to try", fnt(10.0, "semi"), Color32::WHITE.gamma_multiply(op));
            }
        });
        if ns != s {
            *self.profile(cfg) = ns;
        }
    }

    // ----- Behavior -----

    fn behavior(&mut self, ui: &mut Ui, cfg: &mut Config) {
        let def = cfg.def;
        let is_app = self.sel.is_some();
        let name = self.sel.clone();
        let s = self.profile(cfg);
        card(ui, egui::Margin::symmetric(16.0, 4.0), |ui| {
            let rows: [(&str, &str, &mut bool); 5] = [
                ("Smooth scrolling", "Glide instead of jumping, for this profile", &mut s.enabled),
                ("Ease in and out", "Off moves at a steady speed", &mut s.easing),
                ("Shift + wheel scrolls sideways", "Handy for wide sheets and timelines", &mut s.shift_horizontal),
                ("Smooth sideways scrolling", "Glide when moving left and right too", &mut s.horizontal_smooth),
                ("Reverse wheel direction", "Wheel down moves the page up", &mut s.reverse),
            ];
            for (i, (l, d, v)) in rows.into_iter().enumerate() {
                let r = alloc(ui, 52.0);
                label_desc(ui.painter(), r.left(), r.center().y, r.width() - 56.0, l, d);
                switch(ui, Rect::from_min_size(pos2(r.right() - 44.0, r.center().y - 12.0), vec2(44.0, 24.0)), v);
                if i < 4 {
                    sep(ui.painter(), r);
                }
            }
        });
        card(ui, egui::Margin::symmetric(16.0, 0.0), |ui| {
            let r = alloc(ui, 60.0);
            let desc = match &name {
                Some(n) => format!("Makes {n} match Default again"),
                None => "Puts the Default profile back as it shipped".into(),
            };
            label_desc(ui.painter(), r.left(), r.center().y, r.width() - 150.0, "Start over", &desc);
            let w = text_w(ui, "Reset this profile", fnt(13.0, "semi")) + 32.0;
            if plain(ui, Rect::from_min_size(pos2(r.right() - w, r.center().y - 17.0), vec2(w, 34.0)), "Reset this profile") {
                *s = if is_app { def } else { Settings::DEFAULT };
            }
        });
    }

    // ----- Apps -----

    fn apps(&mut self, ui: &mut Ui, cfg: &mut Config) {
        let mut add: Option<String> = None;
        let mut remove: Option<String> = None;
        let (focused, card_rect) = card_r(ui, egui::Margin::same(16.0), |ui| {
            let r = alloc(ui, 20.0);
            let p = ui.painter().clone();
            let hr = p.text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, "App profiles", fnt(14.0, "semi"), TEXT);
            let n = cfg.apps.len();
            p.text(pos2(hr.right() + 8.0, r.center().y + 1.0), Align2::LEFT_CENTER, format!("{n} {}", if n == 1 { "app" } else { "apps" }), fnt(12.0, "reg"), MUTED);
            ui.add_space(2.0);
            let r = alloc(ui, 16.0);
            p.text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, "These apps use their own settings. Switch one off to leave it alone.", fnt(12.0, "reg"), MUTED);
            ui.add_space(12.0);

            let rows = cfg.apps.len().max(1);
            let lr = alloc(ui, rows as f32 * 44.0);
            p.rect_stroke(lr, 10.0, Stroke::new(1.0_f32, line_c()));
            if cfg.apps.is_empty() {
                p.text(lr.center(), Align2::CENTER_CENTER, "No app profiles yet. Add one below.", fnt(13.0, "reg"), MUTED);
            }
            let names: Vec<String> = cfg.apps.keys().cloned().collect();
            for (i, name) in names.iter().enumerate() {
                let rr = Rect::from_min_size(pos2(lr.left(), lr.top() + i as f32 * 44.0), vec2(lr.width(), 44.0));
                let editing = self.sel.as_deref() == Some(name.as_str());
                if editing {
                    let rad = egui::Rounding {
                        nw: if i == 0 { 10.0 } else { 0.0 },
                        ne: if i == 0 { 10.0 } else { 0.0 },
                        sw: if i == names.len() - 1 { 10.0 } else { 0.0 },
                        se: if i == names.len() - 1 { 10.0 } else { 0.0 },
                    };
                    p.rect_filled(rr.shrink(0.5), rad, SEL);
                }
                let xr = Rect::from_min_size(pos2(rr.right() - 6.0 - 32.0, rr.center().y - 16.0), vec2(32.0, 32.0));
                let swr = Rect::from_min_size(pos2(xr.left() - 10.0 - 44.0, rr.center().y - 12.0), vec2(44.0, 24.0));
                let pick = Rect::from_min_max(rr.min, pos2(swr.left() - 10.0, rr.bottom()));
                let presp = ui.interact(pick, Id::new(("app_pick", name)), Sense::click());
                if presp.clicked() {
                    // click the app you're editing again to go back to Default (all apps)
                    self.sel = if editing { None } else { Some(name.clone()) };
                }
                if presp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let g = Rect::from_min_size(pos2(rr.left() + 8.0, rr.center().y - 14.0), vec2(28.0, 28.0));
                self.glyph(&p, g, Some(name));
                let on = cfg.apps[name].enabled;
                let status = if !on { "Smoothing off" } else if editing { "Editing now" } else { "Own settings" };
                p.text(pos2(g.right() + 10.0, rr.center().y - 8.0), Align2::LEFT_CENTER, name, fnt(14.0, "semi"), TEXT);
                p.text(pos2(g.right() + 10.0, rr.center().y + 9.0), Align2::LEFT_CENTER, status, fnt(12.0, "reg"), MUTED);
                switch(ui, swr, &mut cfg.apps.get_mut(name).unwrap().enabled);
                let xresp = ui.interact(xr, Id::new(("app_x", name)), Sense::click());
                hover_tint(ui, &xresp, xr, 8.0);
                let c = xr.center();
                let st = Stroke::new(1.6_f32, MUTED);
                p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], st);
                p.line_segment([c + vec2(3.5, -3.5), c + vec2(-3.5, 3.5)], st);
                if xresp.clicked() {
                    remove = Some(name.clone());
                }
                if i + 1 < names.len() {
                    p.hline(rr.x_range(), rr.bottom() - 0.5, Stroke::new(1.0_f32, line_c()));
                }
            }
            ui.add_space(12.0);
            let r = alloc(ui, 34.0);
            let bw = text_w(ui, "Add app", fnt(13.0, "semi")) + 32.0;
            let brw = text_w(ui, "Browse…", fnt(13.0, "semi")) + 24.0;
            let br = Rect::from_min_size(pos2(r.right() - bw - 8.0 - brw, r.top()), vec2(brw, 34.0));
            if plain(ui, br, "Browse…") {
                if let Some(exe) = pick_exe() {
                    self.new_app = exe;
                }
            }
            let ir = Rect::from_min_max(pos2(r.left(), r.top() + 1.0), pos2(br.left() - 8.0, r.bottom() - 1.0));
            p.rect_filled(ir, 8.0, ctrl());
            p.rect_stroke(ir, 8.0, Stroke::new(1.0_f32, line_c()));
            let te = egui::TextEdit::singleline(&mut self.new_app)
                .hint_text(egui::RichText::new("app.exe").color(MUTED.gamma_multiply(0.7)))
                .frame(false)
                .font(fnt(13.0, "reg"))
                .text_color(TEXT)
                .vertical_align(egui::Align::Center);
            let tresp = ui.put(ir.shrink2(vec2(10.0, 2.0)), te);
            let enter = tresp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if primary(ui, Rect::from_min_size(pos2(r.right() - bw, r.top()), vec2(bw, 34.0)), "Add app", 13.0) || enter {
                add = Some(self.new_app.clone());
            }
            tresp.has_focus()
        });
        if focused {
            selection_ring(ui.painter(), card_rect, 12.0);
        }
        card(ui, egui::Margin { left: 16.0, right: 8.0, top: 0.0, bottom: 0.0 }, |ui| {
            let r = alloc(ui, 52.0);
            let p = ui.painter().clone();
            let c = pos2(r.left() + 8.0, r.center().y);
            p.rect_stroke(Rect::from_center_size(c, vec2(8.0, 13.0)), 4.0, Stroke::new(1.4_f32, MUTED));
            p.line_segment([c + vec2(0.0, -4.0), c + vec2(0.0, -1.5)], Stroke::new(1.6_f32, PINK));
            let lr = p.text(pos2(r.left() + 24.0, r.center().y), Align2::LEFT_CENTER, "Last scrolled in", fnt(13.0, "reg"), MUTED);
            let last = last_app().0;
            let shown = if last.is_empty() { "nothing yet" } else { last.as_str() };
            p.text(pos2(lr.right() + 8.0, r.center().y), Align2::LEFT_CENTER, shown, fnt(13.0, "semi"), TEXT);
            if !last.is_empty() && !cfg.apps.contains_key(&last) {
                let bw = text_w(ui, "Add", fnt(13.0, "semi")) + 32.0;
                if primary(ui, Rect::from_min_size(pos2(r.right() - bw, r.center().y - 17.0), vec2(bw, 34.0)), "Add", 13.0) {
                    add = Some(last);
                }
            }
        });
        if let Some(k) = remove {
            cfg.apps.remove(&k);
            if self.sel.as_deref() == Some(k.as_str()) {
                self.sel = None;
            }
        }
        if let Some(mut name) = add.map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()) {
            if !name.ends_with(".exe") {
                name.push_str(".exe");
            }
            cfg.apps.entry(name.clone()).or_insert(cfg.def);
            self.sel = Some(name);
            self.new_app.clear();
        }
    }

    // ----- System -----

    fn system(&mut self, ui: &mut Ui, cfg: &mut Config) {
        let mut auto = self.autostart;
        card(ui, egui::Margin::symmetric(16.0, 4.0), |ui| {
            let rows: [(&str, &str, &mut bool); 2] = [
                ("Start with Windows", "Waits quietly in the tray after you sign in", &mut auto),
                ("Pause in games", "Steps aside for games from Steam, Epic, Xbox, Riot and other launchers", &mut cfg.pause_games),
            ];
            for (i, (l, d, v)) in rows.into_iter().enumerate() {
                let w = ui.available_width() - 56.0;
                let h = (desc_height(ui, d, w) + 16.0).max(52.0);
                let r = alloc(ui, h);
                label_desc(ui.painter(), r.left(), r.center().y, w, l, d);
                switch(ui, Rect::from_min_size(pos2(r.right() - 44.0, r.center().y - 12.0), vec2(44.0, 24.0)), v);
                if i == 0 {
                    sep(ui.painter(), r);
                }
            }
        });
        if auto != self.autostart {
            set_autostart(auto);
            self.autostart = autostart();
        }
        let ((), r) = card_r(ui, egui::Margin::same(16.0), |ui| self.hotkey_card(ui, &mut cfg.hotkey));
        if self.recording {
            selection_ring(ui.painter(), r, 12.0); // the whole card is "selected" while it listens, like App profiles
        }
        self.about_row(ui);
    }

    /// "About SmoothCat" under the shortcut card: version and a chevron, or "Update available"
    /// inside a sliding gradient ring while an update exists.
    fn about_row(&mut self, ui: &mut Ui) {
        let r = alloc(ui, 52.0);
        let resp = ui.interact(r, Id::new("about_row"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "About SmoothCat, version and updates"));
        let r = pressed_rect(ui, &resp, r);
        let p = ui.painter().clone();
        p.add(Shape::from(Shadow { offset: vec2(0.0, 8.0), blur: 22.0, spread: 0.0, color: rgba(4, 2, 16, 0.16) }.as_shape(r, 12.0)));
        grad_rr(&p, r, 12.0, false, glass(r));
        hover_tint(ui, &resp, r, 12.0);
        let c = pos2(r.left() + 16.0 + 14.0, r.center().y);
        p.circle_filled(c, 14.0, ctrl());
        p.circle_stroke(c, 7.5, Stroke::new(1.3_f32, MUTED));
        p.circle_filled(c + vec2(0.0, -3.2), 0.95, MUTED);
        p.line_segment([c + vec2(0.0, -0.8), c + vec2(0.0, 3.6)], Stroke::new(1.4_f32, MUTED));
        p.text(pos2(c.x + 14.0 + 12.0, r.center().y), Align2::LEFT_CENTER, "About SmoothCat", fnt(14.0, "semi"), TEXT);
        let ch = pos2(r.right() - 20.0, r.center().y);
        chevron_right(&p, ch, MUTED);
        let upd = self.upd().has_update();
        let (val, col, f) = if upd { ("Update available", ACCENT, "semi") } else { (VERSION, MUTED, "reg") };
        p.text(pos2(ch.x - 12.0, r.center().y), Align2::RIGHT_CENTER, val, fnt(13.0, f), col);
        if upd {
            let t = if animations_on() { (ui.input(|i| i.time) / 5.0).fract() as f32 } else { 0.0 };
            flow_ring(&p, r, 12.0, t);
            if t != 0.0 && window_in_front() {
                ui.ctx().request_repaint_after(FRAME);
            }
        }
        if resp.clicked() {
            self.about = true;
            self.menu_open = false;
        }
    }

    fn hotkey_card(&mut self, ui: &mut Ui, hotkey: &mut [u32; 2]) {
        let r = alloc(ui, 36.0);
        let p = ui.painter().clone();
        label_desc(&p, r.left(), r.center().y, 180.0, "On/off shortcut", "Pauses or resumes smoothing");
        let cw = text_w(ui, "Clear", fnt(13.0, "semi")) + 28.0;
        let clear = Rect::from_min_size(pos2(r.right() - cw, r.top()), vec2(cw, 36.0));
        let mut stop = false;
        if plain(ui, clear, "Clear") {
            *hotkey = [0, 0];
            stop = self.recording;
        }
        // the shortcut button: key caps, or the recording prompt
        let label = hotkey_label(*hotkey);
        let caps: Vec<String> = if hotkey[1] == 0 { vec!["None".into()] } else { label.split('+').map(String::from).collect() };
        let inner = if self.recording {
            16.0 + 12.0 + text_w(ui, "Press keys…", fnt(13.0, "semi")) + 8.0 + text_w(ui, "Esc cancels", fnt(12.0, "reg")) + 6.0
        } else {
            caps.iter().map(|c| (text_w(ui, c, fnt(12.0, "semi")) + 14.0).max(24.0)).sum::<f32>() + 4.0 * (caps.len() as f32 - 1.0)
        };
        let kr = Rect::from_min_size(pos2(clear.left() - 8.0 - inner - 12.0, r.top()), vec2(inner + 12.0, 36.0));
        let resp = ui.interact(kr, Id::new("hotkey_btn"), Sense::click());
        p.rect_filled(kr, 11.0, ctrl());
        hover_tint(ui, &resp, kr, 11.0);
        if self.recording {
            let dc = pos2(kr.left() + 12.0 + 4.0, kr.center().y);
            p.circle_filled(dc, 8.0, TAG);
            p.circle_filled(dc, 4.0, PINK);
            let t = p.text(pos2(dc.x + 12.0, kr.center().y), Align2::LEFT_CENTER, "Press keys…", fnt(13.0, "semi"), TEXT);
            p.text(pos2(t.right() + 8.0, kr.center().y), Align2::LEFT_CENTER, "Esc cancels", fnt(12.0, "reg"), MUTED);
        } else {
            let mut x = kr.left() + 6.0;
            for c in &caps {
                let w = (text_w(ui, c, fnt(12.0, "semi")) + 14.0).max(24.0);
                let cr = Rect::from_min_size(pos2(x, kr.center().y - 12.0), vec2(w, 24.0));
                p.rect_filled(cr.translate(vec2(0.0, 1.0)), 7.0, rgba(0, 0, 0, 0.25));
                p.rect_filled(cr, 7.0, rgba(255, 255, 255, 0.10));
                p.text(cr.center(), Align2::CENTER_CENTER, c, fnt(12.0, "semi"), if hotkey[1] == 0 { MUTED } else { TEXT });
                x += w + 4.0;
            }
        }
        if resp.clicked() {
            if self.recording {
                stop = true;
            } else {
                self.recording = true;
                HOTKEY_PAUSED.store(true, Relaxed); // so pressing the old combo isn't swallowed
                rearm_hotkey();
            }
        }
        if self.recording {
            let pressed = ui.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((key, m)) = pressed {
                let mods = if m.ctrl { MOD_CONTROL } else { 0 } | if m.alt { MOD_ALT } else { 0 } | if m.shift { MOD_SHIFT } else { 0 };
                if key == egui::Key::Escape {
                    stop = true;
                } else if let Some(vk) = key_vk(key).filter(|_| mods & (MOD_CONTROL | MOD_ALT) != 0) {
                    *hotkey = [mods, vk]; // needs Ctrl or Alt, so plain typing is never hijacked
                    stop = true;
                }
            }
        }
        ui.add_space(10.0);
        let hint = if self.recording { "Hold a modifier like Ctrl or Alt, then press a key." } else { "Click the shortcut to change it. It works in every app, even when this window is closed." };
        ui.add(egui::Label::new(egui::RichText::new(hint).font(fnt(12.0, "reg")).color(MUTED)).wrap());
        if !self.recording && hotkey[1] != 0 && !HOTKEY_OK.load(Relaxed) {
            ui.add_space(10.0);
            let msg = format!("Another app already uses {}. Pick a different combo.", hotkey_label(*hotkey));
            let r = alloc(ui, 34.0);
            p.rect_filled(r, 8.0, WARN_BG);
            let c = pos2(r.left() + 18.0, r.center().y);
            let st = Stroke::new(1.4_f32, WARN_TEXT);
            p.add(Shape::closed_line(vec![c + vec2(0.0, -6.0), c + vec2(7.0, 6.0), c + vec2(-7.0, 6.0)], st));
            p.line_segment([c + vec2(0.0, -1.5), c + vec2(0.0, 1.7)], Stroke::new(1.6_f32, WARN_TEXT));
            p.circle_filled(c + vec2(0.0, 3.9), 0.9, WARN_TEXT);
            p.text(pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, msg, fnt(12.0, "reg"), WARN_TEXT);
        }
        if stop {
            self.recording = false;
            HOTKEY_PAUSED.store(false, Relaxed);
            rearm_hotkey(); // re-armed again once the new key is saved
        }
    }

    // ----- About page and the update flow -----

    fn upd(&self) -> Upd {
        update::state()
    }

    /// F9 steps through the update states when SMOOTHCAT_FAKE_UPDATE is set; keeps the spinner turning.
    fn tick_update(&mut self, ctx: &egui::Context, _now: f64) {
        if self.fake_keys && ctx.input(|i| i.key_pressed(egui::Key::F9)) {
            update::fake(match self.upd() {
                Upd::UpToDate => Upd::Checking,
                Upd::Checking => Upd::Available,
                Upd::Available => Upd::Downloading(0.64),
                Upd::Downloading(_) => Upd::Ready,
                Upd::Ready => Upd::Error,
                Upd::Error => Upd::UpToDate,
            });
        }
        if self.upd() == Upd::Checking && window_in_front() {
            ctx.request_repaint_after(FRAME);
        }
    }

    fn about_overlay(&mut self, ctx: &egui::Context, win: Rect, content: Rect, now: f64, dim: f32) {
        let e = ease_bool(ctx, Id::new("about_slide"), self.about, 0.26);
        if e < 0.001 {
            return;
        }
        let id = Id::new("about_page");
        let layer = egui::LayerId::new(egui::Order::Foreground, id);
        ctx.set_transform_layer(layer, egui::emath::TSTransform::from_translation(vec2((1.0 - e) * content.width(), TB)));
        egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            ui.allocate_exact_size(content.size(), Sense::click_and_drag()); // nothing underneath reacts
            grid_fill(ui.painter(), content, 12, 18, |q| night(win, q));
            draw_stars(ui.painter(), &self.stars, |k| matches!(k, Kind::Back), dim);
            self.about_page(ui, content, now);
            draw_stars(ui.painter(), &self.stars, |k| matches!(k, Kind::Front), dim);
        });
    }

    fn about_page(&mut self, ui: &mut Ui, content: Rect, now: f64) {
        let p = ui.painter().clone();
        // header: Back pill, serif title, version chip
        let back = Rect::from_min_size(pos2(content.left() + 14.0, 12.0), vec2(74.0, 36.0));
        let resp = ui.interact(back, Id::new("about_back"), Sense::click());
        let br = pressed_rect(ui, &resp, back);
        p.rect_filled(br, 18.0, btn_c());
        hover_tint(ui, &resp, br, 18.0);
        chevron(&p, pos2(br.left() + 18.0, br.center().y), -1.0, TEXT, 1.6);
        p.text(pos2(br.left() + 30.0, br.center().y), Align2::LEFT_CENTER, "Back", fnt(13.0, "semi"), TEXT);
        if resp.clicked() {
            self.about = false;
        }
        p.text(pos2(content.center().x, 30.0), Align2::CENTER_CENTER, "About SmoothCat", fnt(19.0, "serif"), TEXT);
        let v = format!("v{VERSION}");
        let cw = text_w(ui, &v, fnt(12.0, "semi")) + 24.0;
        let chip = Rect::from_min_size(pos2(content.right() - 18.0 - cw, 16.0), vec2(cw, 28.0));
        p.rect_filled(chip, 14.0, btn_c());
        p.text(chip.center(), Align2::CENTER_CENTER, v, fnt(12.0, "semi"), MUTED);

        // a centred reading column, 420 in the normal window and up to 560 when wide
        let w = (content.width() - 60.0).min(560.0);
        let col = Rect::from_min_size(pos2(content.center().x - w / 2.0, 80.0), vec2(w, content.height() - 92.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(col), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 12.0);
            card(ui, egui::Margin::same(16.0), |ui| self.app_card(ui));
            card(ui, egui::Margin { left: 16.0, right: 16.0, top: 18.0, bottom: 4.0 }, |ui| self.update_card(ui, now));
            card(ui, egui::Margin::symmetric(16.0, 2.0), |ui| {
                let links = [
                    ("Open source on GitHub", "Star the project, read the code, or contribute", format!("https://github.com/{REPO}")),
                    ("Release notes", "Every version and what changed", format!("https://github.com/{REPO}/releases")),
                    ("Report a problem", "Opens a new issue on GitHub", format!("https://github.com/{REPO}/issues/new")),
                ];
                for (i, (l, d, url)) in links.iter().enumerate() {
                    let r = alloc(ui, 46.0);
                    let resp = ui.interact(r, Id::new(("about_link", i)), Sense::click());
                    hover_tint(ui, &resp, r.expand2(vec2(8.0, -2.0)), 8.0);
                    label_desc(ui.painter(), r.left(), r.center().y, r.width() - 30.0, l, d);
                    ext_arrow(ui.painter(), pos2(r.right() - 8.0, r.center().y), MUTED);
                    if i < 2 {
                        sep(ui.painter(), r);
                    }
                    if resp.clicked() {
                        open_url(url);
                    }
                }
            });
        });
    }

    fn app_card(&self, ui: &mut Ui) {
        let r = alloc(ui, 56.0);
        let p = ui.painter();
        self.surfer(p, Rect::from_min_size(r.min, vec2(56.0, 56.0)));
        let chip_t = format!("Version {VERSION}");
        let cw = text_w(ui, &chip_t, fnt(12.0, "semi")) + 20.0;
        let chip = Rect::from_min_size(pos2(r.right() - cw, r.center().y - 12.0), vec2(cw, 24.0));
        p.rect_filled(chip, 12.0, TAG);
        p.text(chip.center(), Align2::CENTER_CENTER, chip_t, fnt(12.0, "semi"), TAG_TEXT);
        let x = r.left() + 70.0;
        let g = p.layout("Smooth, steady wheel scrolling in every program.".into(), fnt(12.0, "reg"), MUTED, chip.left() - 12.0 - x);
        let top = r.center().y - (24.0 + g.size().y) / 2.0;
        p.text(pos2(x, top), Align2::LEFT_TOP, "SmoothCat", fnt(17.0, "bold"), TEXT);
        p.galley(pos2(x, top + 24.0), g, MUTED);
    }

    fn update_card(&mut self, ui: &mut Ui, now: f64) {
        let upd = self.upd();
        let rel = update::STATE.lock().unwrap().rel.clone().unwrap_or_default();
        let checked = update::checked_text().map_or("Not checked yet".into(), |t| format!("Last checked {t}"));
        let (title, sub, btn): (String, String, &str) = match upd {
            Upd::UpToDate => ("You are up to date".into(), checked, "Check for updates"),
            Upd::Checking => ("Checking for updates".into(), "Asking GitHub for the latest version".into(), "Checking"),
            Upd::Available => (format!("Version {} is available", rel.version), format!("Released {} · {}", rel.date, rel.size), "Update now"),
            Upd::Downloading(f) => (format!("Downloading {}", rel.version), format!("{}% · you can keep using SmoothCat", (f * 100.0) as i32), "Cancel"),
            Upd::Ready => ("Ready to install".into(), "SmoothCat restarts for a moment".into(), "Restart and update"),
            Upd::Error => ("Could not check for updates".into(), "Check your connection, then try again".into(), "Try again"),
        };
        let r = alloc(ui, 36.0);
        let p = ui.painter().clone();
        // icon
        let c = pos2(r.left() + 18.0, r.center().y);
        let ir = Rect::from_center_size(c, vec2(36.0, 36.0));
        match upd {
            Upd::UpToDate | Upd::Checking => {
                p.circle_filled(c, 18.0, rgba(155, 140, 245, 0.16));
                p.circle_stroke(c, 17.5, Stroke::new(1.0_f32, rgba(200, 188, 255, 0.24)));
                if upd == Upd::UpToDate {
                    check(&p, c, ACCENT);
                } else {
                    let a0 = if animations_on() { (now.fract() as f32) * std::f32::consts::TAU } else { 0.0 };
                    let pts: Vec<Pos2> = (0..=27).map(|i| { let a = a0 + i as f32 / 36.0 * std::f32::consts::TAU; c + vec2(a.cos(), a.sin()) * 7.0 }).collect();
                    p.add(Shape::line(pts, Stroke::new(1.8_f32, ACCENT)));
                }
            }
            Upd::Available | Upd::Downloading(_) | Upd::Ready => {
                brand_rr(&p, ir, 18.0);
                if upd == Upd::Ready { check(&p, c, Color32::WHITE) } else { download_glyph(&p, c, Color32::WHITE) }
            }
            Upd::Error => {
                p.circle_filled(c, 18.0, rgba(242, 182, 208, 0.13));
                round_image(&p, self.cat.id(), c, 17.0);
                p.circle_stroke(c, 17.5, Stroke::new(1.0_f32, rgba(242, 182, 208, 0.30)));
            }
        }
        // button
        let bw = text_w(ui, btn, fnt(13.0, "semi")) + 32.0;
        let br = Rect::from_min_size(pos2(r.right() - bw, r.top()), vec2(bw, 36.0));
        let clicked = match upd {
            Upd::Checking => {
                p.rect_filled(br, 11.0, btn_c().gamma_multiply(0.6));
                p.text(br.center(), Align2::CENTER_CENTER, btn, fnt(13.0, "semi"), MUTED);
                false
            }
            Upd::Available | Upd::Ready => primary(ui, br, btn, 13.0),
            _ => plain(ui, br, btn),
        };
        label_desc(&p, r.left() + 48.0, r.center().y, br.left() - 12.0 - r.left() - 48.0, &title, &sub);
        if clicked {
            match upd {
                Upd::UpToDate | Upd::Error => update::check(),
                Upd::Available => update::download(),
                Upd::Downloading(_) => update::cancel(), // the temp file is deleted
                Upd::Ready => update::install(),
                Upd::Checking => {}
            }
        }
        // extras under the row
        match upd {
            Upd::Available => {
                ui.add_space(14.0);
                let w = ui.available_width();
                let g = ui.fonts(|f| f.layout(rel.notes.clone(), fnt(12.0, "reg"), MUTED, w - 24.0));
                let b = alloc(ui, 12.0 + 20.0 + g.size().y + 12.0);
                p.rect_filled(b, 10.0, ctrl());
                p.text(pos2(b.left() + 12.0, b.top() + 12.0), Align2::LEFT_TOP, format!("What is new in {}", rel.version), fnt(12.0, "semi"), TEXT);
                p.galley(pos2(b.left() + 12.0, b.top() + 32.0), g, MUTED);
            }
            Upd::Downloading(f) => {
                ui.add_space(16.0);
                let b = alloc(ui, 4.0);
                p.rect_filled(b, 2.0, rail());
                let fr = Rect::from_min_size(b.min, vec2(b.width() * f.clamp(0.0, 1.0), 4.0));
                if fr.width() > 0.5 {
                    grad_rr(&p, fr, 2.0, false, |q| lin(b, 90.0, &[(0.0, PINK), (1.0, hex(0x7A6DF0))], q));
                }
            }
            _ => {}
        }
        // Check automatically, inside the same card
        let s = alloc(ui, 16.0);
        sep(&p, s);
        let d = "Each time SmoothCat starts, and once a week. Nothing installs without you.";
        let w = ui.available_width() - 56.0;
        let h = (desc_height(ui, d, w) + 16.0).max(52.0);
        let r = alloc(ui, h);
        label_desc(&p, r.left(), r.center().y, w, "Check automatically", d);
        let mut auto = update::AUTO.load(Relaxed);
        switch(ui, Rect::from_min_size(pos2(r.right() - 44.0, r.center().y - 12.0), vec2(44.0, 24.0)), &mut auto);
        update::AUTO.store(auto, Relaxed);
    }

    // ----- the "Feel the glide" page -----

    fn full_view(&mut self, ui: &mut Ui, cfg: &mut Config, win: Rect, content: Rect) {
        let p = ui.painter().clone();
        let s = *self.profile(cfg);
        let v = vals(&s);

        // top bar
        let bw = 10.0 + 16.0 + 4.0 + text_w(ui, "Back", fnt(14.0, "semi")) + 14.0;
        let back = Rect::from_min_size(pos2(14.0, 12.0), vec2(bw, 38.0));
        let resp = ui.interact(back, Id::new("back"), Sense::click());
        p.rect_filled(back, 19.0, ctrl());
        hover_tint(ui, &resp, back, 19.0);
        chevron(&p, pos2(back.left() + 18.0, back.center().y), -1.0, ACCENT, 2.0);
        p.text(pos2(back.left() + 30.0, back.center().y), Align2::LEFT_CENTER, "Back", fnt(14.0, "semi"), TEXT);
        if resp.clicked() {
            self.try_open = false;
        }
        p.text(pos2(content.center().x, 31.0), Align2::CENTER_CENTER, "Try your settings", fnt(19.0, "serif"), TEXT);
        let info = format!("{} ms · {} px", v[1], v[0]);
        let iw = (text_w(ui, &info, fnt(12.0, "semi")) + 20.0).max(64.0);
        let ir = Rect::from_min_size(pos2(content.right() - 14.0 - iw, 12.0), vec2(iw, 38.0));
        p.rect_filled(ir, 19.0, ctrl());
        p.text(ir.center(), Align2::CENTER_CENTER, info, fnt(12.0, "semi"), ACCENT);

        // the scrolling page
        let page = Rect::from_min_max(pos2(12.0, 62.0), content.max - vec2(12.0, 12.0));
        // Wide windows: the reading column becomes a card with the app's gradient border, sitting
        // on a deeper page with sparkles drifting up the margins.
        let side = ((page.width() - 2.0 - 760.0) / 2.0).max(0.0);
        let wide = side > 40.0;
        let deep = mix(PAGE, Color32::BLACK, 0.28);
        p.rect_filled(page, 22.0, if wide { deep } else { PAGE });
        if wide {
            let dim = egui::lerp(0.3..=1.0, ease_bool(ui.ctx(), Id::new("stars_dim"), cfg.enabled, 0.32));
            self.side_stars(&p.with_clip_rect(page.shrink(1.0)), page, side, dim);
        }
        let mut ns = s;
        let mut close = false;
        let mut flip = false; // the hero's Full screen button
        let fresh = std::mem::take(&mut self.try_fresh);
        let out = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(page.shrink(1.0)), |ui| {
            let mut sa = egui::ScrollArea::vertical()
                .id_salt("feel_page")
                .auto_shrink([false; 2])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden); // ours is drawn below
            if fresh {
                sa = sa.vertical_scroll_offset(0.0);
            }
            sa.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                // reading column: fills small windows, stays centred and readable on wide ones
                let side = ((ui.available_width() - 760.0) / 2.0).max(0.0);
                let pad = if wide { 24.0 } else { 0.0 };
                egui::Frame::none().inner_margin(egui::Margin { left: side, right: side, top: pad, bottom: pad }).show(ui, |ui| {
                    let card = egui::Frame::none().fill(if wide { PAGE } else { Color32::TRANSPARENT }).rounding(20.0).show(ui, |ui| {
                        self.page_content(ui, &mut ns, &cfg.def, self.sel.is_some(), &mut close, &mut flip);
                    });
                    if wide {
                        let r = card.response.rect;
                        corner_mask(ui.painter(), r, 20.0, |_| deep); // rounds the hero glow's top corners too
                        gradient_ring(ui.painter(), r, 20.0, 0.4); // a quiet edge, not a selection
                    }
                });
            })
        });
        corner_mask(&p, page, 22.0, |q| night(win, q));
        p.rect_stroke(page, 22.0, Stroke::new(1.0_f32, line_c()));
        page_scrollbar(ui, &p, page, out.inner);
        if close {
            self.try_open = false;
        }
        if flip {
            self.toggle_expand();
        }
        if ns != s {
            *self.profile(cfg) = ns;
        }
    }

    /// Sparkles drifting up both margins of the wide full view. Positions come from the clock
    /// alone (no state, nothing spawns): each wraps round far outside the visible page, so none
    /// ever pops in or fades. They ignore scrolling: the page moves, the sky stays.
    fn side_stars(&self, p: &egui::Painter, page: Rect, side: f32, dim: f32) {
        let t = self.star_t;
        let (pad, span) = (30.0, page.height() + 60.0);
        let mut seed = 0x9E37_79B9u32;
        let mut rnd = move |a: f32, b: f32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            a + (seed as f32 / u32::MAX as f32) * (b - a)
        };
        for left in [true, false] {
            for _ in 0..15 {
                let (fx, fy, r) = (rnd(0.1, 0.9), rnd(0.0, 1.0), rnd(4.0, 11.0));
                let (speed, sway, ph, rot0, spin) = (rnd(5.0, 11.0), rnd(3.0, 8.0), rnd(0.0, 6.28), rnd(0.0, 90.0), rnd(-6.0, 6.0));
                let pick = rnd(0.0, 1.0);
                let op = rnd(0.6, 0.95);
                let depth = (r - 4.0) / 7.0; // 0 far .. 1 near
                let x0 = if left { page.left() + fx * side } else { page.right() - side + fx * side };
                let x = x0 + (t * 0.25 + ph).sin() * sway;
                let y = page.top() - pad + (fy * span - t * speed * (0.6 + 0.4 * depth)).rem_euclid(span);
                let col = if pick < 0.5 { Color32::from_rgb(244, 240, 255) } else if pick < 0.75 { PINK } else { ACCENT };
                star(p, pos2(x, y), r, rot0 + spin * t, col.gamma_multiply(op * dim));
            }
        }
    }

    /// Settings view: fixed 480 x 720 (+ title bar). Full view: resizable, never maximised.
    fn window_mode(&mut self, ctx: &egui::Context, scr: Rect) {
        use egui::ViewportCommand as V;
        if self.try_open != self.sized_full {
            self.sized_full = self.try_open;
            if self.try_open {
                ctx.send_viewport_cmd(V::MinInnerSize(vec2(480.0, 720.0 + TB)));
                ctx.send_viewport_cmd(V::Resizable(true));
            } else {
                if self.expanded.is_some() {
                    self.toggle_expand(); // back where it was before expanding, then shrink
                }
                ctx.send_viewport_cmd(V::InnerSize(vec2(480.0, 720.0 + TB)));
                ctx.send_viewport_cmd(V::Resizable(false));
            }
        }
        if ctx.input(|i| i.viewport().maximized == Some(true)) {
            ctx.send_viewport_cmd(V::Maximized(false)); // e.g. Aero Snap to the top edge
        }
        if !self.try_open || self.expanded.is_some() {
            return;
        }
        // no Windows frame, so the edges are ours: resize from any side or corner
        let Some(q) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let e = 6.0;
        let (l, r, t, b) = (q.x < e, q.x > scr.right() - e, q.y < 3.0, q.y > scr.bottom() - e);
        use egui::{CursorIcon as C, ResizeDirection as D};
        let hit = match (t, b, l, r) {
            (true, _, true, _) => Some((D::NorthWest, C::ResizeNorthWest)),
            (true, _, _, true) => Some((D::NorthEast, C::ResizeNorthEast)),
            (_, true, true, _) => Some((D::SouthWest, C::ResizeSouthWest)),
            (_, true, _, true) => Some((D::SouthEast, C::ResizeSouthEast)),
            (true, ..) => Some((D::North, C::ResizeNorth)),
            (_, true, ..) => Some((D::South, C::ResizeSouth)),
            (.., true, _) => Some((D::West, C::ResizeWest)),
            (.., true) => Some((D::East, C::ResizeEast)),
            _ => None,
        };
        if let Some((d, c)) = hit {
            ctx.set_cursor_icon(c);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(V::BeginResize(d));
            }
        }
    }

    /// Full view only: fill the monitor's work area (taskbar stays visible), or go back.
    /// Done by hand rather than with Windows' maximise, which frameless windows get wrong.
    fn toggle_expand(&mut self) {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
        let me: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
        unsafe {
            let h = FindWindowW(std::ptr::null(), me.as_ptr());
            if h.is_null() {
                return;
            }
            let set = |r: [i32; 4]| SetWindowPos(h, std::ptr::null_mut(), r[0], r[1], r[2] - r[0], r[3] - r[1], SWP_NOZORDER | SWP_NOACTIVATE);
            if let Some(r) = self.expanded.take() {
                set(r);
                return;
            }
            let mut wr: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut wr);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
            self.expanded = Some([wr.left, wr.top, wr.right, wr.bottom]);
            let w = mi.rcWork;
            set([w.left, w.top, w.right, w.bottom]);
        }
    }

    /// Our title bar: the night sky continues under it, drag anywhere to move, Windows-style
    /// minimise and close (close hides to the tray, like before). In the full view there is also
    /// an expand button (fill the screen / back), and double-clicking the bar does the same.
    fn title_bar(&mut self, ctx: &egui::Context, scr: Rect) {
        let mut flip = false;
        egui::Area::new(Id::new("titlebar")).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            let bar = Rect::from_min_size(Pos2::ZERO, vec2(scr.width(), TB));
            ui.set_min_size(bar.size());
            let p = ui.painter().with_clip_rect(scr);
            grid_fill(&p, bar, 12, 2, |q| night(scr, q));
            self.icon(&p, Rect::from_min_size(pos2(10.0, 8.0), vec2(16.0, 16.0)), false); // head-and-mouse: crisper at 16 px
            p.text(pos2(34.0, TB / 2.0), Align2::LEFT_CENTER, TITLE, fnt(12.0, "semi"), MUTED);
            let bw = 46.0;
            // Windows order: minimise, maximise (full view only), close
            let n = if self.try_open { 3.0 } else { 2.0 };
            let min = Rect::from_min_size(pos2(bar.right() - n * bw, 0.0), vec2(bw, TB));
            let cls = Rect::from_min_size(pos2(bar.right() - bw, 0.0), vec2(bw, TB));
            let exp = Rect::from_min_size(pos2(bar.right() - 2.0 * bw, 0.0), vec2(bw, TB));
            let left_of = min.left();
            let drag = ui.interact(Rect::from_min_max(bar.min, pos2(left_of, TB)), Id::new("tb_drag"), Sense::click_and_drag());
            if self.try_open && drag.double_clicked() {
                flip = true;
            } else if self.expanded.is_none() && drag.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); // an expanded window stays put
            }
            if self.try_open {
                let re = ui.interact(exp, Id::new("tb_exp"), Sense::click());
                let he = ease_bool(ctx, Id::new("tb_exp_h"), re.hovered(), 0.12);
                p.rect_filled(exp, 0.0, rgba(255, 255, 255, 0.08 * he));
                let k = Stroke::new(1.0_f32, mix(MUTED, TEXT, he));
                let c = exp.center();
                fs_icon(&p, c, self.expanded.is_some(), k.color, 1.0);
                if re.clicked() {
                    flip = true;
                }
                re.on_hover_text(if self.expanded.is_some() { "Exit full screen" } else { "Full screen" });
            }
            let rm = ui.interact(min, Id::new("tb_min"), Sense::click());
            let rc = ui.interact(cls, Id::new("tb_close"), Sense::click());
            let hm = ease_bool(ctx, Id::new("tb_min_h"), rm.hovered(), 0.12);
            let hc = ease_bool(ctx, Id::new("tb_close_h"), rc.hovered(), 0.12);
            p.rect_filled(min, 0.0, rgba(255, 255, 255, 0.08 * hm));
            p.rect_filled(cls, 0.0, rgba(196, 43, 28, hc * if rc.is_pointer_button_down_on() { 0.8 } else { 1.0 }));
            let k = Stroke::new(1.0_f32, mix(MUTED, TEXT, hm));
            p.hline(min.center().x - 5.0..=min.center().x + 5.0, min.center().y + 0.5, k);
            let (c, k) = (cls.center(), Stroke::new(1.0_f32, mix(MUTED, Color32::WHITE, hc)));
            p.line_segment([c - vec2(5.0, 5.0), c + vec2(5.0, 5.0)], k);
            p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], k);
            if rm.clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            if rc.clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close); // -> hide to tray (update)
            }
            // a hairline round the window: Windows 10 gives frameless windows no edge of their own
            p.rect_stroke(scr.shrink(0.5), 0.0, Stroke::new(1.0_f32, rgba(200, 188, 255, 0.14)));
        });
        if flip {
            self.toggle_expand();
        }
    }

    fn page_content(&self, ui: &mut Ui, s: &mut Settings, def: &Settings, is_app: bool, close: &mut bool, flip: &mut bool) {
        let w = ui.available_width();
        let v = vals(s);
        let para = |ui: &mut Ui, t: &str, size: f32, c: Color32| {
            ui.add(egui::Label::new(egui::RichText::new(t).font(fnt(size, "reg")).color(c).line_height(Some(size * 1.7))).wrap());
        };
        let h2 = |ui: &mut Ui, t: &str, top: f32| {
            ui.add_space(top);
            ui.add(egui::Label::new(egui::RichText::new(t).font(fnt(26.0, "serif")).color(TEXT).extra_letter_spacing(-0.39).line_height(Some(30.0))).wrap());
        };

        // hero, with its glow painted behind once its height is known
        let glow = ui.painter().add(Shape::Noop);
        let mut fs_btn = None;
        let top = ui.cursor().min;
        egui::Frame::none().inner_margin(egui::Margin { left: 24.0, right: 24.0, top: 30.0, bottom: 10.0 }).show(ui, |ui| {
            ui.set_width(w - 48.0);
            let (ir, _) = ui.allocate_exact_size(vec2(68.0, 68.0), Sense::hover());
            {
                // a clear, labelled way into (and out of) full screen, top right of the hero
                // (painted further down, over the hero's sparkles)
                let label = if self.expanded.is_some() { "Exit full screen" } else { "Full screen" };
                let bw = 8.0 + 8.0 + 5.0 + text_w(ui, label, fnt(10.5, "semi")) + 9.0;
                let br = Rect::from_min_size(pos2(top.x + w - 12.0 - bw, top.y + 10.0), vec2(bw, 22.0));
                fs_btn = Some((ui.interact(br, Id::new("hero_fs"), Sense::click()), label));
            }
            shadow(ui.painter(), ir.shrink(8.0).translate(vec2(0.0, 8.0)), 16.0, 0.0, 16.0, rgba(110, 99, 232, 0.45));
            self.surfer(ui.painter(), ir);
            ui.add_space(14.0);
            ui.add(egui::Label::new(egui::RichText::new("Feel the glide").font(fnt(38.0, "serif")).color(TEXT).extra_letter_spacing(-0.76)).wrap());
            ui.add_space(12.0);
            ui.scope(|ui| {
                ui.set_max_width(360.0);
                ui.add(egui::Label::new(egui::RichText::new("Scroll this page with your mouse wheel. It moves with the settings you just chose, so what you feel here is what every app will feel like.").font(fnt(16.0, "reg")).color(MUTED).line_height(Some(25.6))).wrap());
            });
            ui.add_space(16.0);
            let chips = [format!("Distance {} px", v[0]), format!("Glide {} ms", v[1]), format!("Speed-up {} ms", v[2]), format!("Max {}×", v[3]), format!("Coast {}×", v[4])];
            let mut x = 0.0;
            let mut rows = vec![vec![]];
            for c in &chips {
                let cw = text_w(ui, c, fnt(12.5, "semi")) + 22.0;
                if x + cw > ui.available_width() && x > 0.0 {
                    rows.push(vec![]);
                    x = 0.0;
                }
                rows.last_mut().unwrap().push((c.clone(), cw));
                x += cw + 6.0;
            }
            for (i, row) in rows.iter().enumerate() {
                let r = alloc(ui, 26.0);
                let mut x = r.left();
                for (c, cw) in row {
                    let cr = Rect::from_min_size(pos2(x, r.top()), vec2(*cw, 26.0));
                    ui.painter().rect_filled(cr, 13.0, ctrl());
                    ui.painter().text(cr.center(), Align2::CENTER_CENTER, c, fnt(12.5, "semi"), TEXT);
                    x += cw + 6.0;
                }
                if i + 1 < rows.len() {
                    ui.add_space(6.0);
                }
            }
        });
        let hero = Rect::from_min_max(top, pos2(top.x + w, ui.cursor().min.y));
        {
            let mut shapes = vec![];
            let mut m = Mesh::default();
            let (nx, ny) = (12usize, 10usize);
            let glowc = |q: Pos2| {
                let rad = |cx: f32, cy: f32, rx: f32, ry: f32, end: f32| {
                    let d = (((q.x - (hero.left() + cx * hero.width())) / (rx * hero.width())).powi(2) + ((q.y - (hero.top() + cy * hero.height())) / (ry * hero.height())).powi(2)).sqrt();
                    (1.0 - d / end).max(0.0)
                };
                let fade = (1.0 - (q.y - hero.top()) / hero.height()).clamp(0.0, 1.0).powf(0.6); // none left at the bottom edge
                let a = mix(PAGE, rgba(155, 140, 245, 1.0), 0.38 * fade * rad(0.82, 0.0, 0.70, 0.60, 0.70));
                mix(a, rgba(242, 182, 208, 1.0), 0.22 * fade * rad(0.0, 0.30, 0.50, 0.46, 0.72))
            };
            for j in 0..=ny {
                for i in 0..=nx {
                    let q = pos2(hero.left() + hero.width() * i as f32 / nx as f32, hero.top() + hero.height() * j as f32 / ny as f32);
                    m.colored_vertex(q, glowc(q));
                }
            }
            let wv = nx as u32 + 1;
            for j in 0..ny as u32 {
                for i in 0..nx as u32 {
                    let a = j * wv + i;
                    m.add_triangle(a, a + 1, a + wv);
                    m.add_triangle(a + 1, a + wv + 1, a + wv);
                }
            }
            shapes.push(Shape::mesh(m));
            ui.painter().set(glow, Shape::Vec(shapes));
            let k = w / 430.0;
            for (x, y, r, c, o) in [(297.0, 56.0, 12.0, Color32::from_rgb(244, 240, 255), 0.9), (386.0, 86.0, 6.0, PINK, 0.9), (240.0, 27.0, 5.0, ACCENT, 0.8), (28.0, 155.0, 5.0, ACCENT, 0.7)] {
                star(ui.painter(), hero.min + vec2(x * k, y), r, 0.0, c.gamma_multiply(o));
            }
            if let Some((resp, label)) = fs_btn {
                let r = pressed_rect(ui, &resp, resp.rect);
                // ghost button: just icon + label, a soft pill only on hover
                hover_tint(ui, &resp, r, 11.0);
                fs_icon(ui.painter(), pos2(r.left() + 12.0, r.center().y), self.expanded.is_some(), ACCENT, 0.65);
                ui.painter().text(pos2(r.left() + 21.0, r.center().y), Align2::LEFT_CENTER, label, fnt(10.5, "semi"), if resp.hovered() { TEXT } else { MUTED });
                if resp.clicked() {
                    *flip = true;
                }
            }
        }

        egui::Frame::none().inner_margin(egui::Margin { left: 24.0, right: 24.0, top: 18.0, bottom: 30.0 }).show(ui, |ui| {
            ui.set_width(w - 48.0);
            let cw = ui.available_width();
            h2(ui, "A page worth scrolling", 12.0);
            ui.add_space(10.0);
            para(ui, "Each notch of the wheel moves this page by your Distance setting, and every move glides for as long as your Glide length says. Click the wheel quickly and the moves add up, so a fast flick travels further than a slow one. When you stop, the page coasts to a rest.", 15.5, TEXT);

            // quote
            ui.add_space(22.0);
            let qtop = ui.cursor().min.y;
            ui.horizontal_top(|ui| {
                ui.add_space(21.0);
                ui.vertical(|ui| {
                    ui.set_max_width(cw - 21.0);
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(egui::RichText::new("A good glide is one you stop noticing.").font(fnt(21.0, "serifi")).color(TEXT).line_height(Some(28.0))).wrap());
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(egui::RichText::new("If you forget it is there, it is set well.").font(fnt(13.5, "reg")).color(MUTED)).wrap());
                    ui.add_space(4.0);
                });
            });
            let qr = Rect::from_min_max(pos2(ui.min_rect().left(), qtop), pos2(ui.min_rect().left() + 3.0, ui.cursor().min.y));
            grad_rr(ui.painter(), qr, 0.0, true, |q| lin(qr, 180.0, &[(0.0, hex(0x9B8CF5)), (1.0, PINK)], q));

            // night sky
            ui.add_space(26.0);
            let (sky, _) = ui.allocate_exact_size(vec2(cw, cw * 168.0 / 400.0), Sense::hover());
            self.night_sky(ui.painter(), sky);
            ui.add_space(8.0);
            para(ui, "Everything below is here to give you room to scroll.", 12.5, MUTED);

            h2(ui, "Three things to try", 34.0);
            ui.add_space(14.0);
            for (i, (t, d)) in [
                ("Flick fast", "Spin the wheel quickly. The page picks up speed inside your Speed-up window, then coasts to a stop."),
                ("Click once, slowly", "One notch moves the page by your Distance setting. Compare how far it goes with the flick."),
                ("Reach for the keys", "Arrow keys, Page Down, Home and End glide the same way."),
            ]
            .iter()
            .enumerate()
            {
                if i > 0 {
                    ui.add_space(10.0);
                }
                egui::Frame::none().fill(ctrl()).rounding(18.0).inner_margin(egui::Margin::symmetric(16.0, 14.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        let (br, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                        grad_rr(ui.painter(), br, 15.0, true, |q| lin(br, 135.0, &[(0.0, hex(0x8E80F2)), (1.0, hex(0x6E63E8))], q));
                        ui.painter().text(br.center(), Align2::CENTER_CENTER, (i + 1).to_string(), fnt(16.0, "serif"), Color32::WHITE);
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.set_max_width(ui.available_width());
                            ui.add(egui::Label::new(egui::RichText::new(*t).font(fnt(15.5, "bold")).color(TEXT).line_height(Some(22.0))));
                            ui.add_space(2.0);
                            ui.add(egui::Label::new(egui::RichText::new(*d).font(fnt(14.0, "reg")).color(MUTED).line_height(Some(21.7))).wrap());
                        });
                    });
                });
            }

            h2(ui, "Tune it right here", 36.0);
            ui.add_space(10.0);
            para(ui, "Drag a slider, then scroll this page again. The numbers at the top of this page follow along, so you never have to go back to compare.", 15.5, TEXT);
            ui.add_space(22.0);
            for (k, sp) in SPECS.iter().enumerate() {
                if k > 0 {
                    ui.add_space(26.0);
                }
                let r = alloc(ui, 20.0);
                let p = ui.painter().clone();
                let lr = p.text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, sp.label, fnt(14.5, "bold"), TEXT);
                let val = *field(s, k);
                if is_app && (val - vals(def)[k]).abs() > 0.5 {
                    p.circle_filled(pos2(lr.right() + 9.0, r.center().y), 3.0, PINK);
                }
                p.text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, format!("{}{}", val, sp.unit), fnt(14.5, "bold"), ACCENT);
                ui.add_space(1.0);
                let r = alloc(ui, 18.0);
                p.text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, sp.desc, fnt(13.0, "reg"), MUTED);
                ui.add_space(10.0);
                let r = alloc(ui, 20.0);
                slider(ui, r, field(s, k), sp.lo, sp.hi);
                ui.add_space(10.0);
                for (sym, fix, dir) in sp.hints {
                    let r = alloc(ui, 32.0);
                    p.text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, sym, fnt(14.5, "reg"), TEXT);
                    let br = Rect::from_min_size(pos2(r.right() - 150.0, r.center().y - 15.0), vec2(150.0, 30.0));
                    let ac = pos2(br.left() - 10.0 - 7.0, r.center().y);
                    let st = Stroke::new(1.6_f32, MUTED);
                    p.line_segment([ac - vec2(5.0, 0.0), ac + vec2(5.0, 0.0)], st);
                    p.line_segment([ac + vec2(1.0, -4.0), ac + vec2(5.0, 0.0)], st);
                    p.line_segment([ac + vec2(1.0, 4.0), ac + vec2(5.0, 0.0)], st);
                    let resp = ui.interact(br, Id::new(("fix", k, fix)), Sense::click());
                    p.rect_filled(br, 12.0, ctrl());
                    hover_tint(ui, &resp, br, 12.0);
                    p.text(br.center(), Align2::CENTER_CENTER, fix, fnt(13.0, "bold"), ACCENT);
                    if resp.clicked() {
                        let f = field(s, k);
                        *f = (*f + dir * ((sp.hi - sp.lo) / 10.0).round().max(1.0)).clamp(sp.lo, sp.hi);
                    }
                }
            }

            h2(ui, "Per app, and out of the way of games", 38.0);
            ui.add_space(10.0);
            para(ui, "Some apps want a different feel. A code editor can be nicer with a short glide, while a browser is lovely with a long one. Give an app its own profile from the Apps tab and everything else keeps using Default.", 15.5, TEXT);
            ui.add_space(12.0);
            para(ui, "SmoothCat also steps aside while a game is running, so it never changes how a game feels. You can turn that off on the System tab.", 15.5, TEXT);

            h2(ui, "Reading, for real", 38.0);
            ui.add_space(10.0);
            drop_cap(ui, 'L', "ong pages are where smoothness matters most. Notes, reports, logs, chat history and long articles all ask your eyes to follow a moving line for a long time. Gliding keeps your place, because the content moves with you instead of teleporting.");
            ui.add_space(12.0);
            para(ui, "Think of a long contract or a spreadsheet with a hundred columns. With a jump, you spend a moment finding where you were. With a glide, you never lost it. Take your time here. Scroll slowly, scroll fast, flick and stop, and see whether it feels the way you want your computer to feel all day.", 15.5, TEXT);

            // divider
            ui.add_space(34.0);
            let r = alloc(ui, 16.0);
            let p = ui.painter().clone();
            p.hline(r.left()..=(r.center().x - 20.0), r.center().y, Stroke::new(1.0_f32, line_c()));
            p.hline((r.center().x + 20.0)..=r.right(), r.center().y, Stroke::new(1.0_f32, line_c()));
            star(&p, r.center(), 7.0, 0.0, ACCENT);

            // the end card
            ui.add_space(28.0);
            let end_bg = ui.painter().add(Shape::Noop);
            let er = egui::Frame::none().inner_margin(egui::Margin { left: 20.0, right: 20.0, top: 26.0, bottom: 22.0 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    let (ir, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                    shadow(ui.painter(), ir.shrink(8.0).translate(vec2(0.0, 6.0)), 14.0, 0.0, 12.0, rgba(110, 99, 232, 0.4));
                    self.surfer(ui.painter(), ir);
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("That is the end").font(fnt(24.0, "serif")).color(TEXT));
                    ui.add_space(6.0);
                    ui.scope(|ui| {
                        ui.set_max_width(300.0);
                        ui.add(egui::Label::new(egui::RichText::new("Scroll back up to feel the same glide in the other direction. Nothing here needs a restart, it all applies as you move a slider.").font(fnt(14.5, "reg")).color(MUTED).line_height(Some(23.0))).wrap());
                    });
                    ui.add_space(16.0);
                    let bw = text_w(ui, "Back to settings", fnt(14.5, "bold")) + 44.0;
                    let (br, _) = ui.allocate_exact_size(vec2(bw, 42.0), Sense::hover());
                    if primary(ui, br, "Back to settings", 14.5) {
                        *close = true;
                    }
                });
            });
            let r = er.response.rect;
            let mut m = Mesh::default();
            let (nx, ny) = (10usize, 8usize);
            for j in 0..=ny {
                for i in 0..=nx {
                    let q = pos2(r.left() + r.width() * i as f32 / nx as f32, r.top() + r.height() * j as f32 / ny as f32);
                    let d = (((q.x - r.center().x) / (0.9 * r.width())).powi(2) + ((q.y - r.top()) / r.height()).powi(2)).sqrt();
                    m.colored_vertex(q, mix(mix(PAGE, Color32::WHITE, 0.06), rgba(155, 140, 245, 1.0), 0.30 * (1.0 - d / 0.75).max(0.0)));
                }
            }
            let wv = nx as u32 + 1;
            for j in 0..ny as u32 {
                for i in 0..nx as u32 {
                    let a = j * wv + i;
                    m.add_triangle(a, a + 1, a + wv);
                    m.add_triangle(a + 1, a + wv + 1, a + wv);
                }
            }
            ui.painter().set(end_bg, Shape::Vec(vec![Shape::mesh(m)]));
            corner_mask(ui.painter(), r, 22.0, |_| PAGE);
        });
    }

    fn night_sky(&self, p: &egui::Painter, r: Rect) {
        let k = r.width() / 400.0;
        let o = r.min.to_vec2();
        let at = |x: f32, y: f32| r.min + vec2(x, y) * k;
        grid_fill(p, r, 1, 12, |q| lin(r, 180.0, &[(0.0, hex(0x2B2362)), (0.55, hex(0x6E63E8)), (1.0, PINK)], q));
        p.circle_filled(at(312.0, 48.0), 17.0 * k, hex(0xFFF6FB));
        p.circle_filled(at(320.0, 42.0), 15.0 * k, rgba(110, 99, 232, 0.55));
        for (x, y, s, c) in [(70.0, 40.0, 10.0, Color32::WHITE), (168.0, 67.0, 5.0, rgba(255, 255, 255, 0.9)), (236.0, 29.0, 5.0, PINK), (28.0, 90.0, 4.0, ACCENT), (372.0, 108.0, 4.0, rgba(255, 255, 255, 0.8))] {
            star(p, at(x, y), s * k, 0.0, c);
        }
        let h1 = sample(&[[pos2(0.0, 118.0), pos2(60.0, 92.0), pos2(120.0, 96.0), pos2(190.0, 112.0)], [pos2(190.0, 112.0), pos2(250.0, 126.0), pos2(320.0, 96.0), pos2(400.0, 108.0)]], o, k);
        let (t1, b) = (r.top() + 92.0 * k, r.bottom());
        strip(p, &h1, |_| b, |y| mix(hex(0x4B3FB8), hex(0x2A2270), (y - t1) / (b - t1)));
        let h2 = sample(&[[pos2(0.0, 142.0), pos2(80.0, 124.0), pos2(150.0, 130.0), pos2(220.0, 142.0)], [pos2(220.0, 142.0), pos2(290.0, 154.0), pos2(350.0, 136.0), pos2(400.0, 140.0)]], o, k);
        let t2 = r.top() + 124.0 * k;
        strip(p, &h2, |_| b, |y| mix(hex(0x2F2780), hex(0x1B1640), (y - t2) / (b - t2)));
        corner_mask(p, r, 18.0, |_| PAGE);
    }
}
