//! The explorer's crosshairs. Nothing is stored: crosshair number N is worked
//! out from its number when it is needed, so ten thousand of them cost a few
//! kilobytes of code and no files.
//!
//! A number always gives the same crosshair, because favorites are saved by
//! number. Add new ones at the end (`PLAN`), never in between.

use crate::art::{pt, polar, shift_hue, Cap, Contour, Gradient, Join, Layer, Node, Style};
use crate::config::{self, Profile};
use serde::{Deserialize, Serialize};
use tiny_skia::Transform;

pub const COUNT: u32 = 10_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Classic,
    Dots,
    Rings,
    Boxes,
    Arrows,
    Neon,
    Duotone,
    Rainbow,
    Shapes,
    Scopes,
    Tech,
    Flowers,
    Pixel,
}

/// How many crosshairs each category has, in order of number.
const PLAN: [(Category, u32); 13] = [
    (Category::Classic, 1100),
    (Category::Dots, 500),
    (Category::Rings, 1000),
    (Category::Boxes, 800),
    (Category::Arrows, 600),
    (Category::Neon, 1300),
    (Category::Duotone, 800),
    (Category::Rainbow, 300),
    (Category::Shapes, 800),
    (Category::Scopes, 700),
    (Category::Tech, 800),
    (Category::Flowers, 700),
    (Category::Pixel, 600),
];

impl Category {
    pub fn all() -> impl Iterator<Item = Category> {
        PLAN.iter().map(|(c, _)| *c)
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Classic => "Classic",
            Category::Dots => "Dots",
            Category::Rings => "Rings",
            Category::Boxes => "Boxes",
            Category::Arrows => "Arrows",
            Category::Neon => "Neon",
            Category::Duotone => "Two colors",
            Category::Rainbow => "Rainbow",
            Category::Shapes => "Shapes",
            Category::Scopes => "Scopes",
            Category::Tech => "Tech",
            Category::Flowers => "Flowers",
            Category::Pixel => "Pixel art",
        }
    }
}

/// Color families for the color filter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tint {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
    Pink,
    White,
    Multi,
}

pub const TINTS: [(Tint, &str, [u8; 3]); 9] = [
    (Tint::Red, "Red", [255, 59, 48]),
    (Tint::Orange, "Orange", [255, 149, 0]),
    (Tint::Yellow, "Yellow", [255, 221, 0]),
    (Tint::Green, "Green", [40, 230, 90]),
    (Tint::Cyan, "Cyan", [0, 229, 255]),
    (Tint::Blue, "Blue", [48, 120, 255]),
    (Tint::Purple, "Purple", [160, 90, 255]),
    (Tint::Pink, "Pink", [255, 80, 190]),
    (Tint::White, "White", [245, 245, 248]),
];

const COLORS: [(&str, [u8; 3], Tint); 32] = [
    ("Red", [255, 40, 40], Tint::Red),
    ("Cyan", [0, 229, 255], Tint::Cyan),
    ("Green", [0, 255, 102], Tint::Green),
    ("White", [255, 255, 255], Tint::White),
    ("Magenta", [255, 0, 220], Tint::Pink),
    ("Yellow", [255, 232, 0], Tint::Yellow),
    ("Azure", [0, 140, 255], Tint::Blue),
    ("Orange", [255, 136, 0], Tint::Orange),
    ("Violet", [150, 80, 255], Tint::Purple),
    ("Lime", [174, 255, 0], Tint::Green),
    ("Hot pink", [255, 60, 160], Tint::Pink),
    ("Aqua", [0, 255, 210], Tint::Cyan),
    ("Coral", [255, 110, 84], Tint::Orange),
    ("Royal", [56, 84, 255], Tint::Blue),
    ("Gold", [255, 200, 40], Tint::Yellow),
    ("Mint", [130, 255, 190], Tint::Green),
    ("Crimson", [220, 10, 60], Tint::Red),
    ("Sky", [120, 205, 255], Tint::Blue),
    ("Lavender", [200, 170, 255], Tint::Purple),
    ("Emerald", [0, 200, 110], Tint::Green),
    ("Amber", [255, 176, 0], Tint::Orange),
    ("Rose", [255, 130, 165], Tint::Pink),
    ("Teal", [0, 190, 180], Tint::Cyan),
    ("Lemon", [255, 255, 120], Tint::Yellow),
    ("Indigo", [96, 60, 230], Tint::Purple),
    ("Silver", [190, 198, 210], Tint::White),
    ("Scarlet", [255, 70, 20], Tint::Red),
    ("Ice", [205, 240, 255], Tint::White),
    ("Peach", [255, 190, 140], Tint::Orange),
    ("Orchid", [225, 110, 255], Tint::Purple),
    ("Neon green", [57, 255, 20], Tint::Green),
    ("Blush", [255, 195, 220], Tint::Pink),
];

pub struct Entry {
    pub profile: Profile,
    pub category: Category,
    pub tint: Tint,
}

/// Splits one number into independent choices. `new` scrambles the number in
/// a way that never gives two crosshairs of a category the same choices.
struct Pick {
    left: u64,
    space: u64,
}

impl Pick {
    /// `space` is the product of all the `take` sizes.
    fn new(n: u32, space: u64) -> Self {
        // A prime that shares no factor with any `space` used here.
        Self { left: (n as u64 * 1_000_003 + 17) % space, space }
    }

    fn take(&mut self, n: usize) -> usize {
        let v = self.left % n as u64;
        self.left /= n as u64;
        debug_assert!(self.space % n as u64 == 0);
        self.space /= n as u64;
        v as usize
    }

    fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.take(v.len())]
    }

    fn color(&mut self) -> (&'static str, [u8; 4], Tint) {
        let (n, [r, g, b], t) = COLORS[self.take(32)];
        (n, [r, g, b, 255], t)
    }
}

pub fn entry(id: u32) -> Entry {
    let mut n = id % COUNT;
    for (category, count) in PLAN {
        if n < count {
            let (mut profile, tint) = make(category, n);
            profile.layers.iter_mut().for_each(Layer::settle);
            return Entry { profile, category, tint };
        }
        n -= count;
    }
    unreachable!("PLAN adds up to COUNT")
}

fn make(c: Category, n: u32) -> (Profile, Tint) {
    match c {
        Category::Classic => classic(n),
        Category::Dots => dots(n),
        Category::Rings => rings(n),
        Category::Boxes => boxes(n),
        Category::Arrows => arrows(n),
        Category::Neon => neon(n),
        Category::Duotone => duotone(n),
        Category::Rainbow => rainbow(n),
        Category::Shapes => shapes(n),
        Category::Scopes => scopes(n),
        Category::Tech => tech(n),
        Category::Flowers => flowers(n),
        Category::Pixel => pixel(n),
    }
}

const WHITE: [u8; 4] = [255, 255, 255, 255];

fn blank(name: String, color: [u8; 4]) -> Profile {
    Profile { name, cross: false, color, ..Profile::default() }
}

fn drawn(name: String, color: [u8; 4], layers: Vec<Layer>) -> Profile {
    Profile { custom: true, layers, ..blank(name, color) }
}

// ------------------------------------------- made of the parts of the Shape tab

fn classic(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 7 * 8 * 4 * 5 * 2);
    let (cn, color, tint) = k.color();
    let kind = k.take(7);
    let len = k.of(&[3, 4, 5, 6, 8, 10, 13, 17]);
    let thick = k.of(&[1, 2, 3, 4]);
    let gap = k.of(&[2, 3, 4, 6, 9]);
    let outline = k.take(2) == 0;
    let mut p = Profile { cross: true, cross_len: len, cross_thick: thick, cross_gap: gap, outline, ..blank(String::new(), color) };
    let dot = |p: &mut Profile| {
        p.dot = true;
        p.dot_size = thick;
        p.cross_gap += thick;
    };
    let shape = match kind {
        0 => "cross",
        1 => {
            dot(&mut p);
            "dot cross"
        }
        2 => {
            p.t_style = true;
            "T"
        }
        3 => {
            p.t_style = true;
            dot(&mut p);
            "dot T"
        }
        4 => {
            p.rotation = 45.0;
            "X"
        }
        5 => {
            p.cross_split = true;
            p.cross_len_v = len + 5;
            "tall cross"
        }
        _ => {
            p.cross_split = true;
            p.cross_len_v = len;
            p.cross_len = len + 5;
            "wide cross"
        }
    };
    p.name = format!("{cn} {shape}");
    (p, tint)
}

fn dots(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 8 * 2 * 6);
    let (cn, color, tint) = k.color();
    let size = k.of(&[2, 3, 4, 5, 6, 8, 10, 12]);
    let round = k.take(2) == 0;
    let mut p = Profile { dot: true, dot_size: size, dot_round: round, ..blank(String::new(), color) };
    let kind = match k.take(6) {
        0 => "dot",
        1 => {
            p.outline = false;
            "bare dot"
        }
        2 => {
            p.outline_thick = 2;
            "bold dot"
        }
        3 => {
            p.outline = false;
            p.glow = true;
            p.glow_size = 5.0 + size as f32;
            p.glow_strength = 2.0;
            "glow dot"
        }
        4 => {
            p.circle = true;
            p.circle_radius = size + 4;
            p.circle_thick = 1;
            "ringed dot"
        }
        _ => {
            p.outline_color = WHITE;
            if cn == "White" {
                p.outline_color = [255, 40, 40, 255];
            }
            "rimmed dot"
        }
    };
    p.name = format!("{cn} {}{kind}", if round { "" } else { "square " });
    (p, tint)
}

fn rings(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 8 * 3 * 8 * 2);
    let (cn, color, tint) = k.color();
    let r = k.of(&[5, 7, 9, 12, 15, 19, 24, 30]);
    let t = k.of(&[1, 2, 3]);
    let kind = k.take(8);
    let outline = k.take(2) == 0;
    let mut p = Profile { circle: true, circle_radius: r, circle_thick: t, outline, ..blank(String::new(), color) };
    let look = Layer { color, width: t as f32, ..Layer::default() };
    let rf = r as f32;
    let around = |p: &mut Profile, v: Vec<Layer>| {
        p.circle = false;
        p.custom = true;
        p.layers = v;
    };
    let kind = match kind {
        0 => "ring",
        1 => {
            p.dot = true;
            p.dot_round = true;
            p.dot_size = t + 1;
            "ring and dot"
        }
        2 => {
            p.cross = true;
            p.cross_gap = r + t;
            p.cross_len = 3 + r / 3;
            p.cross_thick = t;
            "target"
        }
        3 => {
            p.cross = true;
            p.cross_gap = 1;
            p.cross_len = (r / 2).max(2);
            p.cross_thick = t;
            "ringed cross"
        }
        4 => {
            around(&mut p, vec![look.with_path("Inner ring", vec![Contour::circle(rf)]), look.with_path("Outer ring", vec![Contour::circle(rf + 3.0 + 2.0 * t as f32)])]);
            "double ring"
        }
        5 => {
            let dash = rf * std::f32::consts::TAU / 16.0;
            around(&mut p, vec![Layer { dash, dash_gap: dash, ..look.with_path("Dashed ring", vec![Contour::circle(rf)]) }]);
            "dashed ring"
        }
        6 => {
            around(&mut p, vec![Layer { repeat: 4, ..look.with_path("Ring part", vec![Contour::arc(pt(0.0, 0.0), rf, 20.0, 50.0)]) }]);
            "split ring"
        }
        _ => {
            around(&mut p, vec![Layer { repeat: 3, ..look.with_path("Ring part", vec![Contour::arc(pt(0.0, 0.0), rf, 50.0, 80.0)]) }, dot_layer(&look, t as f32 * 0.5 + 0.5)]);
            "tri ring"
        }
    };
    p.name = format!("{cn} {kind}");
    (p, tint)
}

fn boxes(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 7 * 3 * 8 * 2);
    let (cn, color, tint) = k.color();
    let s = k.of(&[8, 12, 16, 20, 26, 32, 40]);
    let t = k.of(&[1, 2, 3]);
    let kind = k.take(8);
    let dot = k.take(2) == 0;
    let mut p = Profile { dot, dot_size: if t == 3 { 3 } else { 2 }, ..blank(String::new(), color) };
    let square = |p: &mut Profile, turn: f32| {
        p.square = true;
        p.square_size = s;
        p.square_thick = t;
        p.square_rotation = turn;
    };
    let corners = |p: &mut Profile, arm: u32, radius: u32, turn: f32| {
        p.brackets = true;
        p.brackets_size = s;
        p.brackets_arm = arm;
        p.brackets_thick = t;
        p.brackets_radius = radius;
        p.brackets_rotation = turn;
    };
    let kind = match kind {
        0 => {
            square(&mut p, 0.0);
            "box"
        }
        1 => {
            square(&mut p, 45.0);
            "diamond"
        }
        2 => {
            corners(&mut p, s / 4, 0, 0.0);
            "corners"
        }
        3 => {
            corners(&mut p, s / 3, s / 4, 0.0);
            "soft corners"
        }
        4 => {
            corners(&mut p, s / 4, 0, 45.0);
            "diamond corners"
        }
        5 => {
            square(&mut p, 0.0);
            p.cross = true;
            p.cross_gap = s / 2 + 1;
            p.cross_len = 3 + s / 8;
            p.cross_thick = t;
            "box cross"
        }
        6 => {
            square(&mut p, 45.0);
            corners(&mut p, s / 4, 0, 0.0);
            p.brackets_size = s + s / 2 + 4;
            "framed diamond"
        }
        _ => {
            square(&mut p, 0.0);
            p.cross = true;
            p.rotation = 45.0;
            p.cross_gap = s * 3 / 4 + 1;
            p.cross_len = 3 + s / 8;
            p.cross_thick = t;
            "box X"
        }
    };
    p.name = format!("{cn} {}{kind}", if dot { "dotted " } else { "" });
    (p, tint)
}

fn arrows(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 5 * 3 * 8 * 2);
    let (cn, color, tint) = k.color();
    let s = k.of(&[5.0_f32, 7.0, 9.0, 12.0, 16.0]);
    let w = k.of(&[1.5_f32, 2.0, 3.0]);
    let kind = k.take(8);
    let dot = k.take(2) == 0;
    let look = Layer { color, width: w, join: Join::Round, cap: Cap::Round, ..Layer::default() };
    let up = |y: f32, s: f32| Contour::poly(&[pt(-s, y + s), pt(0.0, y), pt(s, y + s)], false);
    let gap = if dot { 4.0 + w } else { 0.0 };
    let (kind, mut v) = match kind {
        0 => ("arrow", vec![look.with_path("Arrow", vec![up(gap, s)])]),
        1 => ("double arrow", vec![look.with_path("Arrows", vec![up(gap, s), up(gap + 3.0 + w * 1.6, s)])]),
        2 => ("arrow pair", vec![Layer { mirror_y: true, ..look.with_path("Arrow", vec![up(gap.max(3.0), s)]) }]),
        3 => ("arrow ring", vec![Layer { repeat: 4, ..look.with_path("Arrow", vec![up(gap.max(3.0), s * 0.6)]) }]),
        4 => ("solid arrow", vec![Layer { style: Style::Fill, ..look.with_path("Arrow", vec![Contour::poly(&[pt(0.0, gap), pt(s, gap + s * 1.5), pt(0.0, gap + s * 1.05), pt(-s, gap + s * 1.5)], true)]) }]),
        5 => ("wide arrow", vec![look.with_path("Arrow", vec![Contour::poly(&[pt(-s * 1.7, gap + s * 0.7), pt(0.0, gap), pt(s * 1.7, gap + s * 0.7)], false)])]),
        6 => ("inward arrows", vec![Layer { repeat: 4, ..look.with_path("Arrow", vec![Contour::poly(&[pt(-s * 0.5, -gap - s), pt(0.0, -gap - s * 0.4), pt(s * 0.5, -gap - s)], false)]) }]),
        _ => ("arrow and pole", vec![look.with_path("Arrow", vec![up(gap, s), Contour::line(pt(0.0, gap), pt(0.0, gap + s * 2.2))])]),
    };
    if dot {
        v.push(dot_layer(&look, w * 0.5 + 0.4));
    }
    (drawn(format!("{cn} {}{kind}", if dot { "dotted " } else { "" }), color, v), tint)
}

// -------------------------------------------------------------- drawn figures

fn dot_layer(look: &Layer, r: f32) -> Layer {
    Layer { style: Style::Fill, repeat: 1, mirror_x: false, mirror_y: false, ..look.with_path("Dot", vec![Contour::circle(r)]) }
}

/// Closed curve through points given as (x, y), a flag on each for a sharp corner.
fn blob(points: &[(f32, f32, bool)], s: f32) -> Contour {
    let v: Vec<_> = points.iter().map(|(x, y, _)| pt(x * s, y * s)).collect();
    let mut c = Contour::poly(&v, true);
    for (k, p) in points.iter().enumerate() {
        if !p.2 {
            c.smooth_node(k);
        }
    }
    c
}

pub fn heart(s: f32) -> Contour {
    let n = |x: f32, y: f32, i: (f32, f32), o: (f32, f32)| Node { p: pt(x * s, y * s), i: pt(i.0 * s, i.1 * s), o: pt(o.0 * s, o.1 * s) };
    Contour {
        nodes: vec![n(0.0, -0.45, (-0.15, -0.35), (0.15, -0.35)), n(0.95, -0.4, (0.0, -0.4), (0.0, 0.45)), n(0.0, 0.9, (0.35, -0.3), (-0.35, -0.3)), n(-0.95, -0.4, (0.0, 0.45), (0.0, -0.4))],
        closed: true,
    }
}

pub fn bolt(s: f32) -> Contour {
    Contour::poly(&[pt(0.2 * s, -s), pt(-0.6 * s, 0.15 * s), pt(-0.05 * s, 0.15 * s), pt(-0.2 * s, s), pt(0.6 * s, -0.2 * s), pt(0.05 * s, -0.2 * s)], true)
}

/// A petal pointing right, from `a` to `b` pixels from the middle.
fn petal(a: f32, b: f32, half: f32) -> Contour {
    let l = b - a;
    Contour { nodes: vec![Node { p: pt(a, 0.0), i: pt(l * 0.35, half * 1.3), o: pt(l * 0.35, -half * 1.3) }, Node { p: pt(b, 0.0), i: pt(-l * 0.35, -half * 1.3), o: pt(-l * 0.35, half * 1.3) }], closed: true }
}

/// How many figures `figure` knows.
pub const FIGURES: usize = 40;

/// Figures used by the neon, two-color and rainbow crosshairs. `s` is about
/// the distance from the middle to the edge.
pub fn figure(k: usize, s: f32, look: &Layer) -> (&'static str, Vec<Layer>) {
    let o = pt(0.0, 0.0);
    let w = look.width;
    let one = |name: &str, c: Contour| look.with_path(name, vec![c]);
    let turn = |n: u32, name: &str, c: Contour| Layer { repeat: n, ..look.with_path(name, vec![c]) };
    let fill = |l: Layer| Layer { style: Style::Fill, ..l };
    let dot = || dot_layer(look, w * 0.6 + 0.4);
    let ray = |a: f32, b: f32| Contour::line(pt(0.0, -s * a), pt(0.0, -s * b));
    match k {
        0 => ("cross", vec![turn(4, "Line", ray(0.35, 1.0))]),
        1 => ("X", vec![turn(4, "Line", Contour::line(polar(s * 0.35, 45.0), polar(s, 45.0)))]),
        2 => ("halo", vec![one("Ring", Contour::circle(s)), dot()]),
        3 => ("double halo", vec![one("Outer ring", Contour::circle(s)), one("Inner ring", Contour::circle(s * 0.5))]),
        4 => ("triangle", vec![one("Triangle", Contour::polygon(o, s, 3)), dot()]),
        5 => ("diamond", vec![one("Diamond", Contour::polygon(o, s, 4)), dot()]),
        6 => ("hexagon", vec![one("Hexagon", Contour::polygon(o, s, 6)), dot()]),
        7 => ("star", vec![one("Star", Contour::star(o, s, 0.45, 5))]),
        8 => ("sparkle", vec![fill(one("Sparkle", Contour::star(o, s, 0.22, 4)))]),
        9 => ("orbit", vec![turn(3, "Arc", Contour::arc(o, s, -130.0, 80.0)), dot()]),
        10 => ("frame", vec![turn(4, "Corner", Contour::poly(&[pt(-s * 0.8, -s * 0.35), pt(-s * 0.8, -s * 0.8), pt(-s * 0.35, -s * 0.8)], false)), dot()]),
        11 => ("target", vec![one("Ring", Contour::circle(s * 0.7)), turn(4, "Line", ray(0.5, 1.1))]),
        12 => ("burst", vec![turn(8, "Ray", ray(0.5, 1.0))]),
        13 => ("propeller", vec![turn(3, "Blade", Contour { nodes: vec![Node { o: pt(s * 0.5, -s * 0.2), ..Node::at(pt(0.0, -s * 0.2)) }, Node { i: pt(s * 0.4, s * 0.2), ..Node::at(pt(0.0, -s)) }], closed: false })]),
        14 => ("blossom", vec![turn(6, "Petal", Contour::ellipse(pt(0.0, -s * 0.65), s * 0.22, s * 0.35)), dot()]),
        15 => ("spiral", vec![one("Spiral", Contour::spiral(o, s * 0.12, s, 2.0))]),
        16 => ("shuriken", vec![fill(turn(4, "Blade", Contour::poly(&[pt(0.0, -s), pt(s * 0.28, -s * 0.28), pt(0.0, -s * 0.16)], true)))]),
        17 => ("chevrons", vec![turn(3, "Chevron", Contour::poly(&[pt(-s * 0.35, -s), pt(0.0, -s * 0.55), pt(s * 0.35, -s)], false)), dot()]),
        18 => ("infinity", vec![one("Loops", blob(&[(0.0, 0.0, false), (0.6, -0.4, false), (1.0, 0.0, false), (0.6, 0.4, false), (0.0, 0.0, false), (-0.6, -0.4, false), (-1.0, 0.0, false), (-0.6, 0.4, false)], s))]),
        19 => ("heart", vec![one("Heart", heart(s * 0.95))]),
        20 => ("bolt", vec![fill(one("Bolt", bolt(s)))]),
        21 => ("crown", vec![one("Crown", Contour::poly(&[pt(-s, -s * 0.5), pt(-s * 0.5, 0.0), pt(0.0, -s * 0.8), pt(s * 0.5, 0.0), pt(s, -s * 0.5), pt(s * 0.75, s * 0.6), pt(-s * 0.75, s * 0.6)], true))]),
        22 => {
            let mut c = Contour::arc(o, s, 50.0, 260.0);
            let inner = Contour::arc(pt(s * 0.42, 0.0), s * 0.8, 283.0, -206.0);
            c.nodes.extend(inner.nodes);
            c.closed = true;
            ("moon", vec![fill(one("Moon", c))])
        }
        23 => ("pointer", vec![fill(one("Pointer", Contour::poly(&[pt(0.0, 0.0), pt(s * 0.7, s * 1.1), pt(0.0, s * 0.75), pt(-s * 0.7, s * 1.1)], true)))]),
        24 => ("tri cross", vec![turn(3, "Line", ray(0.3, 1.0)), dot()]),
        25 => ("wings", vec![Layer { mirror_x: true, ..one("Wing", blob(&[(0.25, 0.1, true), (1.1, -0.5, true), (0.9, 0.0, false), (0.55, 0.35, false)], s)) }, dot()]),
        26 => ("eye", vec![one("Eye", blob(&[(-1.1, 0.0, true), (0.0, -0.6, false), (1.1, 0.0, true), (0.0, 0.6, false)], s)), fill(one("Pupil", Contour::circle(s * 0.22)))]),
        27 => ("drop", vec![one("Drop", blob(&[(0.0, -1.0, true), (0.55, 0.1, false), (0.0, 0.75, false), (-0.55, 0.1, false)], s))]),
        28 => ("gear", vec![one("Wheel", Contour::circle(s * 0.6)), turn(8, "Tooth", ray(0.68, 1.0)), dot()]),
        29 => ("atom", vec![Layer { repeat: 3, ..one("Orbit", Contour::ellipse(o, s, s * 0.36)) }, dot()]),
        30 => ("pinwheel", vec![turn(4, "Blade", Contour::arc(pt(0.0, -s * 0.5), s * 0.5, -90.0, 180.0))]),
        31 => ("scope", vec![turn(4, "Arc", Contour::arc(o, s, 20.0, 50.0)), turn(4, "Line", ray(0.3, 0.75))]),
        32 => ("octagon", vec![one("Octagon", Contour::polygon(o, s, 8)), turn(4, "Line", ray(0.25, 0.6))]),
        33 => ("pentagon", vec![one("Pentagon", Contour::polygon(o, s, 5)), dot()]),
        34 => ("spikes", vec![fill(turn(4, "Spike", Contour::poly(&[pt(0.0, -s * 0.25), pt(s * 0.14, -s * 0.8), pt(0.0, -s), pt(-s * 0.14, -s * 0.8)], true)))]),
        35 => ("claws", vec![turn(3, "Claw", Contour::arc(pt(s * 0.3, -s * 0.3), s * 0.6, 150.0, 130.0)), dot()]),
        36 => ("cloud ring", vec![turn(8, "Bump", Contour::arc(pt(0.0, -s * 0.72), s * 0.28, -190.0, 200.0))]),
        37 => ("crossed box", vec![turn(4, "Side", Contour::line(pt(-s * 0.4, -s * 0.75), pt(s * 0.4, -s * 0.75))), turn(4, "Line", ray(0.2, 0.5))]),
        38 => ("trident", vec![one("Fork", Contour::poly(&[pt(-s * 0.6, s), pt(-s * 0.6, s * 0.45), pt(s * 0.6, s * 0.45), pt(s * 0.6, s)], false)), one("Handle", Contour::line(pt(0.0, s * 0.15), pt(0.0, s)))]),
        _ => ("asterisk", vec![turn(6, "Ray", ray(0.0, 1.0))]),
    }
}

const SIZES: [f32; 4] = [8.0, 11.0, 15.0, 20.0];

fn neon(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, (32 * FIGURES * 4 * 2 * 2 * 2) as u64);
    let m = k.take(FIGURES);
    let (cn, color, tint) = k.color();
    let s = k.of(&SIZES);
    let w = k.of(&[1.5, 2.5]);
    let tube = k.take(2) == 0;
    let strong = k.take(2) == 0;
    // A white core with a colored glow looks like a real neon tube.
    let core = if tube { [255 - (255 - color[0]) / 6, 255 - (255 - color[1]) / 6, 255 - (255 - color[2]) / 6, 255] } else { color };
    let look = Layer { color: core, width: w, cap: Cap::Round, join: Join::Round, ..Layer::default() };
    let (name, v) = figure(m, s, &look);
    let p = Profile {
        outline: false,
        glow: true,
        glow_size: if strong { 9.0 } else { 5.0 },
        glow_strength: if strong { 2.6 } else { 1.8 },
        glow_own_color: tube,
        glow_color: color,
        ..drawn(format!("{cn} neon {name}{}", if tube { " tube" } else { "" }), color, v)
    };
    (p, tint)
}

fn duotone(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, (32 * FIGURES * 4 * 5 * 2 * 2) as u64);
    let m = k.take(FIGURES);
    let (cn, color, _) = k.color();
    let s = k.of(&SIZES);
    let second = k.take(5);
    let radial = k.take(2) == 0;
    let glow = k.take(2) == 0;
    let color2 = match second {
        // Pale colors barely change when the hue turns, so they get a clear partner.
        0 => [255, 0, 170, 255],
        1 => [0, 110, 255, 255],
        _ if color[..3].iter().all(|c| *c > 150) => [[255, 90, 0, 255], [0, 200, 120, 255], [130, 40, 255, 255]][second - 2],
        2 => shift_hue(color, 70.0),
        3 => shift_hue(color, 150.0),
        _ => WHITE,
    };
    let look = Layer {
        color,
        color2,
        gradient: if radial { Gradient::Radial } else { Gradient::Linear },
        angle: 90.0,
        width: 2.0,
        cap: Cap::Round,
        join: Join::Round,
        ..Layer::default()
    };
    let (name, v) = figure(m, s, &look);
    let p = Profile { outline: !glow, glow, glow_size: 6.0, ..drawn(format!("{cn} blend {name}"), color, v) };
    (p, Tint::Multi)
}

fn rainbow(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, (FIGURES * 4 * 4 * 2) as u64);
    let m = k.take(FIGURES);
    let s = k.of(&SIZES);
    let angle = k.of(&[0.0, 45.0, 90.0, 135.0]);
    let glow = k.take(2) == 0;
    let look = Layer { color: WHITE, gradient: Gradient::Rainbow, angle, width: 2.0, cap: Cap::Round, join: Join::Round, ..Layer::default() };
    let (name, v) = figure(m, s, &look);
    let p = Profile { outline: !glow, glow, glow_size: 6.0, ..drawn(format!("Rainbow {name}"), WHITE, v) };
    (p, Tint::Multi)
}

fn shapes(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 7 * 4 * 4 * 3 * 2);
    let (cn, color, tint) = k.color();
    let sides = 3 + k.take(7) as u32;
    let s = k.of(&SIZES);
    let kind = k.take(4);
    let style = k.take(3);
    let dot = k.take(2) == 0;
    let o = pt(0.0, 0.0);
    let name = ["triangle", "square", "pentagon", "hexagon", "heptagon", "octagon", "nonagon"][sides as usize - 3];
    let (c, name, radius) = match kind {
        0 => (Contour::polygon(o, s, sides), name.to_string(), 0.0),
        1 => (Contour::polygon(o, s, sides), format!("soft {name}"), s * 0.35),
        2 => (Contour::star(o, s, 0.5, sides), format!("{sides}-point star"), 0.0),
        _ => (Contour::star(o, s, 0.68, sides), format!("{sides}-point badge"), s * 0.14),
    };
    let base = Layer { color, fill_color: [color[0], color[1], color[2], 60], radius, join: Join::Round, ..Layer::default() };
    let mut l = base.with_path("Shape", vec![c]);
    let word = match style {
        0 => "",
        1 => {
            l.style = Style::Both;
            l.width = 1.5;
            "glass "
        }
        _ => {
            let dash = s * 0.28;
            l.dash = dash;
            l.dash_gap = dash * 0.7;
            "dashed "
        }
    };
    let mut v = vec![l];
    if dot {
        v.push(dot_layer(&base, 1.6));
    }
    (drawn(format!("{cn} {word}{name}"), color, v), tint)
}

/// Four lines on whole pixels, so they stay sharp at real size.
fn sharp_lines(look: &Layer, a: f32, b: f32, sides: &[(f32, f32)]) -> Vec<Contour> {
    let odd = look.width % 2.0;
    let m = odd / 2.0;
    sides
        .iter()
        .map(|(x, y)| {
            let near = a + if x + y > 0.0 { odd } else { 0.0 };
            let far = near + b - a;
            if *x != 0.0 { Contour::line(pt(x * near, m), pt(x * far, m)) } else { Contour::line(pt(m, y * near), pt(m, y * far)) }
        })
        .collect()
}

fn scopes(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 4 * 5 * 4 * 3 * 2);
    let (cn, color, tint) = k.color();
    let len = k.of(&[28.0_f32, 38.0, 50.0, 64.0]);
    let marks = k.take(5);
    let ring = k.take(4);
    let middle = k.take(3);
    let t_shape = k.take(2) == 0;
    let look = Layer { color, width: 1.0, crisp: true, ..Layer::default() };
    let gap = [4.0, 6.0, 0.0][middle];
    let all = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
    let sides = if t_shape { &all[..3] } else { &all[..] };
    let mut v = vec![look.with_path("Lines", sharp_lines(&look, gap, len, sides))];
    let odd = 1.0;
    let tick = |d: f32, h: f32, down_only: bool| {
        let mut c = vec![Contour::line(pt(-h, d + 0.5), pt(h + odd, d + 0.5))];
        if !down_only {
            c.push(Contour::line(pt(d + 0.5, -h), pt(d + 0.5, h + odd)));
            c.push(Contour::line(pt(-d + 0.5, -h), pt(-d + 0.5, h + odd)));
        }
        c
    };
    let name = match marks {
        0 => "sniper",
        1 => {
            v.push(look.with_path("Marks", (1..5).flat_map(|i| tick((len * i as f32 / 5.0).round(), 2.0, false)).collect()));
            "mil scope"
        }
        2 => {
            v.push(look.with_path("Drop marks", (1..6).flat_map(|i| tick((len * i as f32 / 6.0).round(), 7.0 - i as f32, true)).collect()));
            "drop scope"
        }
        3 => {
            let dots = (1..5).flat_map(|i| {
                let d = len * i as f32 / 5.0;
                [pt(d, 0.5), pt(-d, 0.5), pt(0.5, d)].map(|p| Contour::ellipse(p, 1.6, 1.6))
            });
            v.push(Layer { style: Style::Fill, crisp: false, ..look.with_path("Mil dots", dots.collect()) });
            "mil-dot scope"
        }
        _ => {
            let heavy = Layer { width: 3.0, ..look.clone() };
            v.push(heavy.with_path("Posts", sharp_lines(&heavy, (len * 0.55).round(), len, sides)));
            "hunter scope"
        }
    };
    let name = match ring {
        0 => name.to_string(),
        1 => {
            v.push(Layer { crisp: false, width: 1.5, ..look.with_path("Ring", vec![Contour::ellipse(pt(0.5, 0.5), len * 0.42, len * 0.42)]) });
            format!("ringed {name}")
        }
        2 => {
            v.push(Layer { crisp: false, width: 1.5, repeat: 4, ..look.with_path("Ring part", vec![Contour::arc(pt(0.0, 0.0), len * 0.62, 25.0, 40.0)]) });
            format!("split {name}")
        }
        _ => {
            v.push(Layer { crisp: false, width: 1.5, ..look.with_path("Lens", vec![Contour::ellipse(pt(0.5, 0.5), len * 0.85, len * 0.85)]) });
            format!("wide {name}")
        }
    };
    if middle == 1 {
        v.push(Layer { color: if tint == Tint::Red { WHITE } else { [255, 40, 40, 255] }, style: Style::Fill, crisp: false, ..look.with_path("Dot", vec![Contour::ellipse(pt(0.5, 0.5), 1.5, 1.5)]) });
    }
    (Profile { outline: marks % 2 == 0, ..drawn(format!("{cn} {name}"), color, v) }, tint)
}

fn tech(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 5 * 4 * 5 * 4 * 2);
    let (cn, color, tint) = k.color();
    let parts = k.of(&[2, 3, 4, 5, 6]);
    let s = k.of(&[12.0_f32, 16.0, 21.0, 27.0]);
    let inner = k.take(5);
    let outer = k.take(4);
    let glow = k.take(2) == 0;
    let o = pt(0.0, 0.0);
    let look = Layer { color, width: 2.0, ..Layer::default() };
    let thin = Layer { width: 1.0, opacity: 0.75, ..look.clone() };
    let step = 360.0 / parts as f32;
    let sweep = step * 0.62;
    let mut v = vec![Layer { repeat: parts, ..look.with_path("Segment", vec![Contour::arc(o, s, -90.0 - sweep / 2.0, sweep)]) }];
    let a = match inner {
        0 => {
            v.push(dot_layer(&look, 1.5));
            "radar"
        }
        1 => {
            v.push(Layer { repeat: 4, ..look.with_path("Line", vec![Contour::line(pt(0.0, -s * 0.22), pt(0.0, -s * 0.6))]) });
            "HUD"
        }
        2 => {
            v.push(thin.with_path("Inner ring", vec![Contour::circle(s * 0.55)]));
            v.push(dot_layer(&look, 1.2));
            "lock-on"
        }
        3 => {
            v.push(Layer { repeat: 3, style: Style::Fill, ..look.with_path("Pointer", vec![Contour::poly(&[pt(0.0, -s * 0.25), pt(s * 0.16, -s * 0.55), pt(-s * 0.16, -s * 0.55)], true)]) });
            "reactor"
        }
        _ => {
            v.push(Layer { repeat: parts, ..thin.with_path("Inner segment", vec![Contour::arc(o, s * 0.6, -90.0 + step / 2.0 - sweep * 0.3, sweep * 0.6)]) });
            v.push(dot_layer(&look, 1.5));
            "core"
        }
    };
    let b = match outer {
        0 => "",
        1 => {
            v.push(Layer { repeat: 24, ..thin.with_path("Tick", vec![Contour::line(pt(0.0, -s - 3.0), pt(0.0, -s - 5.0))]) });
            "ticked "
        }
        2 => {
            v.push(thin.with_path("Outer ring", vec![Contour::circle(s + 4.0)]));
            "shielded "
        }
        _ => {
            let q = s + 2.0;
            v.push(Layer { repeat: 4, ..thin.with_path("Corner", vec![Contour::poly(&[pt(-q, -q * 0.7), pt(-q, -q), pt(-q * 0.7, -q)], false)]) });
            "framed "
        }
    };
    (Profile { outline: !glow, glow, glow_size: 5.0, ..drawn(format!("{cn} {b}{a} {parts}"), color, v) }, tint)
}

fn flowers(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, 32 * 8 * 5 * 4 * 3);
    let (cn, color, tint) = k.color();
    let petals = k.of(&[3, 4, 5, 6, 7, 8, 10, 12]);
    let kind = k.take(5);
    let s = k.of(&SIZES);
    let heart_of = k.take(3);
    let half = (s * std::f32::consts::PI / petals as f32 * 0.42).min(s * 0.4);
    let look = Layer { color, width: 1.5, join: Join::Round, repeat: petals, fill_color: [color[0], color[1], color[2], 70], ..Layer::default() };
    // Petals start pointing up.
    let up = |mut c: Contour| {
        c.transform(Transform::from_rotate(-90.0));
        c
    };
    let (name, mut v) = match kind {
        0 => ("flower", vec![Layer { style: Style::Fill, ..look.with_path("Petal", vec![up(petal(s * 0.3, s, half))]) }]),
        1 => ("lily", vec![look.with_path("Petal", vec![up(petal(s * 0.25, s, half))])]),
        2 => ("daisy", vec![Layer { style: Style::Both, ..look.with_path("Petal", vec![up(Contour::ellipse(pt(s * 0.68, 0.0), s * 0.32, half * 0.8))]) }]),
        3 => ("snowflake", vec![look.with_path("Branch", vec![
            Contour::line(pt(0.0, -s * 0.2), pt(0.0, -s)),
            Contour::poly(&[pt(-s * 0.2, -s * 0.85), pt(0.0, -s * 0.62), pt(s * 0.2, -s * 0.85)], false),
        ])]),
        _ => ("swirl", vec![look.with_path("Petal", vec![Contour { nodes: vec![Node { o: pt(half * 1.8, -s * 0.1), ..Node::at(pt(0.0, -s * 0.2)) }, Node { i: pt(half * 1.2, s * 0.25), ..Node::at(pt(0.0, -s)) }], closed: false }])]),
    };
    let gold = if tint == Tint::Yellow || tint == Tint::Orange { WHITE } else { [255, 214, 60, 255] };
    let word = match heart_of {
        0 => "",
        1 => {
            v.push(Layer { color: gold, ..dot_layer(&look, s * 0.13 + 0.5) });
            "bright "
        }
        _ => {
            v.push(Layer { repeat: 1, style: Style::Line, ..look.with_path("Ring", vec![Contour::circle(s * 0.16 + 0.5)]) });
            "ringed "
        }
    };
    (drawn(format!("{cn} {word}{name} {petals}"), color, v), tint)
}

// ------------------------------------------------------------------ pixel art

/// `#` is the main color, `o` white (or black on white), `.` empty.
const BITMAPS: [(&str, &str); 24] = [
    ("heart", ".##.##. ####### ####### ####### .#####. ..###.. ...#..."),
    ("hollow heart", ".##.##. #..#..# #.....# #.....# .#...#. ..#.#.. ...#..."),
    ("skull", ".#####. ####### #oo#oo# #oo#oo# ###.### .#####. .#.#.#."),
    ("smiley", "..###.. .#####. ##o#o## ####### #o###o# .#ooo#. ..###.."),
    ("invader", "..#...#.. ...#.#... ..#####.. .##o#o##. ######### #.#####.# #.#...#.# ...#.#..."),
    ("ghost", "..###.. .#####. #oo#oo# #oo#oo# ####### ####### #.#.#.#"),
    ("star", "...#... ...#... ####### .#####. .#####. .##.##. .#...#."),
    ("sword", "......## .....### ....###. #..###.. .####... ..##.... .##.#... #......."),
    ("crown", "#..#..# #..#..# ##.#.## ####### #o#o#o# #######"),
    ("bolt", "...### ..###. .###.. ###### ..###. .###.. ##...."),
    ("pixel cross", "...#... ...#... ....... ##.#.## ....... ...#... ...#..."),
    ("pixel ring", "..###.. .#...#. #.....# #..o..# #.....# .#...#. ..###.."),
    ("creeper", "####### ####### #oo#oo# #oo#oo# ###o### ##ooo## ##o#o##"),
    ("cat", "#.....# ##...## ####### #o###o# ####### .##o##. ..###.."),
    ("mushroom", "..###.. .#o#o#. ####### #o###o# ####### ..ooo.. ..ooo.."),
    ("anchor", "..##.. ..##.. .####. ..##.. #.##.# ##..## .####."),
    ("diamond gem", ".#####. ##o#### ####### .#####. ..###.. ...#..."),
    ("arrow", "...#... ..###.. .##.##. ##...## ....... ...#..."),
    ("pixel X", "#.....# .#...#. ....... ...o... ....... .#...#. #.....#"),
    ("flame", "...#.. ..##.. .###.# .##### ##oo## #oooo# ##oo## .####."),
    ("fish", "..###..# .#o##.## ######## .####.## ..##...#"),
    ("rocket", "...#... ..###.. ..#o#.. ..#o#.. .#####. ##.#.## ...o..."),
    ("pixel T", "##.o.## ....... ...#... ...#... ...#..."),
    ("clover", ".##.##. ####### .#####. ...#... .#####. ####### .##.##."),
];

fn bitmap(text: &str, mark: char, px: f32) -> Vec<Contour> {
    let rows: Vec<&str> = text.split(' ').collect();
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as f32;
    // Whole pixels, so the picture stays sharp.
    let (x0, y0) = (-(w / 2.0).floor() * px, -(rows.len() as f32 / 2.0).floor() * px);
    let mut out = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        let mut x = 0;
        while x < row.len() {
            let run = row[x..].chars().take_while(|c| *c == mark).count();
            if run > 0 {
                let a = pt(x0 + x as f32 * px, y0 + y as f32 * px);
                out.push(Contour::rect(a, pt(a.x + run as f32 * px, a.y + px)));
            }
            x += run.max(1);
        }
    }
    out
}

fn pixel(n: u32) -> (Profile, Tint) {
    let mut k = Pick::new(n, (32 * BITMAPS.len() * 3 * 2) as u64);
    let (name, text) = BITMAPS[k.take(BITMAPS.len())];
    let (cn, color, tint) = k.color();
    let px = k.of(&[2.0_f32, 1.0, 3.0]);
    let glow = k.take(2) == 0;
    let look = Layer { color, crisp: true, style: Style::Fill, ..Layer::default() };
    let mut v = vec![look.with_path("Pixels", bitmap(text, '#', px))];
    let details = bitmap(text, 'o', px);
    if !details.is_empty() {
        let c = if tint == Tint::White { [20, 20, 24, 255] } else { WHITE };
        v.push(Layer { color: c, glow: false, ..look.with_path("Details", details) });
    }
    (Profile { outline: !glow, glow, glow_size: 5.0, ..drawn(format!("{cn} {name}"), color, v) }, tint)
}

// ------------------------------------------------------- saved by the user

/// Favorites and own presets, in their own file: the overlay never reads it.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Saved {
    pub favorites: Vec<u32>,
    pub presets: Vec<Profile>,
}

impl Saved {
    fn path() -> std::path::PathBuf {
        config::dir().join("library.toml")
    }

    pub fn load() -> Self {
        let Ok(text) = std::fs::read_to_string(Self::path()) else { return Self::default() };
        Self::parse(&text).unwrap_or_else(|| {
            // Keep a file that can't be read instead of overwriting it.
            let _ = std::fs::copy(Self::path(), config::dir().join("library.toml.bak"));
            Self::default()
        })
    }

    fn parse(text: &str) -> Option<Self> {
        let mut s: Self = toml::from_str(text).ok()?;
        s.favorites.retain(|id| *id < COUNT);
        for p in &mut s.presets {
            p.sanitize();
        }
        Some(s)
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(config::dir())?;
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = config::dir().join("library.toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, Self::path())
    }

    pub fn toggle_favorite(&mut self, id: u32) -> bool {
        match self.favorites.iter().position(|f| *f == id) {
            Some(i) => {
                self.favorites.remove(i);
                false
            }
            None => {
                self.favorites.push(id);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;
    use std::collections::HashMap;
    use std::hash::{DefaultHasher, Hash, Hasher};

    #[test]
    fn the_plan_adds_up() {
        assert_eq!(PLAN.iter().map(|(_, n)| n).sum::<u32>(), COUNT);
    }

    /// Draws all of them: every one must be visible, fit, and look different
    /// from every other one.
    #[test]
    fn all_ten_thousand_are_visible_and_different() {
        let mut seen: HashMap<u64, u32> = HashMap::new();
        let mut same = Vec::new();
        for id in 0..COUNT {
            let e = entry(id);
            let f = render::render(&e.profile, false);
            assert!(f.rgba.chunks_exact(4).filter(|p| p[3] > 60).count() >= 4, "#{id} {} is invisible", e.profile.name);
            assert!(f.w <= 240, "#{id} {} is too big: {}", e.profile.name, f.w);
            let mut h = DefaultHasher::new();
            f.rgba.hash(&mut h);
            if let Some(other) = seen.insert(h.finish(), id) {
                same.push((other, id, e.profile.name));
            }
        }
        assert!(same.is_empty(), "{} look the same: {:?}", same.len(), &same[..same.len().min(30)]);
    }

    #[test]
    fn they_survive_saving_and_sharing() {
        for id in (0..COUNT).step_by(37) {
            let mut p = entry(id).profile;
            let back = config::import_any(&config::export_code(&p)).unwrap();
            p.sanitize();
            assert_eq!((back.layers.len(), &back.name), (p.layers.len(), &p.name), "#{id}");
            let (a, b) = (render::render(&p, false), render::render(&back, false));
            assert!((a.w, a.rgba) == (b.w, b.rgba), "#{id} {} looks different", p.name);
        }
    }

    #[test]
    fn saved_file_round_trip() {
        let mut s = Saved::default();
        assert!(s.toggle_favorite(5000));
        assert!(s.toggle_favorite(7));
        assert!(!s.toggle_favorite(5000));
        s.presets.push(entry(6100).profile);
        let back = Saved::parse(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert_eq!(back.favorites, [7]);
        assert_eq!(back.presets[0].name, s.presets[0].name);
        assert!(Saved::parse("favorites = [99999999]").unwrap().favorites.is_empty());
    }
}
