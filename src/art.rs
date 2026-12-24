//! Vector drawings: the shapes made in the editor and by the explorer.
//!
//! A crosshair drawing is a list of layers. A layer is one or more contours
//! made of nodes with Bezier handles, so every shape can be bent, straightened
//! and edited point by point. Coordinates are screen pixels with (0, 0) in the
//! middle of the crosshair, y pointing down.

use serde::{Deserialize, Serialize};
use tiny_skia::{Path, PathBuilder, Point, Transform};

/// Nothing is drawn further than this from the middle.
pub const LIMIT: f32 = 480.0;
pub const MAX_LAYERS: usize = 200;
pub const MAX_NODES: usize = 20_000;
/// Distance of Bezier handles that makes a quarter circle.
const KAPPA: f32 = 0.552_284_8;

pub fn pt(x: f32, y: f32) -> Point {
    Point::from_xy(x, y)
}

pub fn polar(r: f32, deg: f32) -> Point {
    let a = deg.to_radians();
    pt(r * a.cos(), r * a.sin())
}

pub fn lerp(a: Point, b: Point, t: f32) -> Point {
    pt(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

// --------------------------------------------------------------------- nodes

/// A point with two handles, stored relative to the point. A handle of zero
/// on both ends of a segment makes that segment a straight line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Node {
    pub p: Point,
    pub i: Point,
    pub o: Point,
}

impl Node {
    pub fn at(p: Point) -> Self {
        Self { p, i: pt(0.0, 0.0), o: pt(0.0, 0.0) }
    }

    pub fn is_corner(&self) -> bool {
        self.i.length() < 1e-3 && self.o.length() < 1e-3
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Contour {
    pub nodes: Vec<Node>,
    pub closed: bool,
}

impl Contour {
    pub fn poly(points: &[Point], closed: bool) -> Self {
        Self { nodes: points.iter().map(|p| Node::at(*p)).collect(), closed }
    }

    pub fn line(a: Point, b: Point) -> Self {
        Self::poly(&[a, b], false)
    }

    pub fn rect(a: Point, b: Point) -> Self {
        Self::poly(&[a, pt(b.x, a.y), b, pt(a.x, b.y)], true)
    }

    pub fn ellipse(c: Point, rx: f32, ry: f32) -> Self {
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        let n = |x: f32, y: f32, hx: f32, hy: f32| Node { p: pt(c.x + x, c.y + y), i: pt(-hx, -hy), o: pt(hx, hy) };
        Self { nodes: vec![n(rx, 0.0, 0.0, ky), n(0.0, ry, -kx, 0.0), n(-rx, 0.0, 0.0, -ky), n(0.0, -ry, kx, 0.0)], closed: true }
    }

    pub fn circle(r: f32) -> Self {
        Self::ellipse(pt(0.0, 0.0), r, r)
    }

    /// Part of a circle, in degrees. 0 is right, 90 is down.
    pub fn arc(c: Point, r: f32, from: f32, sweep: f32) -> Self {
        let n = ((sweep.abs() / 60.0).ceil() as usize).clamp(1, 12);
        let step = sweep / n as f32;
        let h = 4.0 / 3.0 * (step.to_radians() / 4.0).tan() * r;
        let nodes = (0..=n)
            .map(|k| {
                let deg = from + step * k as f32;
                let t = polar(h, deg + 90.0);
                let zero = pt(0.0, 0.0);
                Node { p: c + polar(r, deg), i: if k == 0 { zero } else { pt(-t.x, -t.y) }, o: if k == n { zero } else { t } }
            })
            .collect();
        Self { nodes, closed: false }
    }

    /// The first corner points up.
    pub fn polygon(c: Point, r: f32, sides: u32) -> Self {
        let n = sides.max(3);
        let v: Vec<Point> = (0..n).map(|k| c + polar(r, k as f32 * 360.0 / n as f32 - 90.0)).collect();
        Self::poly(&v, true)
    }

    pub fn star(c: Point, r: f32, inner: f32, points: u32) -> Self {
        let n = points.max(2) * 2;
        let v: Vec<Point> = (0..n).map(|k| c + polar(if k % 2 == 0 { r } else { r * inner }, k as f32 * 360.0 / n as f32 - 90.0)).collect();
        Self::poly(&v, true)
    }

    pub fn spiral(c: Point, r0: f32, r1: f32, turns: f32) -> Self {
        let n = ((turns.abs() * 8.0).ceil() as usize).clamp(4, 96);
        let v: Vec<Point> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                c + polar(r0 + (r1 - r0) * t, t * turns * 360.0 - 90.0)
            })
            .collect();
        let mut s = Self::poly(&v, false);
        s.smooth();
        s
    }

    pub fn segments(&self) -> usize {
        let n = self.nodes.len();
        if n < 2 {
            0
        } else if self.closed {
            n
        } else {
            n - 1
        }
    }

    /// The four Bezier points of a segment and whether it is a straight line.
    pub fn segment(&self, k: usize) -> ([Point; 4], bool) {
        let a = self.nodes[k];
        let b = self.nodes[(k + 1) % self.nodes.len()];
        let straight = a.o.length() < 1e-3 && b.i.length() < 1e-3;
        ([a.p, a.p + a.o, b.p + b.i, b.p], straight)
    }

    pub fn point_on(&self, k: usize, t: f32) -> Point {
        let (s, _) = self.segment(k);
        cubic(&s, t)
    }

    /// Points along the line, close enough for hit tests and bounds.
    pub fn flatten(&self) -> Vec<Point> {
        let Some(first) = self.nodes.first() else { return Vec::new() };
        let mut v = vec![first.p];
        for k in 0..self.segments() {
            let (s, straight) = self.segment(k);
            if straight {
                v.push(s[3]);
            } else {
                v.extend((1..=14).map(|i| cubic(&s, i as f32 / 14.0)));
            }
        }
        v
    }

    pub fn transform(&mut self, tf: Transform) {
        let linear = Transform { tx: 0.0, ty: 0.0, ..tf };
        for n in &mut self.nodes {
            tf.map_point(&mut n.p);
            linear.map_point(&mut n.i);
            linear.map_point(&mut n.o);
        }
    }

    pub fn reverse(&mut self) {
        self.nodes.reverse();
        for n in &mut self.nodes {
            std::mem::swap(&mut n.i, &mut n.o);
        }
    }

    // ------------------------------------------------------------- shaping

    /// Every segment becomes a straight line between its points.
    pub fn straighten(&mut self) {
        for n in &mut self.nodes {
            *n = Node::at(n.p);
        }
    }

    /// One straight line from the first point to the last one.
    pub fn to_line(&mut self) {
        if !self.closed && self.nodes.len() >= 2 {
            let (a, b) = (self.nodes[0].p, self.nodes[self.nodes.len() - 1].p);
            self.nodes = vec![Node::at(a), Node::at(b)];
        }
    }

    /// Flowing curves through all points.
    pub fn smooth(&mut self) {
        for k in 0..self.nodes.len() {
            self.smooth_node(k);
        }
    }

    pub fn smooth_node(&mut self, k: usize) {
        let n = self.nodes.len();
        if n < 3 {
            return;
        }
        if !self.closed && (k == 0 || k == n - 1) {
            self.nodes[k] = Node::at(self.nodes[k].p);
            return;
        }
        let (a, p, b) = (self.nodes[(k + n - 1) % n].p, self.nodes[k].p, self.nodes[(k + 1) % n].p);
        let mut d = b - a;
        if !d.normalize() {
            return;
        }
        let (la, lb) = (p.distance(a) / 3.0, p.distance(b) / 3.0);
        self.nodes[k].i = pt(-d.x * la, -d.y * la);
        self.nodes[k].o = pt(d.x * lb, d.y * lb);
    }

    /// Bows every segment. 0 is straight, 1 bulges out by half its length.
    pub fn bend(&mut self, amount: f32) {
        let n = self.nodes.len();
        for k in 0..self.segments() {
            let (a, b) = (self.nodes[k].p, self.nodes[(k + 1) % n].p);
            let d = b - a;
            let (o, i) = if amount.abs() < 1e-3 {
                (pt(0.0, 0.0), pt(0.0, 0.0))
            } else {
                // A cubic reaches 3/4 of the height of its handles.
                let up = pt(d.y * amount * 2.0 / 3.0, -d.x * amount * 2.0 / 3.0);
                (pt(d.x / 3.0 + up.x, d.y / 3.0 + up.y), pt(-d.x / 3.0 + up.x, -d.y / 3.0 + up.y))
            };
            self.nodes[k].o = o;
            self.nodes[(k + 1) % n].i = i;
        }
    }

    /// The bend of the first segment, for showing the slider.
    pub fn bend_amount(&self) -> f32 {
        if self.segments() == 0 {
            return 0.0;
        }
        let (s, straight) = self.segment(0);
        let d = s[3] - s[0];
        let len = d.length();
        if straight || len < 1e-3 {
            return 0.0;
        }
        let mid = cubic(&s, 0.5) - lerp(s[0], s[3], 0.5);
        (mid.x * d.y - mid.y * d.x) / (len * len) * 2.0
    }

    /// Moves the point at `t` on a segment by `d`, bending the segment.
    pub fn pull(&mut self, k: usize, t: f32, d: Point) {
        let n = self.nodes.len();
        let (s, straight) = self.segment(k);
        let m = (k + 1) % n;
        if straight {
            let third = pt((s[3].x - s[0].x) / 3.0, (s[3].y - s[0].y) / 3.0);
            self.nodes[k].o = third;
            self.nodes[m].i = pt(-third.x, -third.y);
        }
        let t = t.clamp(0.08, 0.92);
        let (w1, w2) = (3.0 * (1.0 - t) * (1.0 - t) * t, 3.0 * (1.0 - t) * t * t);
        let q = w1 * w1 + w2 * w2;
        self.nodes[k].o = self.nodes[k].o + pt(d.x * w1 / q, d.y * w1 / q);
        self.nodes[m].i = self.nodes[m].i + pt(d.x * w2 / q, d.y * w2 / q);
    }

    /// Adds a node on a segment without changing the shape.
    pub fn insert(&mut self, k: usize, t: f32) -> usize {
        let (s, straight) = self.segment(k);
        let n = self.nodes.len();
        if straight {
            self.nodes.insert(k + 1, Node::at(lerp(s[0], s[3], t)));
            return k + 1;
        }
        let (a, b, c) = (lerp(s[0], s[1], t), lerp(s[1], s[2], t), lerp(s[2], s[3], t));
        let (d, e) = (lerp(a, b, t), lerp(b, c, t));
        let m = lerp(d, e, t);
        self.nodes[k].o = a - s[0];
        self.nodes[(k + 1) % n].i = c - s[3];
        self.nodes.insert(k + 1, Node { p: m, i: d - m, o: e - m });
        k + 1
    }

    /// Fewer points, staying within `tol` pixels of the old line.
    pub fn simplify(&mut self, tol: f32) {
        let had_curves = self.nodes.iter().any(|n| !n.is_corner());
        let keep = simplify(&self.flatten(), tol);
        // A closed line repeats its first point at the end.
        let keep = if self.closed { &keep[..keep.len().saturating_sub(1)] } else { &keep[..] };
        if keep.len() >= if self.closed { 3 } else { 2 } {
            *self = Self::poly(keep, self.closed);
            if had_curves {
                self.smooth();
            }
        }
    }

    /// Replaces sharp corners with a curve that starts `r` pixels away.
    fn rounded(&self, r: f32) -> Contour {
        let n = self.nodes.len();
        if r <= 0.0 || n < 3 {
            return self.clone();
        }
        let end = |j: usize| !self.closed && (j == 0 || j == n - 1);
        let mut out = Vec::with_capacity(n * 2);
        for k in 0..n {
            let node = self.nodes[k];
            let (pk, nk) = ((k + n - 1) % n, (k + 1) % n);
            if end(k) || !self.segment(pk).1 || !self.segment(k).1 {
                out.push(node);
                continue;
            }
            // A neighbour that is rounded too only leaves half the segment.
            let cut = |j: usize| {
                let len = node.p.distance(self.nodes[j].p);
                r.min(if end(j) { len } else { len / 2.0 }) / len.max(1e-3)
            };
            let a = lerp(node.p, self.nodes[pk].p, cut(pk));
            let b = lerp(node.p, self.nodes[nk].p, cut(nk));
            let (ha, hb) = (node.p - a, node.p - b);
            out.push(Node { p: a, i: pt(0.0, 0.0), o: pt(ha.x * 2.0 / 3.0, ha.y * 2.0 / 3.0) });
            out.push(Node { p: b, i: pt(hb.x * 2.0 / 3.0, hb.y * 2.0 / 3.0), o: pt(0.0, 0.0) });
        }
        Contour { nodes: out, closed: self.closed }
    }

    fn append(&self, pb: &mut PathBuilder) {
        if self.nodes.len() < 2 {
            return;
        }
        pb.move_to(self.nodes[0].p.x, self.nodes[0].p.y);
        for k in 0..self.segments() {
            let (s, straight) = self.segment(k);
            if straight {
                if !(self.closed && k + 1 == self.nodes.len()) {
                    pb.line_to(s[3].x, s[3].y);
                }
            } else {
                pb.cubic_to(s[1].x, s[1].y, s[2].x, s[2].y, s[3].x, s[3].y);
            }
        }
        if self.closed {
            pb.close();
        }
    }
}

fn cubic(s: &[Point; 4], t: f32) -> Point {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    pt(a * s[0].x + b * s[1].x + c * s[2].x + d * s[3].x, a * s[0].y + b * s[1].y + c * s[2].y + d * s[3].y)
}

/// Distance from `p` to the segment a-b, and where on it (0 to 1).
pub fn seg_distance(p: Point, a: Point, b: Point) -> (f32, f32) {
    let d = b - a;
    let len2 = d.x * d.x + d.y * d.y;
    let t = if len2 < 1e-9 { 0.0 } else { (((p.x - a.x) * d.x + (p.y - a.y) * d.y) / len2).clamp(0.0, 1.0) };
    (p.distance(lerp(a, b, t)), t)
}

/// Ramer-Douglas-Peucker, without recursion.
pub fn simplify(v: &[Point], tol: f32) -> Vec<Point> {
    if v.len() < 3 {
        return v.to_vec();
    }
    let mut keep = vec![false; v.len()];
    keep[0] = true;
    keep[v.len() - 1] = true;
    let mut stack = vec![(0, v.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let far = (a + 1..b).map(|i| (i, seg_distance(v[i], v[a], v[b]).0)).max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, d)) = far {
            if d > tol {
                keep[i] = true;
                stack.push((a, i));
                stack.push((i, b));
            }
        }
    }
    v.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

fn length(points: &[Point]) -> f32 {
    points.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// A hand-drawn line as a clean, smooth contour.
pub fn from_freehand(points: &[Point], tol: f32) -> Contour {
    let len = length(points);
    let closed = len > 12.0 && points[0].distance(points[points.len() - 1]) < len * 0.06;
    let mut v = simplify(points, tol);
    if closed && v.len() > 3 {
        v.pop();
    }
    let mut c = Contour::poly(&v, closed && v.len() >= 3);
    c.smooth();
    c
}

/// What a hand-drawn line turns into when the pen is held still: a straight
/// line, or an ellipse when it ends where it started.
pub fn perfect_shape(points: &[Point]) -> Contour {
    let (first, last) = (points[0], points[points.len() - 1]);
    let len = length(points);
    let b = Bounds::of(points.iter().copied());
    if len > 12.0 && first.distance(last) < len * 0.15 && b.w() > 3.0 && b.h() > 3.0 {
        let (mut rx, mut ry) = (b.w() / 2.0, b.h() / 2.0);
        if (rx / ry - 1.0).abs() < 0.2 {
            rx = (rx + ry) / 2.0;
            ry = rx;
        }
        return Contour::ellipse(b.center(), rx, ry);
    }
    Contour::line(first, last)
}

// -------------------------------------------------------------------- bounds

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bounds {
    pub const EMPTY: Self = Self { x0: f32::MAX, y0: f32::MAX, x1: f32::MIN, y1: f32::MIN };

    pub fn of(points: impl Iterator<Item = Point>) -> Self {
        points.fold(Self::EMPTY, |b, p| Self { x0: b.x0.min(p.x), y0: b.y0.min(p.y), x1: b.x1.max(p.x), y1: b.y1.max(p.y) })
    }

    pub fn union(self, o: Self) -> Self {
        Self { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    pub fn is_empty(&self) -> bool {
        self.x0 > self.x1
    }

    pub fn w(&self) -> f32 {
        (self.x1 - self.x0).max(0.0)
    }

    pub fn h(&self) -> f32 {
        (self.y1 - self.y0).max(0.0)
    }

    pub fn center(&self) -> Point {
        pt((self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0)
    }

    pub fn touches(&self, o: &Self) -> bool {
        self.x0 <= o.x1 && self.x1 >= o.x0 && self.y0 <= o.y1 && self.y1 >= o.y0
    }
}

// -------------------------------------------------------------------- layers

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Line,
    Fill,
    Both,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Gradient {
    #[default]
    None,
    Linear,
    Radial,
    Rainbow,
}

/// How line ends look.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Cap {
    #[default]
    Flat,
    Round,
    Square,
}

/// How corners of a line look.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Join {
    #[default]
    Sharp,
    Round,
    Cut,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Layer {
    pub name: String,
    pub hidden: bool,
    pub locked: bool,
    #[serde(with = "path_text")]
    pub path: Vec<Contour>,

    pub style: Style,
    pub width: f32,
    /// The line, or the inside when the style is `Fill`.
    pub color: [u8; 4],
    /// The inside when the style is `Both`.
    pub fill_color: [u8; 4],
    pub gradient: Gradient,
    pub color2: [u8; 4],
    pub angle: f32,
    /// Length of the dashes. 0 is a solid line.
    pub dash: f32,
    pub dash_gap: f32,
    pub cap: Cap,
    pub join: Join,
    /// Rounds off sharp corners, in pixels.
    pub radius: f32,
    pub opacity: f32,

    /// Whether the outline and glow of the whole crosshair apply here.
    pub outline: bool,
    pub glow: bool,
    /// Removes what is below instead of drawing.
    pub erase: bool,
    /// No soft edges.
    pub crisp: bool,
    /// Overlapping parts of the inside become holes.
    pub holes: bool,

    /// Copies turned around the middle.
    pub repeat: u32,
    pub mirror_x: bool,
    pub mirror_y: bool,

    /// Kept in one piece on purpose, for example after merging.
    pub whole: bool,
    /// The area a gradient runs over. Without it: the shape itself.
    pub span: Option<[f32; 4]>,
    /// Parts with the same number belong together, 0 is none. `turn` and
    /// `flip` say how this one is placed, see `parts`.
    pub link: u32,
    pub turn: f32,
    pub flip: bool,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            name: String::new(),
            hidden: false,
            locked: false,
            path: Vec::new(),
            style: Style::Line,
            width: 2.0,
            color: [0, 255, 102, 255],
            fill_color: [0, 255, 102, 90],
            gradient: Gradient::None,
            color2: [0, 140, 255, 255],
            angle: 0.0,
            dash: 0.0,
            dash_gap: 3.0,
            cap: Cap::Flat,
            join: Join::Sharp,
            radius: 0.0,
            opacity: 1.0,
            outline: true,
            glow: true,
            erase: false,
            crisp: false,
            holes: false,
            repeat: 1,
            mirror_x: false,
            mirror_y: false,
            whole: false,
            span: None,
            link: 0,
            turn: 0.0,
            flip: false,
        }
    }
}

/// One copy made by the symmetry settings.
#[derive(Clone, Copy)]
pub struct Placement {
    pub tf: Transform,
    flipped: bool,
}

impl Placement {
    pub fn flipped(&self) -> bool {
        self.flipped
    }
}

impl Layer {
    pub fn new(name: &str, path: Vec<Contour>) -> Self {
        Self { name: name.into(), path, ..Self::default() }
    }

    pub fn filled(name: &str, path: Vec<Contour>) -> Self {
        Self { style: Style::Fill, ..Self::new(name, path) }
    }

    /// Another shape with the looks of this layer.
    pub fn with_path(&self, name: &str, path: Vec<Contour>) -> Self {
        Self { name: name.into(), path, hidden: false, locked: false, whole: false, span: None, link: 0, turn: 0.0, flip: false, ..self.clone() }
    }

    /// Where the shape and its symmetric copies go. The first one is the
    /// shape itself.
    pub fn copies(&self) -> Vec<Placement> {
        let mut v = Vec::new();
        for k in 0..self.repeat.max(1) {
            let turn = if k == 0 { Transform::identity() } else { Transform::from_rotate(360.0 * k as f32 / self.repeat as f32) };
            for (on_x, on_y) in [(false, false), (true, false), (false, true), (true, true)] {
                if (on_x && !self.mirror_x) || (on_y && !self.mirror_y) {
                    continue;
                }
                let flip = Transform::from_scale(if on_x { -1.0 } else { 1.0 }, if on_y { -1.0 } else { 1.0 });
                v.push(Placement { tf: flip.post_concat(turn), flipped: on_x != on_y });
            }
        }
        v
    }

    /// The whole shape including its copies.
    pub fn build(&self) -> Option<Path> {
        let mut pb = PathBuilder::new();
        let base: Vec<Contour> = self.path.iter().map(|c| c.rounded(self.radius)).collect();
        for copy in self.copies() {
            for c in &base {
                let mut c = c.clone();
                c.transform(copy.tf);
                if copy.flipped {
                    // Keep the direction, so overlapping copies add up
                    // instead of cutting holes in each other.
                    c.reverse();
                }
                c.append(&mut pb);
            }
        }
        pb.finish()
    }

    /// Bounds of the shape itself, without copies or line thickness.
    pub fn bounds(&self) -> Bounds {
        Bounds::of(self.path.iter().flat_map(|c| c.flatten()))
    }

    /// Furthest distance from the middle that gets drawn.
    pub fn reach(&self) -> f32 {
        let far = self.path.iter().flat_map(|c| &c.nodes).flat_map(|n| [n.p, n.p + n.i, n.p + n.o]).map(|p| p.length()).fold(0.0, f32::max);
        let pad = match self.style {
            Style::Fill => 0.0,
            // Sharp corners stick out up to four times half the line width.
            _ if self.join == Join::Sharp && self.path.iter().any(|c| c.nodes.len() > 2) => self.width * 2.0,
            _ => self.width,
        };
        far + pad
    }

    pub fn transform(&mut self, tf: Transform) {
        for c in &mut self.path {
            c.transform(tf);
        }
        if let Some(s) = &mut self.span {
            // The colors move and grow along. Turning keeps their direction.
            let mut mid = pt((s[0] + s[2]) / 2.0, (s[1] + s[3]) / 2.0);
            tf.map_point(&mut mid);
            let k = (tf.sx * tf.sy - tf.kx * tf.ky).abs().sqrt();
            let (w, h) = ((s[2] - s[0]) / 2.0 * k, (s[3] - s[1]) / 2.0 * k);
            *s = [mid.x - w, mid.y - h, mid.x + w, mid.y + h];
        }
    }

    pub fn has_fill(&self) -> bool {
        self.style != Style::Line
    }

    pub fn has_line(&self) -> bool {
        self.style != Style::Fill
    }

    /// Whether `p` touches the shape or one of its copies. Returns where the
    /// touched copy was placed.
    pub fn hit(&self, p: Point, slack: f32) -> Option<Transform> {
        let flat: Vec<Vec<Point>> = self.path.iter().map(|c| c.flatten()).collect();
        let near = if self.has_line() { self.width / 2.0 } else { 0.0 } + slack;
        self.copies().into_iter().find_map(|copy| {
            let mut q = p;
            copy.tf.invert()?.map_point(&mut q);
            let on_line = flat.iter().any(|v| v.windows(2).any(|w| seg_distance(q, w[0], w[1]).0 <= near));
            let inside = self.has_fill() && flat.iter().any(|v| point_inside(q, v));
            (on_line || inside).then_some(copy.tf)
        })
    }

    /// Nearest place on the shape itself: contour, segment, position, distance.
    pub fn nearest(&self, p: Point) -> Option<(usize, usize, f32, f32)> {
        let mut best: Option<(usize, usize, f32, f32)> = None;
        for (ci, c) in self.path.iter().enumerate() {
            for k in 0..c.segments() {
                let steps = if c.segment(k).1 { 1 } else { 24 };
                for i in 0..steps {
                    let (t0, t1) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
                    let (d, t) = seg_distance(p, c.point_on(k, t0), c.point_on(k, t1));
                    if best.map(|b| d < b.3).unwrap_or(true) {
                        best = Some((ci, k, t0 + (t1 - t0) * t, d));
                    }
                }
            }
        }
        best
    }

    pub fn node_count(&self) -> usize {
        self.path.iter().map(|c| c.nodes.len()).sum()
    }

    /// Makes values from a file or share code safe to draw.
    fn sanitize(&mut self) {
        fn fix(v: &mut f32, lo: f32, hi: f32, default: f32) {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { default };
        }
        fix(&mut self.width, 0.1, 100.0, 2.0);
        fix(&mut self.angle, -360.0, 360.0, 0.0);
        fix(&mut self.dash, 0.0, 200.0, 0.0);
        fix(&mut self.dash_gap, 0.25, 200.0, 3.0);
        fix(&mut self.radius, 0.0, 200.0, 0.0);
        fix(&mut self.opacity, 0.0, 1.0, 1.0);
        if self.dash > 0.0 {
            self.dash = self.dash.max(0.25);
        }
        self.repeat = self.repeat.clamp(1, 72);
        fix(&mut self.turn, -360.0, 360.0, 0.0);
        self.span = self.span.filter(|s| s.iter().all(|v| v.is_finite() && v.abs() < 4.0 * LIMIT));
        for n in self.path.iter_mut().flat_map(|c| &mut c.nodes) {
            for p in [&mut n.p, &mut n.i, &mut n.o] {
                fix(&mut p.x, -LIMIT, LIMIT, 0.0);
                fix(&mut p.y, -LIMIT, LIMIT, 0.0);
            }
        }
        self.path.retain(|c| c.nodes.len() >= 2);
    }
}

fn point_inside(p: Point, v: &[Point]) -> bool {
    let mut inside = false;
    let mut j = v.len().wrapping_sub(1);
    for i in 0..v.len() {
        let (a, b) = (v[i], v[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A coordinate as it is saved: three decimals. Adding 0 turns -0 into 0.
fn saved(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0 + 0.0
}

impl Layer {
    /// Rounds the path the way saving does, so a crosshair looks exactly the
    /// same before and after.
    pub fn settle(&mut self) {
        for n in self.path.iter_mut().flat_map(|c| &mut c.nodes) {
            for v in [&mut n.p, &mut n.i, &mut n.o] {
                (v.x, v.y) = (saved(v.x), saved(v.y));
            }
        }
        self.turn = saved(self.turn);
        self.span = self.span.map(|s| s.map(saved));
    }
}

/// Keeps a drawing within safe limits. Copies count too, because a share code
/// could otherwise ask for millions of points.
pub fn sanitize(layers: &mut Vec<Layer>) {
    layers.truncate(MAX_LAYERS);
    let mut left = MAX_NODES;
    for l in layers.iter_mut() {
        l.sanitize();
        l.settle();
        let copies = l.copies().len();
        l.path.retain(|c| {
            let n = c.nodes.len() * copies;
            let fits = n <= left;
            left -= if fits { n } else { 0 };
            fits
        });
    }
    layers.retain(|l| !l.path.is_empty());
}

// --------------------------------------------------------------- text format

/// Contours as one short line of text: `z` marks a closed contour, nodes are
/// separated by spaces, contours by `;`. A node is `x,y` or, with handles,
/// `x,y,ix,iy,ox,oy`.
mod path_text {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &[Contour], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&write(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Contour>, D::Error> {
        read(&String::deserialize(d)?).ok_or_else(|| serde::de::Error::custom("bad path"))
    }

    fn write(v: &[Contour]) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        for (k, c) in v.iter().enumerate() {
            if k > 0 {
                s.push(';');
            }
            if c.closed {
                s.push('z');
            }
            for (j, n) in c.nodes.iter().enumerate() {
                if j > 0 {
                    s.push(' ');
                }
                let all = [n.p.x, n.p.y, n.i.x, n.i.y, n.o.x, n.o.y];
                for (m, x) in all[..if n.is_corner() { 2 } else { 6 }].iter().enumerate() {
                    if m > 0 {
                        s.push(',');
                    }
                    let _ = write!(s, "{}", saved(*x));
                }
            }
        }
        s
    }

    fn read(s: &str) -> Option<Vec<Contour>> {
        let mut out = Vec::new();
        for part in s.split(';').filter(|p| !p.is_empty()) {
            let (closed, body) = match part.strip_prefix('z') {
                Some(rest) => (true, rest),
                None => (false, part),
            };
            let mut nodes = Vec::new();
            for n in body.split_ascii_whitespace() {
                let v: Vec<f32> = n.split(',').map(|x| x.parse::<f32>().ok().filter(|f| f.is_finite())).collect::<Option<_>>()?;
                nodes.push(match v[..] {
                    [x, y] => Node::at(pt(x, y)),
                    [x, y, a, b, c, d] => Node { p: pt(x, y), i: pt(a, b), o: pt(c, d) },
                    _ => return None,
                });
            }
            out.push(Contour { nodes, closed });
        }
        Some(out)
    }
}

/// Saves layers without the settings that are still at their default, which
/// keeps the config file and share codes short.
pub mod compact {
    use super::Layer;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &[Layer], s: S) -> Result<S::Ok, S::Error> {
        let table = |l: &Layer| toml::Table::try_from(l).map_err(serde::ser::Error::custom);
        let default = table(&Layer::default())?;
        let mut out = Vec::with_capacity(v.len());
        for l in v {
            let mut t = table(l)?;
            t.retain(|k, x| default.get(k) != Some(x));
            out.push(t);
        }
        out.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Layer>, D::Error> {
        Vec::<Layer>::deserialize(d)
    }
}

const CLIP_PREFIX: &str = "XHL1:";

#[derive(Serialize, Deserialize)]
struct Clip {
    #[serde(with = "compact")]
    layers: Vec<Layer>,
}

/// Copied shapes as text, so they can be pasted into another crosshair.
pub fn copy_text(layers: &[Layer]) -> String {
    format!("{CLIP_PREFIX}{}", toml::to_string(&Clip { layers: layers.to_vec() }).unwrap_or_default())
}

pub fn paste_text(text: &str) -> Option<Vec<Layer>> {
    let mut c: Clip = toml::from_str(text.trim().strip_prefix(CLIP_PREFIX)?).ok()?;
    sanitize(&mut c.layers);
    Some(c.layers)
}

// -------------------------------------------------------------------- colors

/// Hue in degrees, saturation and value from 0 to 1.
pub fn hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let f = |n: f32| {
        let k = (n + h) % 6.0;
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

pub fn to_hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|x| x as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max > 0.0 { d / max } else { 0.0 }, max)
}

pub fn shift_hue(c: [u8; 4], deg: f32) -> [u8; 4] {
    let (h, s, v) = to_hsv([c[0], c[1], c[2]]);
    let [r, g, b] = hsv(h + deg, s, v);
    [r, g, b, c[3]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 0.01
    }

    #[test]
    fn layers_survive_text() {
        let mut l = Layer::new("Test", vec![Contour::circle(8.0), Contour::line(pt(1.25, -3.0), pt(9.0, 0.5))]);
        l.repeat = 5;
        l.gradient = Gradient::Rainbow;
        let text = copy_text(&[l.clone()]);
        assert!(!text.contains("opacity"), "defaults are left out: {text}");
        let back = paste_text(&text).unwrap();
        assert_eq!(back[0].repeat, 5);
        assert_eq!(back[0].gradient, Gradient::Rainbow);
        for (a, b) in l.path[0].nodes.iter().zip(&back[0].path[0].nodes) {
            assert!(close(a.p, b.p) && close(a.i, b.i) && close(a.o, b.o));
        }
    }

    #[test]
    fn bad_text_is_rejected_or_made_safe() {
        assert!(paste_text("hello").is_none());
        assert!(paste_text("XHL1:[[layers]]\npath = \"1,2,3\"").is_none());
        assert!(paste_text("XHL1:[[layers]]\npath = \"nan,2 3,4\"").is_none());
        let v = paste_text("XHL1:[[layers]]\npath = \"-99999,2 3,4\"\nrepeat = 4000000\nwidth = inf\ndash = 0.0001").unwrap();
        assert_eq!(v[0].path[0].nodes[0].p.x, -LIMIT);
        assert_eq!(v[0].repeat, 72);
        assert!(v[0].width.is_finite() && v[0].dash >= 0.25);
    }

    #[test]
    fn bending_and_straightening() {
        let mut c = Contour::line(pt(0.0, 0.0), pt(10.0, 0.0));
        c.bend(0.5);
        assert!(close(c.point_on(0, 0.5), pt(5.0, -2.5)), "{:?}", c.point_on(0, 0.5));
        assert!((c.bend_amount() - 0.5).abs() < 0.01, "{}", c.bend_amount());
        c.straighten();
        assert!(c.segment(0).1);
        // Pulling a straight line drags that exact point along.
        c.pull(0, 0.5, pt(0.0, 4.0));
        assert!(close(c.point_on(0, 0.5), pt(5.0, 4.0)));
    }

    #[test]
    fn inserting_a_point_keeps_the_shape() {
        let mut c = Contour::circle(10.0);
        let before = c.point_on(1, 0.6);
        let k = c.insert(1, 0.6);
        assert!(close(c.nodes[k].p, before));
        assert!((c.point_on(1, 0.5).length() - 10.0).abs() < 0.05);
    }

    #[test]
    fn holding_still_makes_a_perfect_shape() {
        let wobbly: Vec<Point> = (0..40).map(|i| pt(i as f32, (i as f32 * 0.9).sin())).collect();
        let c = perfect_shape(&wobbly);
        assert_eq!(c.nodes.len(), 2);
        assert!(c.segment(0).1);
        let ring: Vec<Point> = (0..=40).map(|i| polar(10.0 + (i % 3) as f32 * 0.4, i as f32 * 9.0)).collect();
        let c = perfect_shape(&ring);
        assert!(c.closed && c.nodes.len() == 4);
        let b = Bounds::of(c.flatten().into_iter());
        assert!((b.w() - b.h()).abs() < 0.01, "a near circle becomes a true circle");
    }

    #[test]
    fn copies_can_be_hit() {
        let mut l = Layer::new("", vec![Contour::line(pt(10.0, 0.0), pt(20.0, 0.0))]);
        assert!(l.hit(pt(0.0, 15.0), 1.0).is_none());
        l.repeat = 4;
        assert!(l.hit(pt(0.0, 15.0), 1.0).is_some());
        assert!(l.hit(pt(15.0, 0.0), 1.0).is_some());
    }

    #[test]
    fn freehand_is_simplified() {
        let pts: Vec<Point> = (0..200).map(|i| pt(i as f32 * 0.2, (i as f32 * 0.04).sin() * 8.0)).collect();
        let c = from_freehand(&pts, 0.3);
        assert!(c.nodes.len() < 20, "{}", c.nodes.len());
        assert!(!c.closed);
    }

    #[test]
    fn hue_round_trip() {
        for c in [[255, 0, 0], [0, 255, 102], [12, 99, 240], [200, 200, 200]] {
            let (h, s, v) = to_hsv(c);
            assert_eq!(hsv(h, s, v), c);
        }
        assert_eq!(shift_hue([255, 0, 0, 7], 120.0), [0, 255, 0, 7]);
    }
}
