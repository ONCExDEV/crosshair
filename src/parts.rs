//! A drawing as separate parts. Symmetry and shapes made of loose pieces are
//! turned into real parts that can each be selected and changed. Parts that
//! belong together remember it, so changing one can also change the others.

use crate::art::{pt, Bounds, Contour, Layer, Style, MAX_LAYERS};
use tiny_skia::{Point, Transform};

/// Where a part sits compared to the first one: maybe mirrored, then turned.
fn place(turn: f32, flip: bool) -> Transform {
    let mirror = Transform::from_scale(if flip { -1.0 } else { 1.0 }, 1.0);
    if turn == 0.0 { mirror } else { mirror.post_concat(Transform::from_rotate(turn)) }
}

fn moved(path: &[Contour], tf: Transform) -> Vec<Contour> {
    let mut v = path.to_vec();
    v.iter_mut().for_each(|c| c.transform(tf));
    v
}

fn reversed(path: &[Contour]) -> Vec<Contour> {
    let mut v = path.to_vec();
    v.iter_mut().for_each(|c| c.reverse());
    v
}

fn alike(a: &[Contour], b: &[Contour]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.closed == b.closed && a.nodes.len() == b.nodes.len())
}

fn same_place(a: &[Contour], b: &[Contour]) -> bool {
    let near = |a: Point, b: Point| a.distance(b) < 0.02;
    alike(a, b) && a.iter().zip(b).all(|(a, b)| a.nodes.iter().zip(&b.nodes).all(|(m, n)| near(m.p, n.p) && near(m.i, n.i) && near(m.o, n.o)))
}

/// Drawn with the pixel brush, or pixel art: that stays one part.
fn is_pixels(l: &Layer) -> bool {
    l.crisp && l.style == Style::Fill && (l.whole || l.path.len() > 4)
}

/// The loose pieces of a shape. What overlaps in a filled shape stays
/// together, because it can be a hole.
fn pieces(l: &Layer) -> Vec<Vec<Contour>> {
    if l.whole || l.path.len() < 2 || is_pixels(l) {
        return vec![l.path.clone()];
    }
    let mut groups: Vec<(Bounds, Vec<Contour>)> = Vec::new();
    for c in &l.path {
        let mut b = Bounds::of(c.flatten().into_iter());
        let mut all = Vec::new();
        if l.has_fill() {
            let (near, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut groups).into_iter().partition(|g| g.0.touches(&b));
            groups = rest;
            for (o, v) in near {
                b = b.union(o);
                all.extend(v);
            }
        }
        all.push(c.clone());
        groups.push((b, all));
    }
    groups.into_iter().map(|g| g.1).collect()
}

/// How `b` is a turned or mirrored `a`. The second answer says whether its
/// points run the other way.
fn relation(a: &[Contour], b: &[Contour]) -> Option<(f32, bool, bool)> {
    if !alike(a, b) {
        return None;
    }
    let mid = |v: &[Contour]| Bounds::of(v.iter().flat_map(|c| c.flatten())).center();
    let (ma, mb) = (mid(a), mid(b));
    if (ma.length() - mb.length()).abs() > 0.05 || ma.length() < 0.05 {
        return None;
    }
    let deg = |p: Point| p.y.atan2(p.x).to_degrees();
    [false, true].into_iter().find_map(|flip| {
        let from = if flip { pt(-ma.x, ma.y) } else { ma };
        let turn = ((deg(mb) - deg(from)) * 100.0).round() / 100.0;
        let there = moved(a, place(turn, flip));
        if same_place(&there, b) {
            Some((turn, flip, false))
        } else {
            same_place(&there, &reversed(b)).then_some((turn, flip, true))
        }
    })
}

/// How many parts this layer really is.
fn count(l: &Layer) -> usize {
    let copies = if is_pixels(l) { 1 } else { l.copies().len() };
    pieces(l).len() * copies
}

/// Turns every symmetric copy and every loose piece into a part of its own.
/// It looks the same afterwards. The second list says which layer each part
/// came from.
pub fn separate(layers: &[Layer]) -> (Vec<Layer>, Vec<usize>) {
    let (mut out, mut from) = (Vec::with_capacity(layers.len()), Vec::with_capacity(layers.len()));
    let mut next = layers.iter().map(|l| l.link).max().unwrap_or(0) + 1;
    for (at, l) in layers.iter().enumerate() {
        let n = count(l);
        // One too big to take apart keeps its symmetry.
        if n < 2 || out.len() + n + (layers.len() - at - 1) > MAX_LAYERS {
            out.push(l.clone());
            from.push(at);
            continue;
        }
        let mut one = Layer { repeat: 1, mirror_x: false, mirror_y: false, path: Vec::new(), link: 0, turn: 0.0, flip: false, ..l.clone() };
        if l.gradient != crate::art::Gradient::None && l.span.is_none() {
            // The colors keep running over all parts together.
            let pad = if l.has_line() { l.width / 2.0 } else { 0.0 };
            let b = Bounds::of(l.copies().iter().flat_map(|c| moved(&l.path, c.tf)).flat_map(|c| c.flatten()));
            one.span = Some([b.x0 - pad, b.y0 - pad, b.x1 + pad, b.y1 + pad]);
        }
        let start = out.len();
        let mut firsts: Vec<(Vec<Contour>, u32)> = Vec::new();
        for mut piece in pieces(l) {
            let known = firsts.iter().find_map(|(p, link)| relation(p, &piece).map(|r| (r, *link)));
            let (turn, flip, link) = match known {
                Some(((turn, flip, back), link)) => {
                    // Point 1 of one part is point 1 of the others.
                    if back && l.dash == 0.0 {
                        piece = reversed(&piece);
                    }
                    (turn, flip, link)
                }
                None => {
                    firsts.push((piece.clone(), next));
                    next += 1;
                    (0.0, false, next - 1)
                }
            };
            let base = place(turn, flip);
            for copy in l.copies() {
                let tf = base.post_concat(copy.tf);
                let flip = flip != copy.flipped();
                // Undo the mirror to read the angle.
                let x = if flip { pt(-tf.sx, -tf.ky) } else { pt(tf.sx, tf.ky) };
                out.push(Layer { path: moved(&piece, copy.tf), link, turn: x.y.atan2(x.x).to_degrees(), flip, ..one.clone() });
                from.push(at);
            }
        }
        // Someone who is alone has nobody to follow.
        for i in start..out.len() {
            if out[start..].iter().filter(|o| o.link == out[i].link).count() == 1 {
                out[i].link = 0;
            }
        }
        let name = l.name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
        for (k, o) in out[start..].iter_mut().enumerate() {
            o.name = format!("{name} {}", k + 1).trim().into();
            // The way it is saved, so saving does not count as a change.
            o.settle();
        }
    }
    (out, from)
}

/// Gives the parts that belong with a changed part the same change, each in
/// its own direction. Parts that were changed themselves are left alone.
pub fn follow(before: &[Layer], doc: &mut [Layer]) {
    if before.len() != doc.len() {
        return;
    }
    let was = doc.to_vec();
    let mut done = Vec::new();
    for c in 0..was.len() {
        let (old, new) = (&before[c], &was[c]);
        if new.link == 0 || old.link != new.link || old == new || done.contains(&new.link) {
            continue;
        }
        done.push(new.link);
        for s in 0..was.len() {
            if s != c && was[s].link == new.link && was[s] == before[s] && !(was[s].locked && old.locked == new.locked) {
                copy_change(old, new, &mut doc[s]);
            }
        }
    }
}

fn copy_change(old: &Layer, new: &Layer, to: &mut Layer) {
    macro_rules! same {
        ($($f:ident),*) => {$(
            if old.$f != new.$f {
                to.$f = new.$f.clone();
            }
        )*};
    }
    same!(hidden, locked, style, width, color, fill_color, gradient, color2, angle, dash, dash_gap, cap, join, radius, opacity, outline, glow, erase, crisp, holes, whole, repeat, mirror_x, mirror_y);
    let Some(back) = place(new.turn, new.flip).invert() else { return };
    let tf = back.post_concat(place(to.turn, to.flip));
    if old.path != new.path {
        let (a, b) = (moved(&old.path, tf), moved(&new.path, tf));
        if alike(&a, &b) && alike(&a, &to.path) {
            // Only the difference, so a part that was changed on its own
            // keeps what makes it special.
            for (c, (a, b)) in to.path.iter_mut().zip(a.iter().zip(&b)) {
                for (n, (a, b)) in c.nodes.iter_mut().zip(a.nodes.iter().zip(&b.nodes)) {
                    n.p = n.p + (b.p - a.p);
                    n.i = n.i + (b.i - a.i);
                    n.o = n.o + (b.o - a.o);
                }
            }
        } else {
            to.path = b;
        }
    }
    if let (Some(a), Some(b), Some(s)) = (old.span, new.span, &mut to.span) {
        if a != b {
            let mid = |s: [f32; 4]| pt((s[0] + s[2]) / 2.0, (s[1] + s[3]) / 2.0);
            let mut d = mid(b) - mid(a);
            Transform { tx: 0.0, ty: 0.0, ..tf }.map_point(&mut d);
            let k = (b[2] - b[0]).max(b[3] - b[1]) / (a[2] - a[0]).max(a[3] - a[1]).max(0.01);
            let (c, half) = (mid(*s) + d, pt((s[2] - s[0]) / 2.0 * k, (s[3] - s[1]) / 2.0 * k));
            *s = [c.x - half.x, c.y - half.y, c.x + half.x, c.y + half.y];
        }
    }
}

/// Adds parts on top. Their numbers stay apart from the ones already there.
pub fn join(doc: &mut Vec<Layer>, mut more: Vec<Layer>) {
    let top = doc.iter().map(|l| l.link).max().unwrap_or(0);
    more.iter_mut().filter(|l| l.link != 0).for_each(|l| l.link += top);
    more.truncate(MAX_LAYERS.saturating_sub(doc.len()));
    doc.extend(more);
}

// --------------------------------------------------- changes for the sliders

pub fn bounds<'a>(layers: impl Iterator<Item = &'a Layer>) -> Bounds {
    layers.map(|l| l.bounds()).fold(Bounds::EMPTY, Bounds::union)
}

/// Everything about the shape `k` times bigger, seen from `mid`.
pub fn grow(l: &mut Layer, k: f32, mid: Point) {
    l.transform(Transform::from_row(k, 0.0, 0.0, k, mid.x - k * mid.x, mid.y - k * mid.y));
    l.width = (l.width * k).clamp(0.1, 100.0);
    l.radius *= k;
    l.dash *= k;
    l.dash_gap *= k;
}

/// The way from the middle to a part, or nothing for one in the middle.
fn outwards(l: &Layer) -> Option<Point> {
    let c = l.bounds().center();
    let far = c.length();
    (far > 0.75).then(|| pt(c.x / far, c.y / far))
}

/// Empty space between the middle and the nearest part around it.
pub fn gap(layers: &[Layer]) -> Option<f32> {
    let near = |l: &Layer| l.nearest(pt(0.0, 0.0)).map(|n| n.3);
    layers.iter().filter(|l| !l.hidden && outwards(l).is_some()).filter_map(near).min_by(f32::total_cmp)
}

/// Moves every part around the middle `d` pixels outwards.
pub fn spread(layers: &mut [Layer], d: f32) {
    for l in layers {
        if let Some(way) = outwards(l) {
            // Never through the middle to the other side.
            let d = d.max(0.8 - l.bounds().center().length());
            l.transform(Transform::from_translate(way.x * d, way.y * d));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Profile, library, render};

    fn arms(n: u32) -> Vec<Layer> {
        let mut l = Layer::new("Arm", vec![Contour::line(pt(5.0, 0.0), pt(12.0, 0.0))]);
        l.repeat = n;
        separate(&[l]).0
    }

    #[test]
    fn copies_become_parts_with_a_name() {
        let v = arms(10);
        assert_eq!(v.len(), 10);
        assert_eq!((v[0].name.as_str(), v[9].name.as_str()), ("Arm 1", "Arm 10"));
        assert!(v.iter().all(|l| l.copies().len() == 1 && l.link == v[0].link && l.link != 0));
        let again = separate(&v);
        assert_eq!(again.0, v, "doing it twice changes nothing");
    }

    #[test]
    fn every_mirror_knows_its_place() {
        let mut l = Layer::new("Bit", vec![Contour::poly(&[pt(3.0, 1.0), pt(9.0, 2.0), pt(7.0, 6.0)], false)]);
        (l.repeat, l.mirror_x, l.mirror_y) = (3, true, true);
        let v = separate(&[l.clone()]).0;
        assert_eq!(v.len(), 12);
        for p in &v {
            assert!(same_place(&moved(&l.path, place(p.turn, p.flip)), &p.path), "{} {}", p.turn, p.flip);
        }
    }

    #[test]
    fn loose_pieces_that_match_belong_together() {
        let p = Profile { cross: false, brackets: true, ..Profile::default() };
        let v = separate(&p.drawing()).0;
        assert_eq!(v.len(), 4);
        assert!(v.iter().all(|l| l.link == v[0].link && l.link != 0));
        // Pulling one corner outwards pulls all of them outwards.
        let mut doc = v.clone();
        doc[0].transform(Transform::from_translate(-3.0, -3.0));
        follow(&v, &mut doc);
        let b = bounds(doc.iter());
        let a = bounds(v.iter());
        assert!((b.x0 - a.x0 + 3.0).abs() < 0.01 && (b.x1 - a.x1 - 3.0).abs() < 0.01 && (b.y1 - a.y1 - 3.0).abs() < 0.01, "{a:?} {b:?}");
    }

    #[test]
    fn a_hole_stays_in_its_shape() {
        let l = Layer { holes: true, ..Layer::filled("Ring", vec![Contour::circle(9.0), Contour::circle(5.0)]) };
        assert_eq!(separate(&[l]).0.len(), 1);
    }

    #[test]
    fn following_keeps_what_was_changed_alone() {
        let mut v = arms(4);
        v[2].path[0].nodes[1].p = pt(-20.0, 0.0);
        let mut doc = v.clone();
        doc[0].color = [1, 2, 3, 255];
        doc[0].path[0].nodes[1].p.x += 2.0;
        follow(&v, &mut doc);
        assert!(doc.iter().all(|l| l.color == [1, 2, 3, 255]));
        assert!((doc[1].path[0].nodes[1].p.y - 14.0).abs() < 0.01);
        assert!((doc[2].path[0].nodes[1].p.x + 22.0).abs() < 0.01);
    }

    #[test]
    fn the_gap_opens_and_closes() {
        let mut v = arms(4);
        assert!((gap(&v).unwrap() - 5.0).abs() < 0.01);
        spread(&mut v, 3.0);
        assert!((gap(&v).unwrap() - 8.0).abs() < 0.01);
        spread(&mut v, -500.0);
        assert!(v[0].bounds().center().x > 0.0);
    }

    /// Taking a ready-made crosshair apart must not change how it looks.
    #[test]
    fn the_explorer_looks_the_same_in_parts() {
        let ids: Vec<u32> = (0..library::COUNT).step_by(7).collect();
        let bad: Vec<String> = std::thread::scope(|s| {
            let jobs: Vec<_> = ids.chunks(ids.len() / 8 + 1).map(|ids| s.spawn(move || ids.iter().filter_map(|id| differs(*id)).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        assert!(bad.is_empty(), "{} of {}: {:#?}", bad.len(), ids.len(), &bad[..bad.len().min(25)]);
    }

    fn differs(id: u32) -> Option<String> {
        let p = library::entry(id).profile;
        let layers = separate(&p.drawing()).0;
        if layers.iter().any(|l| l.copies().len() > 1) {
            return Some(format!("{} is not taken apart", p.name));
        }
        let q = Profile { custom: true, layers, ..p.clone() };
        let (a, b) = (render::render(&p, false), render::render(&q, false));
        if a.w != b.w {
            return Some(format!("{}: {} and {} wide", p.name, a.w, b.w));
        }
        let off = a.rgba.iter().zip(&b.rgba).filter(|(a, b)| a.abs_diff(**b) > 48).count();
        let all = a.rgba.iter().filter(|x| **x > 0).count();
        (off * 33 > all).then(|| format!("{}: {off} of {all} ({} parts)", p.name, q.layers.len()))
    }
}
