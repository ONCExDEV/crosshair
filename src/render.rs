//! Software renderer. The crosshair is drawn once per change into a small
//! bitmap; there is no render loop.

use crate::art::{self, Cap, Gradient, Join, Layer, Style};
use crate::config::Profile;
use tiny_skia::*;

/// Premultiplied RGBA frame.
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// Premultiplied BGRA, as expected by `UpdateLayeredWindow`.
    pub fn to_bgra(&self) -> Vec<u8> {
        let mut v = self.rgba.clone();
        for px in v.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        v
    }
}

fn load_image(p: &Profile) -> Option<Pixmap> {
    if !p.use_image || p.image_path.is_empty() {
        return None;
    }
    Pixmap::load_png(&p.image_path).ok()
}

/// Distance from the middle to the furthest pixel that gets drawn.
fn extent(p: &Profile, layers: &[Layer], img: &Option<Pixmap>) -> f32 {
    let image = img.as_ref().map(|i| i.width().max(i.height()) as f32 * p.image_scale / 2.0).unwrap_or(0.0);
    let outline = if p.outline { p.outline_thick as f32 * 2.0 } else { 0.0 };
    let glow = if p.glow { p.glow_size * 1.6 } else { 0.0 };
    let art = layers.iter().filter(|l| !l.hidden && !l.erase).map(|l| l.reach()).fold(0.0, f32::max);
    image.max(if art > 0.0 { art + outline.max(glow) + 1.0 } else { 0.0 })
}

fn paint(c: [u8; 4], aa: bool) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = aa;
    p
}

fn gradient(l: &Layer, b: Rect) -> Option<Shader<'static>> {
    let b = l.span.and_then(|[x0, y0, x1, y1]| Rect::from_ltrb(x0, y0, x1, y1)).unwrap_or(b);
    let stop = |t: f32, c: [u8; 4]| GradientStop::new(t, Color::from_rgba8(c[0], c[1], c[2], (c[3] as f32 * l.opacity) as u8));
    let stops = match l.gradient {
        Gradient::None => return None,
        Gradient::Rainbow => (0..=6).map(|k| stop(k as f32 / 6.0, art::shift_hue([255, 40, 60, l.color[3]], k as f32 * 60.0))).collect(),
        _ => vec![stop(0.0, l.color), stop(1.0, l.color2)],
    };
    let mid = Point::from_xy((b.left() + b.right()) / 2.0, (b.top() + b.bottom()) / 2.0);
    let half = (b.width().max(b.height()) / 2.0).max(0.5);
    if l.gradient == Gradient::Radial {
        return RadialGradient::new(mid, mid, half, stops, SpreadMode::Pad, Transform::identity());
    }
    let d = art::polar(half, l.angle);
    LinearGradient::new(mid - d, mid + d, stops, SpreadMode::Pad, Transform::identity())
}

/// A layer as areas to fill: the inside, the line, or both.
struct Area {
    path: Path,
    rule: FillRule,
    color: [u8; 4],
    gradient: bool,
}

fn areas(l: &Layer, scale: f32) -> Vec<Area> {
    let Some(path) = l.build() else { return Vec::new() };
    let mut v = Vec::new();
    if l.has_fill() {
        let rule = if l.holes { FillRule::EvenOdd } else { FillRule::Winding };
        let only = l.style == Style::Fill;
        v.push(Area { path: path.clone(), rule, color: if only { l.color } else { l.fill_color }, gradient: only });
    }
    if l.has_line() {
        let stroke = Stroke {
            width: l.width,
            line_cap: match l.cap {
                Cap::Flat => LineCap::Butt,
                Cap::Round => LineCap::Round,
                Cap::Square => LineCap::Square,
            },
            line_join: line_join(l),
            ..Default::default()
        };
        let dashed = (l.dash > 0.0).then(|| StrokeDash::new(vec![l.dash, l.dash_gap], 0.0)).flatten().and_then(|d| path.dash(&d, scale));
        if let Some(path) = dashed.unwrap_or(path).stroke(&stroke, scale) {
            v.push(Area { path, rule: FillRule::Winding, color: l.color, gradient: true });
        }
    }
    v
}

fn line_join(l: &Layer) -> LineJoin {
    match l.join {
        Join::Sharp => LineJoin::Miter,
        Join::Round => LineJoin::Round,
        Join::Cut => LineJoin::Bevel,
    }
}

/// One step of a box blur over the rows, written out as columns. Doing it
/// twice blurs both directions and puts the picture back upright.
fn blur_rows(src: &[[u8; 4]], dst: &mut [[u8; 4]], w: usize, h: usize, r: usize) {
    let div = 2 * r as u32 + 1;
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let mut sum = [0u32; 4];
        for px in &row[..r.min(w)] {
            for c in 0..4 {
                sum[c] += px[c] as u32;
            }
        }
        for x in 0..w {
            if let Some(px) = row.get(x + r) {
                for c in 0..4 {
                    sum[c] += px[c] as u32;
                }
            }
            if x > r {
                let px = &row[x - r - 1];
                for c in 0..4 {
                    sum[c] -= px[c] as u32;
                }
            }
            dst[x * h + y] = sum.map(|s| ((s + div / 2) / div) as u8);
        }
    }
}

/// Three box blurs look the same as a Gaussian blur, at a fixed cost per pixel.
fn blur(pm: &mut Pixmap, radius: f32, strength: f32) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let r = (radius.round() as usize).max(1);
    let mut a: Vec<[u8; 4]> = pm.data().chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
    let mut b = vec![[0u8; 4]; a.len()];
    for _ in 0..3 {
        blur_rows(&a, &mut b, w, h, r);
        blur_rows(&b, &mut a, h, w, r);
    }
    for (out, px) in pm.data_mut().chunks_exact_mut(4).zip(&a) {
        // Keep the color when brightening would go past fully opaque.
        let gain = if px[3] > 0 { strength.min(255.0 / px[3] as f32) } else { 0.0 };
        for c in 0..4 {
            out[c] = (px[c] as f32 * gain) as u8;
        }
        for c in 0..3 {
            out[c] = out[c].min(out[3]);
        }
    }
}

/// Draws the layers into `target`: glow at the back, then all outlines, then
/// the shapes, so an outline never covers another part.
fn draw_layers(target: &mut Pixmap, p: &Profile, layers: &[Layer], tf: Transform) {
    let (w, h) = (target.width(), target.height());
    let scale = tf.sx;
    // Whole-number zoom keeps straight lines on exact pixels; anything else
    // needs soft edges to stay even.
    let exact = [tf.sx, tf.tx, tf.ty].iter().all(|v| v.fract() == 0.0);
    let visible: Vec<&Layer> = layers.iter().filter(|l| !l.hidden).collect();
    let outlined = p.outline && p.outline_thick > 0 && visible.iter().any(|l| l.outline);
    let glowing = p.glow && visible.iter().any(|l| l.glow);
    let new = |on: bool| if on { Pixmap::new(w, h) } else { None };
    // Zoomed in, a glow is so soft that fewer pixels are enough for it.
    let soft = p.glow_size * scale / 2.0;
    let k = if scale > 2.0 { (soft / 6.0).floor().clamp(1.0, 8.0) } else { 1.0 };
    let small = tf.post_scale(1.0 / k, 1.0 / k);
    let mut glow = if glowing { Pixmap::new((w as f32 / k).ceil() as u32, (h as f32 / k).ceil() as u32) } else { None };
    let mut back = new(outlined);
    let Some(mut front) = Pixmap::new(w, h) else { return };

    for l in visible {
        let aa = !(l.crisp && exact);
        for a in areas(l, scale) {
            if l.erase {
                let mut cut = paint([0, 0, 0, (255.0 * l.opacity) as u8], aa);
                cut.blend_mode = BlendMode::DestinationOut;
                for (pm, tf) in [(Some(&mut front), tf), (back.as_mut(), tf), (glow.as_mut(), small)] {
                    if let Some(pm) = pm {
                        pm.fill_path(&a.path, &cut, a.rule, tf, None);
                    }
                }
                continue;
            }
            let mut color = a.color;
            color[3] = (color[3] as f32 * l.opacity).round() as u8;
            let mut ink = paint(color, aa);
            if a.gradient {
                if let Some(s) = gradient(l, a.path.bounds()) {
                    ink.shader = s;
                }
            }
            if let Some(pm) = back.as_mut().filter(|_| l.outline) {
                let [r, g, b, alpha] = p.outline_color;
                let edge = paint([r, g, b, (alpha as f32 * l.opacity).round() as u8], aa);
                let stroke = Stroke { width: p.outline_thick as f32 * 2.0, line_join: line_join(l), ..Default::default() };
                pm.fill_path(&a.path, &edge, a.rule, tf, None);
                if let Some(around) = a.path.stroke(&stroke, scale) {
                    pm.fill_path(&around, &edge, FillRule::Winding, tf, None);
                }
            }
            if let Some(pm) = glow.as_mut().filter(|_| l.glow) {
                let own = p.glow_own_color.then(|| paint(p.glow_color, aa));
                pm.fill_path(&a.path, own.as_ref().unwrap_or(&ink), a.rule, small, None);
            }
            front.fill_path(&a.path, &ink, a.rule, tf, None);
        }
    }

    let (pp, id) = (PixmapPaint::default(), Transform::identity());
    if let Some(mut pm) = glow {
        blur(&mut pm, soft / k, p.glow_strength);
        let smooth = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
        let (pp, up) = if k > 1.0 { (smooth, Transform::from_scale(k, k)) } else { (pp, id) };
        target.draw_pixmap(0, 0, pm.as_ref(), &pp, up, None);
    }
    if let Some(pm) = back {
        target.draw_pixmap(0, 0, pm.as_ref(), &pp, id, None);
    }
    target.draw_pixmap(0, 0, front.as_ref(), &pp, id, None);
}

fn fill_rect(pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), color: [u8; 4]) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        pm.fill_rect(r, &paint(color, false), Transform::identity(), None);
    }
}

/// The crosshair at its real size, pixel for pixel. Used by the overlay.
pub fn render(p: &Profile, hint: bool) -> Frame {
    render_scaled(p, hint, 1.0)
}

/// The crosshair drawn `scale` times bigger (for a zoomed preview). Shapes
/// are drawn at that size, so circles and diagonals stay smooth.
pub fn render_scaled(p: &Profile, hint: bool, scale: f32) -> Frame {
    let scale = scale.clamp(0.25, 16.0);
    let img = load_image(p);
    let layers = p.drawing();
    let mut size = ((extent(p, &layers, &img) * 2.0 - 0.01).ceil() as u32 + 4).clamp(8, 1024);
    if hint {
        size = size.max(160);
    }
    size += size % 2;
    let px = ((size as f32 * scale).round() as u32).clamp(2, 4096);
    let c = size as f32 / 2.0 * scale;
    let mut base = Pixmap::new(px, px).expect("pixmap");
    if hint {
        // Visible drag area while repositioning.
        let s = px as f32;
        fill_rect(&mut base, (0.0, 0.0, s, s), [0, 0, 0, 110]);
        let white = [255, 255, 255, 200];
        for r in [(0.0, 0.0, s, 1.0), (0.0, s - 1.0, s, 1.0), (0.0, 0.0, 1.0, s), (s - 1.0, 0.0, 1.0, s)] {
            fill_rect(&mut base, r, white);
        }
    }
    draw_profile(&mut base, p, &layers, &img, Transform::from_row(scale, 0.0, 0.0, scale, c, c));
    Frame { w: px, h: px, rgba: base.take() }
}

/// Any part of the crosshair at any zoom: (`cx`, `cy`) is where the middle of
/// the crosshair ends up in a picture of `w` x `h` pixels.
pub fn render_view(p: &Profile, w: u32, h: u32, scale: f32, cx: f32, cy: f32) -> Frame {
    let (w, h) = (w.clamp(1, 4096), h.clamp(1, 4096));
    let mut base = Pixmap::new(w, h).expect("pixmap");
    draw_profile(&mut base, p, &p.drawing(), &load_image(p), Transform::from_row(scale, 0.0, 0.0, scale, cx, cy));
    Frame { w, h, rgba: base.take() }
}

/// Distance in pixels from the middle to the furthest thing drawn.
pub fn reach(p: &Profile) -> f32 {
    extent(p, &p.drawing(), &load_image(p))
}

pub fn save_png(p: &Profile, scale: f32, path: &std::path::Path) -> Result<(), String> {
    let f = render_scaled(p, false, scale);
    let size = IntSize::from_wh(f.w, f.h).ok_or("empty picture")?;
    Pixmap::from_vec(f.rgba, size).ok_or("empty picture")?.save_png(path).map_err(|e| e.to_string())
}

/// The whole crosshair in a square picture of `px` pixels, never drawn bigger
/// than `max_scale`.
pub fn render_fit(p: &Profile, px: u32, max_scale: f32) -> Frame {
    let e = extent(p, &p.drawing(), &load_image(p)).max(1.0);
    let c = (px / 2) as f32;
    render_view(p, px, px, (c / e).min(max_scale), c, c)
}

fn draw_profile(base: &mut Pixmap, p: &Profile, layers: &[Layer], img: &Option<Pixmap>, tf: Transform) {
    // Everything is drawn into a layer first and then put down once with the
    // opacity of the crosshair, so overlapping shapes never double-blend.
    let Some(mut layer) = Pixmap::new(base.width(), base.height()) else { return };
    if let Some(img) = img {
        let s = p.image_scale;
        let (x, y) = (img.width() as f32 * s / -2.0, img.height() as f32 * s / -2.0);
        let pp = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        layer.draw_pixmap(0, 0, img.as_ref(), &pp, Transform::from_row(s, 0.0, 0.0, s, x, y).post_concat(tf), None);
    }
    draw_layers(&mut layer, p, layers, tf);
    let pp = PixmapPaint { opacity: p.opacity.clamp(0.0, 1.0), ..Default::default() };
    base.draw_pixmap(0, 0, layer.as_ref(), &pp, Transform::identity(), None);
}

// ----------------------------------------------------------------------- logo

/// Brand colors, shared with the settings window.
pub const BRAND_ACCENT: [u8; 3] = [52, 228, 160];
pub const BRAND_TILE_TOP: [u8; 3] = [36, 40, 54];
pub const BRAND_TILE_BOTTOM: [u8; 3] = [14, 16, 22];

/// The Pinpoint logo: a dark rounded tile with a white scope ring, four
/// ticks and a mint center dot. Drawn in code so the exe icon, the tray icon
/// and the window logo always match at every size.
pub fn logo(size: u32) -> Pixmap {
    let mut pm = Pixmap::new(size, size).expect("pixmap");
    let s = size as f32;
    let c = s / 2.0;
    let id = Transform::identity();

    // Tile: rounded square with a soft vertical gradient.
    let r = s * 0.24;
    let mut pb = PathBuilder::new();
    pb.move_to(r, 0.0);
    pb.line_to(s - r, 0.0);
    pb.quad_to(s, 0.0, s, r);
    pb.line_to(s, s - r);
    pb.quad_to(s, s, s - r, s);
    pb.line_to(r, s);
    pb.quad_to(0.0, s, 0.0, s - r);
    pb.line_to(0.0, r);
    pb.quad_to(0.0, 0.0, r, 0.0);
    pb.close();
    if let Some(tile) = pb.finish() {
        let [a, b, cc] = BRAND_TILE_TOP;
        let [d, e, f] = BRAND_TILE_BOTTOM;
        let shader = LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(0.0, s),
            vec![GradientStop::new(0.0, Color::from_rgba8(a, b, cc, 255)), GradientStop::new(1.0, Color::from_rgba8(d, e, f, 255))],
            SpreadMode::Pad,
            id,
        );
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if let Some(sh) = shader {
            paint.shader = sh;
        }
        pm.fill_path(&tile, &paint, FillRule::Winding, id, None);
    }

    let white = [242, 244, 248, 255];
    let [ar, ag, ab] = BRAND_ACCENT;
    let accent = [ar, ag, ab, 255];

    // Very small icons only get the ring and the dot so they stay crisp.
    let small = size <= 20;
    let ring_r = s * if small { 0.29 } else { 0.27 };
    let ring_w = (s * if small { 0.11 } else { 0.075 }).max(1.0);
    let mut pb = PathBuilder::new();
    pb.push_circle(c, c, ring_r);
    if let Some(ring) = pb.finish() {
        let stroke = Stroke { width: ring_w, ..Default::default() };
        pm.stroke_path(&ring, &paint(white, true), &stroke, id, None);
    }
    if !small {
        let t = (s * 0.075).max(1.0);
        let (from, to) = (s * 0.14, s * 0.40);
        let mut pb = PathBuilder::new();
        for (dx, dy) in [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            pb.move_to(c + dx * from, c + dy * from);
            pb.line_to(c + dx * to, c + dy * to);
        }
        if let Some(ticks) = pb.finish() {
            let stroke = Stroke { width: t, line_cap: LineCap::Round, ..Default::default() };
            pm.stroke_path(&ticks, &paint(white, true), &stroke, id, None);
        }
    }
    let mut pb = PathBuilder::new();
    pb.push_circle(c, c, s * if small { 0.11 } else { 0.085 });
    if let Some(dot) = pb.finish() {
        pm.fill_path(&dot, &paint(accent, true), FillRule::Winding, id, None);
    }
    pm
}

/// The logo as straight-alpha BGRA, for the tray icon.
pub fn tray_icon(size: u32) -> Vec<u8> {
    let pm = logo(size);
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for px in pm.pixels() {
        let d = px.demultiply();
        out.extend_from_slice(&[d.blue(), d.green(), d.red(), d.alpha()]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_can_have_its_own_color() {
        let p = Profile { cross: false, dot: true, dot_size: 4, outline: false, dot_own_color: true, dot_color: [255, 0, 0, 255], ..Profile::default() };
        let f = render(&p, false);
        let c = (f.h / 2 * f.w + f.w / 2) as usize * 4;
        assert_eq!(&f.rgba[c..c + 4], &[255, 0, 0, 255]);
    }

    #[test]
    fn scaled_render_is_the_same_crosshair_bigger() {
        let p = Profile::default();
        let one = render(&p, false);
        let two = render_scaled(&p, false, 2.0);
        assert_eq!(two.w, one.w * 2);
        // A pixel on the right arm at 1x is on the same arm at 2x.
        let c = one.w / 2;
        let x = c + p.cross_gap + 2;
        let at = |f: &Frame, x: u32, y: u32| f.rgba[((y * f.w + x) * 4 + 3) as usize];
        assert_eq!(at(&one, x, c), 255);
        assert_eq!(at(&two, x * 2, c * 2), 255);
        // The overlay itself is unchanged: scale 1 is the real size.
        assert_eq!(render_scaled(&p, false, 1.0).rgba, one.rgba);
    }

    #[test]
    fn logo_renders_at_icon_sizes() {
        for s in [16, 24, 32, 48, 256] {
            let pm = logo(s);
            let mid = pm.pixel(s / 2, s / 2).unwrap().demultiply();
            assert_eq!((mid.red(), mid.green(), mid.blue()), (BRAND_ACCENT[0], BRAND_ACCENT[1], BRAND_ACCENT[2]));
        }
    }
}
