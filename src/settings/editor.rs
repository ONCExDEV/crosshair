//! The editor: draw, bend, move and style every part of a crosshair.
//!
//! Each frame works on a copy of the drawing (`doc`). When it differs from
//! the crosshair afterwards it is written back, so undo, saving and the live
//! overlay work the same way as for the sliders on the other pages.

use super::*;
use xh::art::{self, pt, Bounds, Cap, Contour, Gradient, Join, Layer, Node, Style};
use xh::library;
use xh::parts;

type Pt = tiny_skia::Point;
use tiny_skia::Transform;

/// Holding the mouse still this long turns a drawn line into a perfect one.
const HOLD_SECONDS: f64 = 0.45;
const ZOOMS: [f32; 14] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 24.0, 32.0, 48.0, 64.0];
/// Explains the setting, also on the other pages.
pub(super) const TOGETHER_TIP: &str = "On: drag one arm and all arms follow. Off: every part changes on its own.";
const PANEL: f32 = 296.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    #[default]
    Select,
    Points,
    Pencil,
    Line,
    Pen,
    Rect,
    Ellipse,
    Polygon,
    Star,
    Arc,
    Pixel,
    Eraser,
    Fill,
    Pick,
    Hand,
}

/// Tool, name, key, and the help text under the canvas.
const TOOLS: [(Tool, &str, egui::Key, &str); 15] = [
    (Tool::Select, "Select and move", egui::Key::V, "Click any part to select it, drag to move. Shift: select more. Ctrl+M: all matching parts. Alt + drag: copy. Double-click: edit its points."),
    (Tool::Points, "Points and bend", egui::Key::A, "Drag a line to bend it. Drag a point to move it. Double-click a line to add a point, or a point to make it smooth or sharp. Delete removes it."),
    (Tool::Pencil, "Pencil", egui::Key::P, "Draw freely. Hold still before letting go: your line becomes perfectly straight, a loop becomes a perfect circle. Shift: always straight."),
    (Tool::Line, "Straight line", egui::Key::L, "Drag to draw a straight line. Shift: steps of 15 degrees. Alt: grow from the middle."),
    (Tool::Pen, "Curve", egui::Key::B, "Click for corners, click and drag for curves. Click the first point to close it. Enter or double-click finishes, Esc stops."),
    (Tool::Rect, "Rectangle", egui::Key::R, "Drag to draw. Shift: square. Alt: grow from the middle."),
    (Tool::Ellipse, "Circle", egui::Key::O, "Drag to draw. Shift: perfect circle. Alt: grow from the middle."),
    (Tool::Polygon, "Polygon", egui::Key::G, "Drag from the middle outwards. Shift: steps of 15 degrees. Set the number of sides on the right."),
    (Tool::Star, "Star", egui::Key::S, "Drag from the middle outwards. Shift: steps of 15 degrees. Set the number of points on the right."),
    (Tool::Arc, "Arc", egui::Key::C, "Drag from the middle outwards to draw part of a circle. Set how much of the circle on the right."),
    (Tool::Pixel, "Pixels", egui::Key::X, "Draw pixel by pixel. Start on a filled pixel to remove pixels."),
    (Tool::Eraser, "Eraser", egui::Key::E, "Rub out parts of what is below. The eraser line is a shape too: select it to move or delete it."),
    (Tool::Fill, "Paint bucket", egui::Key::F, "Click a shape to give it the current color."),
    (Tool::Pick, "Pick a style", egui::Key::I, "Click a shape to use its color and thickness for what you draw next."),
    (Tool::Hand, "Move the view", egui::Key::H, "Drag to move the view. Holding Space or the middle mouse button does the same with any tool. Scroll to zoom."),
];

#[derive(Clone, Copy, PartialEq, Default)]
enum Panel {
    #[default]
    Shape,
    Whole,
}

/// What a held freehand line has become.
#[derive(Clone)]
enum Held {
    No,
    Line,
    Loop { shape: Contour, size: f32 },
}

/// Which layer, contour and node.
type NodeRef = (usize, usize, usize);

#[derive(Default)]
enum Drag {
    #[default]
    None,
    Pan,
    Marquee { from: Pt },
    Move { from: Pt, orig: Vec<(usize, Layer)>, grabbed: usize, unplace: Transform },
    Scale { handle: (i8, i8), bounds: Bounds, orig: Vec<(usize, Layer)> },
    Rotate { center: Pt, from: f32, orig: Vec<(usize, Layer)> },
    Draw { from: Pt },
    Freehand { pts: Vec<Pt>, rest: Pt, since: f64, held: Held },
    PenHandle,
    Nodes { from: Pt, orig: Vec<(usize, Layer)> },
    Handle { node: NodeRef, out: bool },
    Bend { at: NodeRef, t: f32, from: Pt, orig: Layer },
    Pixels { add: bool, last: (i32, i32) },
}

pub struct Editor {
    pub tool: Tool,
    /// The look and symmetry of what is drawn next.
    brush: Layer,
    pub sel: Vec<usize>,
    /// Changing one part also changes the parts that belong with it.
    together: bool,
    /// This change is only for what is selected, such as a new order.
    alone: bool,
    /// How many times "Around the middle" copies.
    around: u32,
    nodes: Vec<NodeRef>,
    drag: Drag,
    draft: Option<Layer>,
    pen: Contour,
    /// Screen pixels per crosshair pixel.
    zoom: f32,
    pan: egui::Vec2,
    fit: bool,
    grid: bool,
    snap: bool,
    step: f32,
    pixels: bool,
    panel: Panel,
    sides: u32,
    points: u32,
    inner: f32,
    sweep: f32,
    eraser: f32,
    /// The crosshair being edited, to notice a switch.
    profile: Option<usize>,
    view: Option<egui::TextureHandle>,
    view_key: String,
    guides: (Option<f32>, Option<f32>),
    cursor: Option<Pt>,
    /// Where the canvas was drawn last: its rectangle and the middle.
    pub canvas: Rect,
    /// Select this layer when the editor opens (the `--layer` flag).
    pub show_first: Option<usize>,
    pub origin: Pos2,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            tool: Tool::Select,
            brush: Layer { fill_color: [0, 255, 102, 90], ..Layer::default() },
            sel: Vec::new(),
            together: false,
            alone: false,
            around: 4,
            nodes: Vec::new(),
            drag: Drag::None,
            draft: None,
            pen: Contour::default(),
            zoom: 10.0,
            pan: vec2(0.0, 0.0),
            fit: true,
            grid: true,
            snap: true,
            step: 1.0,
            pixels: false,
            panel: Panel::Shape,
            sides: 6,
            points: 5,
            inner: 0.45,
            sweep: 120.0,
            eraser: 4.0,
            profile: None,
            view: None,
            view_key: String::new(),
            guides: (None, None),
            cursor: None,
            canvas: Rect::NOTHING,
            show_first: None,
            origin: Pos2::ZERO,
        }
    }
}

/// Commands that work on the selected shapes.
#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    Duplicate,
    Delete,
    Copy,
    Cut,
    SelectAll,
    FlipH,
    FlipV,
    Turn(f32),
    Forward,
    Backward,
    Front,
    Back,
    Center,
    Align(i8, i8),
    Straighten,
    MakeLine,
    Smooth,
    Simplify,
    CloseOpen,
    Merge,
    Split,
    /// Selects the parts that belong together.
    Matching,
    Around(u32),
    Mirror(bool, bool),
    ToGrid,
}

pub fn tool_named(s: &str) -> Option<Tool> {
    TOOLS.iter().find(|t| format!("{:?}", t.0).eq_ignore_ascii_case(s)).map(|t| t.0)
}

fn angle(p: Pt) -> f32 {
    p.y.atan2(p.x).to_degrees()
}

fn turn_at(deg: f32, c: Pt) -> Transform {
    Transform::from_rotate_at(deg, c.x, c.y)
}

fn scale_at(sx: f32, sy: f32, c: Pt) -> Transform {
    Transform::from_row(sx, 0.0, 0.0, sy, c.x - sx * c.x, c.y - sy * c.y)
}

/// `to` moved so the line from `from` runs at a multiple of 15 degrees.
fn steady(from: Pt, to: Pt) -> Pt {
    let d = to - from;
    let a = (angle(d) / 15.0).round() * 15.0;
    from + art::polar(d.length() * (angle(d) - a).to_radians().cos(), a)
}

impl Editor {
    fn begin(&mut self, profile: usize) {
        self.profile = Some(profile);
        self.sel = self.show_first.take().into_iter().collect();
        self.nodes.clear();
        self.drag = Drag::None;
        self.draft = None;
        self.pen = Contour::default();
        self.fit = true;
    }

    pub fn set_tool(&mut self, tool: Tool, doc: &mut Vec<Layer>) {
        if tool != self.tool {
            self.finish_pen(doc);
            self.tool = tool;
            self.nodes.clear();
            if !matches!(tool, Tool::Select | Tool::Points) {
                self.sel.clear();
            }
        }
    }

    /// Window points per crosshair pixel.
    pub fn unit(&self, ppp: f32) -> f32 {
        self.zoom / ppp
    }

    fn drawing(&self) -> bool {
        !matches!(self.tool, Tool::Select | Tool::Points | Tool::Hand)
    }

    fn add(&mut self, doc: &mut Vec<Layer>, l: Layer) {
        if doc.len() < art::MAX_LAYERS {
            doc.push(l);
            self.sel = vec![doc.len() - 1];
            self.nodes.clear();
        }
    }

    fn finish_pen(&mut self, doc: &mut Vec<Layer>) {
        let c = std::mem::take(&mut self.pen);
        self.draft = None;
        if c.nodes.len() >= 2 {
            let l = self.brush.with_path("Curve", vec![c]);
            self.add(doc, l);
        }
    }

    fn bounds(&self, doc: &[Layer]) -> Bounds {
        self.sel.iter().map(|i| doc[*i].bounds()).fold(Bounds::EMPTY, Bounds::union)
    }

    fn selected(&self, doc: &[Layer]) -> Vec<(usize, Layer)> {
        self.sel.iter().filter(|i| !doc[**i].locked).map(|i| (*i, doc[*i].clone())).collect()
    }

    // ------------------------------------------------------------ commands

    fn run(&mut self, cmd: Cmd, doc: &mut Vec<Layer>, ctx: &egui::Context) {
        if cmd == Cmd::SelectAll {
            self.sel = (0..doc.len()).filter(|i| !doc[*i].hidden && !doc[*i].locked).collect();
            self.nodes.clear();
            return;
        }
        if cmd == Cmd::Delete && self.tool == Tool::Points && !self.nodes.is_empty() {
            return self.delete_nodes(doc);
        }
        self.sel.sort_unstable();
        self.nodes.clear();
        if self.sel.is_empty() {
            return;
        }
        self.alone |= matches!(cmd, Cmd::Front | Cmd::Back | Cmd::Forward | Cmd::Backward | Cmd::Merge | Cmd::Split | Cmd::Around(_) | Cmd::Mirror(..));
        if cmd == Cmd::Matching || (self.together && matches!(cmd, Cmd::Delete | Cmd::Cut)) {
            self.sel = self.matching(doc);
        }
        let b = self.bounds(doc);
        let mid = b.center();
        let picked: Vec<usize> = self.sel.iter().copied().filter(|i| !doc[*i].locked).collect();
        let all = |doc: &mut Vec<Layer>, f: &mut dyn FnMut(&mut Layer)| picked.iter().for_each(|i| f(&mut doc[*i]));
        let contours = |doc: &mut Vec<Layer>, f: &mut dyn FnMut(&mut Contour)| picked.iter().for_each(|i| doc[*i].path.iter_mut().for_each(&mut *f));
        match cmd {
            Cmd::Copy | Cmd::Cut => {
                let v: Vec<Layer> = self.sel.iter().map(|i| doc[*i].clone()).collect();
                ctx.copy_text(art::copy_text(&v));
                if cmd == Cmd::Cut {
                    self.remove(&picked, doc);
                }
            }
            Cmd::Duplicate => {
                let copies: Vec<Layer> = self.sel.iter().map(|i| doc[*i].clone()).collect();
                self.insert(doc, copies, true);
            }
            Cmd::Delete => self.remove(&picked, doc),
            Cmd::FlipH => all(doc, &mut |l| l.transform(scale_at(-1.0, 1.0, mid))),
            Cmd::FlipV => all(doc, &mut |l| l.transform(scale_at(1.0, -1.0, mid))),
            Cmd::Turn(deg) => all(doc, &mut |l| l.transform(turn_at(deg, mid))),
            Cmd::Center => all(doc, &mut |l| l.transform(Transform::from_translate(-mid.x, -mid.y))),
            Cmd::Align(x, y) => {
                // Several shapes line up with each other, one with the middle.
                let target = if picked.len() > 1 { b } else { Bounds { x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 } };
                all(doc, &mut |l| {
                    let m = l.bounds();
                    let d = |how: i8, lo: f32, hi: f32, a: f32, b: f32| match how {
                        -1 => a - lo,
                        0 => (a + b) / 2.0 - (lo + hi) / 2.0,
                        1 => b - hi,
                        _ => 0.0,
                    };
                    l.transform(Transform::from_translate(d(x, m.x0, m.x1, target.x0, target.x1), d(y, m.y0, m.y1, target.y0, target.y1)));
                });
            }
            Cmd::Straighten => contours(doc, &mut |c| c.straighten()),
            Cmd::MakeLine => contours(doc, &mut |c| c.to_line()),
            Cmd::Smooth => contours(doc, &mut |c| c.smooth()),
            Cmd::Simplify => contours(doc, &mut |c| c.simplify(0.5)),
            Cmd::CloseOpen => contours(doc, &mut |c| c.closed = !c.closed && c.nodes.len() > 2),
            Cmd::ToGrid => {
                let step = self.step;
                let near = |v: f32| (v / step).round() * step;
                contours(doc, &mut |c| c.nodes.iter_mut().for_each(|n| n.p = pt(near(n.p.x), near(n.p.y))));
            }
            Cmd::Front | Cmd::Back | Cmd::Forward | Cmd::Backward => self.reorder(cmd, doc),
            Cmd::Merge if picked.len() > 1 => {
                let mut path = Vec::new();
                for i in &picked {
                    path.extend(placed(&doc[*i]));
                }
                let l = Layer { repeat: 1, mirror_x: false, mirror_y: false, whole: true, ..doc[picked[0]].with_path("Merged shape", path) };
                self.remove(&picked, doc);
                self.add(doc, l);
            }
            Cmd::Around(n) => all(doc, &mut |l| l.repeat = n),
            Cmd::Mirror(x, y) => all(doc, &mut |l| (l.mirror_x, l.mirror_y) = (x, y)),
            Cmd::Split => {
                let mut parts = Vec::new();
                for i in &picked {
                    parts.extend(doc[*i].path.iter().map(|c| doc[*i].with_path(&doc[*i].name, vec![c.clone()])));
                }
                if parts.len() > picked.len() && doc.len() + parts.len() <= art::MAX_LAYERS {
                    self.remove(&picked, doc);
                    self.insert(doc, parts, false);
                }
            }
            _ => {}
        }
    }

    /// What is selected, plus every part that belongs with it.
    fn matching(&self, doc: &[Layer]) -> Vec<usize> {
        let links: Vec<u32> = self.sel.iter().map(|i| doc[*i].link).filter(|l| *l != 0).collect();
        (0..doc.len()).filter(|i| self.sel.contains(i) || links.contains(&doc[*i].link)).collect()
    }

    /// Makes real parts of symmetry and of loose pieces. What was selected
    /// stays selected.
    fn take_apart(&mut self, doc: &mut Vec<Layer>) {
        let (v, from) = parts::separate(doc);
        if v.len() != doc.len() {
            self.sel = (0..v.len()).filter(|i| self.sel.contains(&from[*i])).collect();
            self.nodes.clear();
            *doc = v;
        }
    }

    fn remove(&mut self, which: &[usize], doc: &mut Vec<Layer>) {
        let mut i = 0;
        doc.retain(|_| {
            i += 1;
            !which.contains(&(i - 1))
        });
        self.sel.clear();
        self.nodes.clear();
    }

    /// Puts shapes on top and selects them.
    pub fn insert(&mut self, doc: &mut Vec<Layer>, mut v: Vec<Layer>, shift: bool) {
        v.truncate(art::MAX_LAYERS.saturating_sub(doc.len()));
        if shift {
            v.iter_mut().for_each(|l| l.transform(Transform::from_translate(2.0, 2.0)));
        }
        // A copy does not follow the original.
        v.iter_mut().for_each(|l| l.link = 0);
        let at = doc.len();
        doc.extend(v);
        self.sel = (at..doc.len()).collect();
        self.nodes.clear();
        self.tool = Tool::Select;
    }

    fn reorder(&mut self, cmd: Cmd, doc: &mut [Layer]) {
        let n = doc.len();
        let up = matches!(cmd, Cmd::Front | Cmd::Forward);
        for _ in 0..if matches!(cmd, Cmd::Front | Cmd::Back) { n } else { 1 } {
            let order: Vec<usize> = if up { self.sel.iter().rev().copied().collect() } else { self.sel.clone() };
            let mut now = self.sel.clone();
            for i in order {
                let j = if up { i + 1 } else { i.wrapping_sub(1) };
                // Shapes that are already next to the edge stay in order.
                if j < n && !now.contains(&j) {
                    doc.swap(i, j);
                    now.iter_mut().filter(|x| **x == i).for_each(|x| *x = j);
                }
            }
            now.sort_unstable();
            self.sel = now;
        }
    }

    fn delete_nodes(&mut self, doc: &mut Vec<Layer>) {
        let mut v = std::mem::take(&mut self.nodes);
        v.sort_unstable();
        for (l, c, n) in v.into_iter().rev() {
            doc[l].path[c].nodes.remove(n);
        }
        for l in doc.iter_mut() {
            l.path.retain(|c| c.nodes.len() >= 2);
        }
        let before = doc.len();
        doc.retain(|l| !l.path.is_empty());
        if doc.len() != before {
            self.sel.clear();
        }
    }

    // -------------------------------------------------------------- canvas

    fn to_screen(&self, ppp: f32, p: Pt) -> Pos2 {
        self.origin + vec2(p.x, p.y) * self.unit(ppp)
    }

    fn to_art(&self, ppp: f32, p: Pos2) -> Pt {
        let d = (p - self.origin) / self.unit(ppp);
        pt(d.x, d.y)
    }

    fn snapped(&self, p: Pt, free: bool) -> Pt {
        if !self.snap || free {
            return p;
        }
        // Lines of an odd thickness are sharp when they run through the middle
        // of a pixel. With symmetry that would make the copies miss each other.
        let w = self.brush.width;
        let line = matches!(self.tool, Tool::Line | Tool::Pen | Tool::Rect | Tool::Pencil) && self.brush.has_line();
        let half = if line && self.step == 1.0 && w.fract() == 0.0 && w % 2.0 == 1.0 && self.brush.copies().len() == 1 { 0.5 } else { 0.0 };
        let f = |v: f32| ((v - half) / self.step).round() * self.step + half;
        pt(f(p.x), f(p.y))
    }

    fn zoom_by(&mut self, steps: i32, at: Pos2, ppp: f32) {
        let i = ZOOMS.iter().position(|z| *z >= self.zoom).unwrap_or(ZOOMS.len() - 1) as i32;
        let z = ZOOMS[(i + steps).clamp(0, ZOOMS.len() as i32 - 1) as usize];
        // Keep the place under the mouse where it is.
        let keep = self.to_art(ppp, at);
        self.zoom = z;
        self.pan = at - self.canvas.center() - vec2(keep.x, keep.y) * (z / ppp);
        self.fit = false;
    }

    /// The eight resize handles around `b`, as (x, y) sides of -1, 0 or 1.
    fn scale_handles(b: &Bounds) -> Vec<((i8, i8), Pt)> {
        let mut v = Vec::new();
        for y in [-1i8, 0, 1] {
            for x in [-1i8, 0, 1] {
                // A flat shape can only be stretched along its length.
                if (x == 0 && y == 0) || (b.w() < 0.5 && x != 0) || (b.h() < 0.5 && y != 0) {
                    continue;
                }
                let c = b.center();
                v.push(((x, y), pt(c.x + x as f32 * b.w() / 2.0, c.y + y as f32 * b.h() / 2.0)));
            }
        }
        v
    }

    /// A single straight or bent line gets end points and a bend knob
    /// instead of a box.
    fn lone_line(&self, doc: &[Layer]) -> Option<usize> {
        match self.sel[..] {
            [i] if doc[i].path.len() == 1 && doc[i].path[0].nodes.len() == 2 && !doc[i].path[0].closed => Some(i),
            _ => None,
        }
    }

    fn rotate_knob(&self, b: &Bounds, ppp: f32) -> Pos2 {
        self.to_screen(ppp, pt(b.center().x, b.y0)) - vec2(0.0, 26.0)
    }

    fn top_hit(&self, doc: &[Layer], p: Pt, slack: f32) -> Option<(usize, Transform)> {
        // What is selected wins, so it can be dragged from below other shapes.
        let order = self.sel.iter().copied().chain((0..doc.len()).rev());
        order.into_iter().filter(|i| !doc[*i].hidden && !doc[*i].locked).find_map(|i| doc[i].hit(p, slack).map(|tf| (i, tf)))
    }

    fn press(&mut self, doc: &mut Vec<Layer>, at: Pos2, ppp: f32, mods: egui::Modifiers, time: f64) {
        let p = self.to_art(ppp, at);
        let slack = 6.0 * ppp / self.zoom;
        let snap = self.snapped(p, mods.ctrl);
        match self.tool {
            Tool::Hand => self.drag = Drag::Pan,
            Tool::Select => {
                let near = |q: Pos2| q.distance(at) < 8.0;
                if let Some(i) = self.lone_line(doc).filter(|i| !doc[*i].locked) {
                    let c = &doc[i].path[0];
                    if let Some(n) = (0..2).find(|n| near(self.to_screen(ppp, c.nodes[*n].p))) {
                        self.nodes = vec![(i, 0, n)];
                        self.drag = Drag::Nodes { from: c.nodes[n].p, orig: vec![(i, doc[i].clone())] };
                        return;
                    }
                    let middle = c.point_on(0, 0.5);
                    if near(self.to_screen(ppp, middle)) {
                        self.drag = Drag::Bend { at: (i, 0, 0), t: 0.5, from: middle, orig: doc[i].clone() };
                        return;
                    }
                } else if !self.sel.is_empty() {
                    let b = self.bounds(doc);
                    let orig = self.selected(doc);
                    if near(self.rotate_knob(&b, ppp)) {
                        self.drag = Drag::Rotate { center: b.center(), from: angle(p - b.center()), orig };
                        return;
                    }
                    if let Some((handle, _)) = Self::scale_handles(&b).into_iter().find(|(_, q)| near(self.to_screen(ppp, *q))) {
                        self.drag = Drag::Scale { handle, bounds: b, orig };
                        return;
                    }
                }
                match self.top_hit(doc, p, slack) {
                    Some((i, tf)) => {
                        let inside = self.sel.contains(&i);
                        if mods.shift {
                            if inside {
                                self.sel.retain(|x| *x != i);
                                return;
                            }
                            self.sel.push(i);
                        } else if !inside {
                            self.sel = vec![i];
                        }
                        let mut grabbed = i;
                        if mods.alt {
                            // Leave the original and drag a copy.
                            let slot = self.sel.iter().position(|x| *x == i).unwrap_or(0);
                            let copies: Vec<Layer> = self.sel.iter().map(|k| doc[*k].clone()).collect();
                            self.insert(doc, copies, false);
                            grabbed = *self.sel.get(slot).unwrap_or(&i);
                        }
                        let unplace = Transform { tx: 0.0, ty: 0.0, ..tf }.invert().unwrap_or_default();
                        self.drag = Drag::Move { from: p, orig: self.selected(doc), grabbed, unplace };
                    }
                    None => {
                        if !mods.shift {
                            self.sel.clear();
                        }
                        self.drag = Drag::Marquee { from: p };
                    }
                }
            }
            Tool::Points => self.press_points(doc, at, p, ppp, mods, slack),
            Tool::Pencil | Tool::Eraser => {
                self.sel.clear();
                self.drag = Drag::Freehand { pts: vec![p], rest: p, since: time, held: Held::No };
            }
            Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::Arc => {
                self.sel.clear();
                self.drag = Drag::Draw { from: snap };
            }
            Tool::Pen => {
                self.sel.clear();
                if let Some(first) = self.pen.nodes.first() {
                    if self.pen.nodes.len() > 2 && self.to_screen(ppp, first.p).distance(at) < 9.0 {
                        self.pen.closed = true;
                        self.finish_pen(doc);
                        return;
                    }
                }
                let q = match self.pen.nodes.last() {
                    Some(last) if mods.shift => steady(last.p, snap),
                    _ => snap,
                };
                self.pen.nodes.push(Node::at(q));
                self.drag = Drag::PenHandle;
            }
            Tool::Pixel => {
                let cell = (p.x.floor() as i32, p.y.floor() as i32);
                let add = !doc.iter().any(|l| is_pixel_art(l) && has_pixel(l, cell));
                self.drag = Drag::Pixels { add, last: cell };
                self.paint_pixel(doc, cell, add);
            }
            Tool::Fill => {
                if let Some((i, _)) = self.top_hit(doc, p, slack) {
                    doc[i].color = self.brush.color;
                    doc[i].fill_color = self.brush.fill_color;
                    doc[i].gradient = self.brush.gradient;
                    doc[i].color2 = self.brush.color2;
                    doc[i].angle = self.brush.angle;
                }
            }
            Tool::Pick => {
                if let Some((i, _)) = self.top_hit(doc, p, slack) {
                    let (repeat, x, y) = (self.brush.repeat, self.brush.mirror_x, self.brush.mirror_y);
                    self.brush = Layer { repeat, mirror_x: x, mirror_y: y, erase: false, ..doc[i].with_path("", Vec::new()) };
                }
            }
        }
    }

    fn press_points(&mut self, doc: &mut [Layer], at: Pos2, p: Pt, ppp: f32, mods: egui::Modifiers, slack: f32) {
        // Handles of the selected points come first: they can sit on a line.
        for &(l, c, n) in &self.nodes {
            let node = doc[l].path[c].nodes[n];
            for (out, h) in [(true, node.o), (false, node.i)] {
                if h.length() > 1e-3 && self.to_screen(ppp, node.p + h).distance(at) < 8.0 {
                    self.drag = Drag::Handle { node: (l, c, n), out };
                    return;
                }
            }
        }
        if let Some(hit) = self.node_at(doc, at, ppp) {
            if mods.shift {
                if let Some(i) = self.nodes.iter().position(|n| *n == hit) {
                    self.nodes.remove(i);
                    return;
                }
                self.nodes.push(hit);
            } else if !self.nodes.contains(&hit) {
                self.nodes = vec![hit];
            }
            let (l, c, n) = hit;
            self.drag = Drag::Nodes { from: doc[l].path[c].nodes[n].p, orig: self.selected(doc) };
            return;
        }
        if let Some((l, (c, k, t, _))) = self.line_at(doc, p, slack) {
            self.nodes.clear();
            self.drag = Drag::Bend { at: (l, c, k), t, from: p, orig: doc[l].clone() };
            return;
        }
        self.nodes.clear();
        match self.top_hit(doc, p, slack) {
            Some((i, _)) => self.sel = vec![i],
            None => self.drag = Drag::Marquee { from: p },
        }
    }

    fn node_at(&self, doc: &[Layer], at: Pos2, ppp: f32) -> Option<NodeRef> {
        self.all_nodes(doc).into_iter().find(|(l, c, n)| self.to_screen(ppp, doc[*l].path[*c].nodes[*n].p).distance(at) < 8.0)
    }

    fn all_nodes(&self, doc: &[Layer]) -> Vec<NodeRef> {
        let one = |l: usize| doc[l].path.iter().enumerate().flat_map(move |(c, k)| (0..k.nodes.len()).map(move |n| (l, c, n)));
        self.sel.iter().filter(|l| !doc[**l].locked).flat_map(|l| one(*l)).collect()
    }

    fn line_at(&self, doc: &[Layer], p: Pt, slack: f32) -> Option<(usize, (usize, usize, f32, f32))> {
        let near = |l: usize| doc[l].nearest(p).filter(|n| n.3 <= slack.max(doc[l].width / 2.0)).map(|n| (l, n));
        self.sel.iter().filter(|l| !doc[**l].locked).filter_map(|l| near(*l)).min_by(|a, b| a.1 .3.total_cmp(&b.1 .3))
    }

    fn double_click(&mut self, doc: &mut Vec<Layer>, at: Pos2, ppp: f32) {
        let p = self.to_art(ppp, at);
        let slack = 6.0 * ppp / self.zoom;
        match self.tool {
            Tool::Select => {
                if let Some((i, _)) = self.top_hit(doc, p, slack) {
                    self.sel = vec![i];
                    self.tool = Tool::Points;
                }
            }
            Tool::Pen => {
                // The second click already added a point on the same spot.
                if self.pen.nodes.len() > 2 {
                    self.pen.nodes.pop();
                }
                self.finish_pen(doc);
            }
            Tool::Points => {
                if let Some((l, c, n)) = self.node_at(doc, at, ppp) {
                    let k = &mut doc[l].path[c];
                    if k.nodes[n].is_corner() { k.smooth_node(n) } else { k.nodes[n] = Node::at(k.nodes[n].p) }
                } else if let Some((l, (c, k, t, _))) = self.line_at(doc, p, slack) {
                    let n = doc[l].path[c].insert(k, t);
                    self.nodes = vec![(l, c, n)];
                }
            }
            _ => {}
        }
    }

    fn pixel_layer(&self, doc: &[Layer]) -> Option<usize> {
        // Keep adding to the same shape while the color stays the same.
        (0..doc.len()).rev().find(|i| is_pixel_art(&doc[*i]) && !doc[*i].locked && !doc[*i].hidden && doc[*i].color == self.brush.color && doc[*i].copies().len() == self.brush.copies().len())
    }

    fn paint_pixel(&mut self, doc: &mut Vec<Layer>, cell: (i32, i32), add: bool) {
        if !add {
            for l in doc.iter_mut().filter(|l| is_pixel_art(l) && !l.locked) {
                remove_pixel(l, cell);
            }
            doc.retain(|l| !l.path.is_empty());
            self.sel.clear();
            return;
        }
        let (x, y) = (cell.0 as f32, cell.1 as f32);
        let square = Contour::rect(pt(x, y), pt(x + 1.0, y + 1.0));
        match self.pixel_layer(doc) {
            Some(i) if has_pixel(&doc[i], cell) => {}
            Some(i) => doc[i].path.push(square),
            None => {
                let l = Layer { style: Style::Fill, crisp: true, whole: true, gradient: Gradient::None, radius: 0.0, ..self.brush.with_path("Pixels", vec![square]) };
                self.add(doc, l);
            }
        }
        self.sel.clear();
    }

    /// The shape for dragging from `a` to `b` with a drawing tool.
    fn shape(&self, a: Pt, b: Pt, mods: egui::Modifiers) -> Option<(&'static str, Contour)> {
        if a.distance(b) < 0.2 {
            return None;
        }
        Some(match self.tool {
            Tool::Line => {
                let b = if mods.shift { steady(a, b) } else { b };
                ("Line", Contour::line(if mods.alt { a + a - b } else { a }, b))
            }
            Tool::Rect | Tool::Ellipse => {
                let mut d = b - a;
                if mods.shift {
                    let m = d.x.abs().max(d.y.abs());
                    d = pt(m.copysign(d.x), m.copysign(d.y));
                }
                if d.x.abs() < 0.1 || d.y.abs() < 0.1 {
                    return None;
                }
                let (p, q) = if mods.alt { (a - d, a + d) } else { (a, a + d) };
                if self.tool == Tool::Rect {
                    ("Rectangle", Contour::rect(p, q))
                } else {
                    ("Circle", Contour::ellipse(art::lerp(p, q, 0.5), (q.x - p.x).abs() / 2.0, (q.y - p.y).abs() / 2.0))
                }
            }
            tool => {
                let b = if mods.shift { steady(a, b) } else { b };
                let (r, deg) = (a.distance(b), angle(b - a));
                let mut c = match tool {
                    Tool::Polygon => Contour::polygon(a, r, self.sides),
                    Tool::Star => Contour::star(a, r, self.inner, self.points),
                    _ => Contour::arc(a, r, deg - self.sweep / 2.0, self.sweep),
                };
                if tool != Tool::Arc {
                    c.transform(turn_at(deg + 90.0, a));
                }
                (if tool == Tool::Polygon { "Polygon" } else if tool == Tool::Star { "Star" } else { "Arc" }, c)
            }
        })
    }

    fn eraser_layer(&self) -> Layer {
        Layer {
            erase: true,
            width: self.eraser,
            cap: Cap::Round,
            join: Join::Round,
            style: Style::Line,
            dash: 0.0,
            opacity: 1.0,
            repeat: self.brush.repeat,
            mirror_x: self.brush.mirror_x,
            mirror_y: self.brush.mirror_y,
            ..Layer::default()
        }
    }

    fn freehand_layer(&self, pts: &[Pt], held: &Held, shift: bool) -> Layer {
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let (look, name) = if self.tool == Tool::Eraser { (self.eraser_layer(), "Eraser") } else { (self.brush.clone(), "Drawing") };
        let c = match held {
            _ if shift => Contour::line(a, steady(a, b)),
            Held::Line => {
                // Almost level or upright lines become exactly that.
                let level = steady(a, b);
                let close = level.distance(b) < b.distance(a) * 0.05;
                Contour::line(a, if close { level } else { b })
            }
            Held::Loop { shape, size } => {
                let mut s = shape.clone();
                let mid = Bounds::of(s.nodes.iter().map(|n| n.p)).center();
                let k = (b.distance(mid) / size.max(0.5)).clamp(0.1, 10.0);
                s.transform(scale_at(k, k, mid));
                s
            }
            Held::No => art::from_freehand(pts, (2.0 / self.zoom).clamp(0.05, 0.6)),
        };
        if c.nodes.len() < 2 || Bounds::of(c.flatten().into_iter()).w() + Bounds::of(c.flatten().into_iter()).h() < 0.2 {
            // A click without moving leaves a dot.
            let r = look.width / 2.0;
            return Layer { style: Style::Fill, ..look.with_path(if look.erase { name } else { "Dot" }, vec![Contour::ellipse(a, r, r)]) };
        }
        look.with_path(name, vec![c])
    }

    /// How far to move the selection, snapped to the grid, the middle and the
    /// edges of other shapes.
    fn snap_move(&mut self, d: Pt, orig: &[(usize, Layer)], doc: &[Layer], ppp: f32) -> Pt {
        let b = orig.iter().map(|(_, l)| l.bounds()).fold(Bounds::EMPTY, Bounds::union);
        let near = 5.0 * ppp / self.zoom;
        let others: Vec<Bounds> = doc.iter().enumerate().filter(|(i, l)| !l.hidden && !orig.iter().any(|o| o.0 == *i || (self.together && l.link != 0 && o.1.link == l.link))).map(|(_, l)| l.bounds()).collect();
        let step = self.step;
        let axis = |d: f32, lo: f32, hi: f32, lines: Vec<f32>| {
            let mid = (lo + hi) / 2.0;
            let best = std::iter::once((mid, 0.0))
                .chain(lines.iter().flat_map(|t| [(lo, *t), (mid, *t), (hi, *t)]))
                .map(|(from, to)| (to - from, to))
                .filter(|(m, _)| (m - d).abs() < near)
                .min_by(|x, y| (x.0 - d).abs().total_cmp(&(y.0 - d).abs()));
            match best {
                Some((m, to)) => (m, Some(to)),
                None => ((d / step).round() * step, None),
            }
        };
        let (x, gx) = axis(d.x, b.x0, b.x1, others.iter().flat_map(|o| [o.x0, o.center().x, o.x1]).collect());
        let (y, gy) = axis(d.y, b.y0, b.y1, others.iter().flat_map(|o| [o.y0, o.center().y, o.y1]).collect());
        self.guides = (gx, gy);
        pt(x, y)
    }

    fn drag_to(&mut self, doc: &mut Vec<Layer>, at: Pos2, moved: egui::Vec2, ppp: f32, mods: egui::Modifiers, time: f64) {
        let p = self.to_art(ppp, at);
        let snap = self.snapped(p, mods.ctrl);
        self.guides = (None, None);
        let mut drag = std::mem::take(&mut self.drag);
        match &mut drag {
            Drag::None | Drag::Marquee { .. } => {}
            Drag::Pan => {
                self.pan += moved;
                self.fit = false;
            }
            Drag::Move { from, orig, grabbed, unplace } => {
                let mut d = p - *from;
                if mods.shift {
                    d = if d.x.abs() > d.y.abs() { pt(d.x, 0.0) } else { pt(0.0, d.y) };
                }
                if d.length() * self.unit(ppp) > 2.0 || doc.iter().zip(0..).any(|(l, i)| orig.iter().any(|o| o.0 == i && o.1 != *l)) {
                    let mut g = d;
                    unplace.map_point(&mut g);
                    if self.snap && !mods.ctrl {
                        g = self.snap_move(g, orig, doc, ppp);
                        if mods.shift && d.x == 0.0 {
                            g.x = 0.0;
                        } else if mods.shift {
                            g.y = 0.0;
                        }
                    }
                    // Shapes that move along go the way the mouse goes.
                    let mut world = g;
                    if let Some(tf) = unplace.invert() {
                        tf.map_point(&mut world);
                    }
                    for (i, l) in orig.iter() {
                        let m = if i == grabbed { g } else { world };
                        doc[*i] = l.clone();
                        doc[*i].transform(Transform::from_translate(m.x, m.y));
                    }
                }
            }
            Drag::Scale { handle, bounds, orig } => {
                let (hx, hy) = (handle.0 as f32, handle.1 as f32);
                let c = bounds.center();
                let (hw, hh) = (bounds.w() / 2.0, bounds.h() / 2.0);
                // Alt keeps the middle in place, otherwise the other side.
                let fixed = if mods.alt { c } else { pt(c.x - hx * hw, c.y - hy * hh) };
                let grip = pt(c.x + hx * hw, c.y + hy * hh);
                let k = |h: f32, to: f32, from: f32, fixed: f32| if h == 0.0 || (from - fixed).abs() < 0.01 { 1.0 } else { (to - fixed) / (from - fixed) };
                let (mut sx, mut sy) = (k(hx, snap.x, grip.x, fixed.x), k(hy, snap.y, grip.y, fixed.y));
                if mods.shift {
                    let m = if hx == 0.0 { sy } else if hy == 0.0 || sx.abs() > sy.abs() { sx } else { sy };
                    (sx, sy) = (m, m);
                }
                let safe = |v: f32| if v.abs() < 0.01 { 0.01 } else { v };
                for (i, l) in orig.iter() {
                    doc[*i] = l.clone();
                    doc[*i].transform(scale_at(safe(sx), safe(sy), fixed));
                }
            }
            Drag::Rotate { center, from, orig } => {
                let mut deg = angle(p - *center) - *from;
                if mods.shift {
                    deg = (deg / 15.0).round() * 15.0;
                } else if self.snap && !mods.ctrl {
                    deg = deg.round();
                }
                for (i, l) in orig.iter() {
                    doc[*i] = l.clone();
                    doc[*i].transform(turn_at(deg, *center));
                }
            }
            Drag::Draw { from } => self.draft = self.shape(*from, snap, mods).map(|(name, c)| self.brush.with_path(name, vec![c])),
            Drag::Freehand { pts, rest, since, held } => {
                if pts.last().map(|l| l.distance(p) * self.unit(ppp) > 0.8).unwrap_or(true) && pts.len() < 8000 {
                    pts.push(p);
                }
                if rest.distance(p) * self.unit(ppp) > 4.0 {
                    *rest = p;
                    *since = time;
                } else if matches!(held, Held::No) && pts.len() > 4 && time - *since > HOLD_SECONDS {
                    let c = art::perfect_shape(pts);
                    *held = if c.closed {
                        let mid = Bounds::of(c.nodes.iter().map(|n| n.p)).center();
                        Held::Loop { size: p.distance(mid), shape: c }
                    } else {
                        Held::Line
                    };
                }
                self.draft = Some(self.freehand_layer(pts, held, mods.shift));
            }
            Drag::PenHandle => {
                let unit = self.unit(ppp);
                if let Some(n) = self.pen.nodes.last_mut() {
                    let mut h = p - n.p;
                    if mods.shift {
                        h = steady(pt(0.0, 0.0), h);
                    }
                    if h.length() * unit > 4.0 {
                        n.o = h;
                        n.i = pt(-h.x, -h.y);
                    }
                }
            }
            Drag::Nodes { from, orig } => {
                let target = if mods.shift { steady(*from, snap) } else { snap };
                let d = target - *from;
                if d.length() > 1e-4 || orig.iter().any(|(i, l)| doc[*i] != *l) {
                    for (i, l) in orig.iter() {
                        doc[*i] = l.clone();
                    }
                    // Only once the mouse really moved, so a click never shifts a point.
                    if self.to_screen(ppp, *from).distance(at) > 3.0 {
                        for (l, c, n) in &self.nodes {
                            let node = &mut doc[*l].path[*c].nodes[*n];
                            node.p = node.p + d;
                        }
                    }
                }
            }
            Drag::Handle { node: (l, c, n), out } => {
                let node = &mut doc[*l].path[*c].nodes[*n];
                let h = if mods.shift { steady(node.p, p) } else { p } - node.p;
                let (mine, other) = if *out { (&mut node.o, &mut node.i) } else { (&mut node.i, &mut node.o) };
                // Both handles stay in line for a smooth curve; Alt breaks them.
                let len = other.length();
                if !mods.alt && len > 1e-3 && h.length() > 1e-3 {
                    *other = pt(-h.x / h.length() * len, -h.y / h.length() * len);
                }
                *mine = h;
            }
            Drag::Bend { at: (l, c, k), t, from, orig } => {
                let d = p - *from;
                if d.length() * self.unit(ppp) > 3.0 {
                    doc[*l] = orig.clone();
                    let k_ref = &mut doc[*l].path[*c];
                    k_ref.pull(*k, *t, d);
                    // Close to straight snaps back to a straight line.
                    let (s, _) = k_ref.segment(*k);
                    let flat = art::seg_distance(k_ref.point_on(*k, *t), s[0], s[3]).0 * self.unit(ppp) < 3.0;
                    if flat && !mods.ctrl {
                        let n = k_ref.nodes.len();
                        k_ref.nodes[*k].o = pt(0.0, 0.0);
                        k_ref.nodes[(*k + 1) % n].i = pt(0.0, 0.0);
                    }
                }
            }
            Drag::Pixels { add, last } => {
                let cell = (p.x.floor() as i32, p.y.floor() as i32);
                // Fill the gap when the mouse moves fast.
                let steps = (cell.0 - last.0).abs().max((cell.1 - last.1).abs());
                for s in 1..=steps.min(500) {
                    let f = s as f32 / steps as f32;
                    let at = |a: i32, b: i32| (a as f32 + (b - a) as f32 * f).round() as i32;
                    self.paint_pixel(doc, (at(last.0, cell.0), at(last.1, cell.1)), *add);
                }
                *last = cell;
            }
        }
        self.drag = drag;
    }

    fn release(&mut self, doc: &mut Vec<Layer>, at: Pos2, ppp: f32, mods: egui::Modifiers) {
        self.guides = (None, None);
        match std::mem::take(&mut self.drag) {
            Drag::Marquee { from } => {
                let b = Bounds::of([from, self.to_art(ppp, at)].into_iter());
                if self.tool == Tool::Points && !self.sel.is_empty() {
                    let inside = |p: Pt| p.x >= b.x0 && p.x <= b.x1 && p.y >= b.y0 && p.y <= b.y1;
                    self.nodes = self.all_nodes(doc).into_iter().filter(|(l, c, n)| inside(doc[*l].path[*c].nodes[*n].p)).collect();
                    if b.w() + b.h() < 0.5 {
                        self.sel.clear();
                    }
                } else if b.w() + b.h() > 0.5 {
                    for (i, l) in doc.iter().enumerate() {
                        if !l.hidden && !l.locked && l.bounds().touches(&b) && !self.sel.contains(&i) {
                            self.sel.push(i);
                        }
                    }
                }
            }
            Drag::Draw { .. } => {
                if let Some(l) = self.draft.take() {
                    self.add(doc, l);
                }
            }
            Drag::Freehand { pts, held, .. } => {
                self.draft = None;
                let l = self.freehand_layer(&pts, &held, mods.shift);
                self.add(doc, l);
            }
            _ => {}
        }
    }

    fn keys(&mut self, ctx: &egui::Context, doc: &mut Vec<Layer>) {
        use egui::{Event, Key};
        if ctx.wants_keyboard_input() || ctx.memory(|m| m.any_popup_open()) {
            return;
        }
        let (events, mods) = ctx.input(|i| (i.events.clone(), i.modifiers));
        for e in events {
            match e {
                Event::Copy => self.run(Cmd::Copy, doc, ctx),
                Event::Cut => self.run(Cmd::Cut, doc, ctx),
                Event::Paste(text) => {
                    let v = art::paste_text(&text).or_else(|| config::import_any(&text).map(|p| p.drawing()));
                    if let Some(v) = v {
                        self.insert(doc, v, true);
                    }
                }
                Event::Key { key, pressed: true, .. } if mods.command => match key {
                    Key::A => self.run(Cmd::SelectAll, doc, ctx),
                    Key::D => self.run(Cmd::Duplicate, doc, ctx),
                    Key::M => self.run(Cmd::Matching, doc, ctx),
                    Key::G => self.run(if mods.shift { Cmd::Split } else { Cmd::Merge }, doc, ctx),
                    Key::Num0 => self.fit = true,
                    _ => {}
                },
                Event::Key { key, pressed: true, .. } => match key {
                    Key::Delete | Key::Backspace => {
                        if self.pen.nodes.is_empty() {
                            self.run(Cmd::Delete, doc, ctx);
                        } else {
                            self.pen.nodes.pop();
                        }
                    }
                    Key::Escape => {
                        // One step back: the drawing, the points, the shape, the tool.
                        if !matches!(self.drag, Drag::None) || !self.pen.nodes.is_empty() {
                            self.drag = Drag::None;
                            self.draft = None;
                            self.finish_pen(doc);
                        } else if !self.nodes.is_empty() {
                            self.nodes.clear();
                        } else if !self.sel.is_empty() {
                            self.sel.clear();
                        } else {
                            self.set_tool(Tool::Select, doc);
                        }
                    }
                    Key::Enter => self.finish_pen(doc),
                    Key::CloseBracket => self.run(if mods.shift { Cmd::Front } else { Cmd::Forward }, doc, ctx),
                    Key::OpenBracket => self.run(if mods.shift { Cmd::Back } else { Cmd::Backward }, doc, ctx),
                    Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                        let k = if mods.shift { 5.0 } else if mods.alt { 0.25 } else { 1.0 };
                        let (x, y) = match key {
                            Key::ArrowLeft => (-k, 0.0),
                            Key::ArrowRight => (k, 0.0),
                            Key::ArrowUp => (0.0, -k),
                            _ => (0.0, k),
                        };
                        if self.nodes.is_empty() {
                            for i in self.sel.iter().filter(|i| !doc[**i].locked).copied().collect::<Vec<_>>() {
                                doc[i].transform(Transform::from_translate(x, y));
                            }
                        } else {
                            for (l, c, n) in &self.nodes {
                                let node = &mut doc[*l].path[*c].nodes[*n];
                                node.p = node.p + pt(x, y);
                            }
                        }
                    }
                    _ if !mods.any() => {
                        if let Some(t) = TOOLS.iter().find(|t| t.2 == key) {
                            self.set_tool(t.0, doc);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }

    /// Forget selected things that no longer exist, for example after undo.
    fn check_selection(&mut self, doc: &[Layer]) {
        self.sel.retain(|i| *i < doc.len());
        let sel = &self.sel;
        self.nodes.retain(|(l, c, n)| sel.contains(l) && doc.get(*l).and_then(|l| l.path.get(*c)).map(|c| *n < c.nodes.len()).unwrap_or(false));
    }

    fn show_canvas(&mut self, ui: &mut Ui, doc: &mut Vec<Layer>, p: &Profile, cfg: &Config) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.canvas = rect;
        if self.fit && matches!(self.drag, Drag::None) {
            let room = rect.width().min(rect.height()) * ppp * 0.42;
            let reach = render::reach(&Profile { custom: true, layers: doc.clone(), ..p.clone() }).max(12.0);
            self.zoom = ZOOMS.iter().copied().rev().find(|z| z * reach <= room).unwrap_or(1.0).min(24.0);
            self.pan = vec2(0.0, 0.0);
        }
        // The middle sits on a whole screen pixel, so straight lines are sharp.
        let o = rect.center() + self.pan;
        self.origin = pos2((o.x * ppp).round() / ppp, (o.y * ppp).round() / ppp);

        // --- input
        let (pointer, pressed, down, released, double, middle, space, scroll, moved, mods, time) = ctx.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed() || i.pointer.button_pressed(egui::PointerButton::Middle),
                i.pointer.primary_down() || i.pointer.middle_down(),
                i.pointer.any_released(),
                i.pointer.button_double_clicked(egui::PointerButton::Primary),
                i.pointer.middle_down(),
                i.key_down(egui::Key::Space),
                i.raw_scroll_delta.y,
                i.pointer.delta(),
                i.modifiers,
                i.time,
            )
        });
        let over = resp.contains_pointer();
        self.cursor = pointer.filter(|_| over).map(|q| self.to_art(ppp, q));
        if let Some(at) = pointer {
            if over && scroll != 0.0 {
                self.zoom_by(if scroll > 0.0 { 1 } else { -1 }, at, ppp);
            }
            if over && pressed && matches!(self.drag, Drag::None) {
                if middle || space {
                    self.drag = Drag::Pan;
                } else {
                    self.press(doc, at, ppp, mods, time);
                }
            } else if down && !matches!(self.drag, Drag::None) {
                self.drag_to(doc, at, moved, ppp, mods, time);
                if matches!(self.drag, Drag::Freehand { .. }) {
                    // Holding still has to be noticed without mouse events.
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
            }
            if released && !matches!(self.drag, Drag::None) {
                self.release(doc, at, ppp, mods);
            }
            if over && double {
                self.double_click(doc, at, ppp);
            }
        }
        self.check_selection(doc);
        if self.tool == Tool::Pen && !self.pen.nodes.is_empty() {
            // Show the next piece as a preview up to the mouse.
            let mut c = self.pen.clone();
            if let (Some(q), Drag::None) = (self.cursor, &self.drag) {
                c.nodes.push(Node::at(self.snapped(q, mods.ctrl)));
            }
            self.draft = (c.nodes.len() > 1).then(|| self.brush.with_path("Curve", vec![c]));
        }
        if over {
            ctx.set_cursor_icon(match self.tool {
                _ if matches!(self.drag, Drag::Pan) => egui::CursorIcon::Grabbing,
                _ if space => egui::CursorIcon::Grab,
                Tool::Hand => egui::CursorIcon::Grab,
                Tool::Select | Tool::Points => egui::CursorIcon::Default,
                _ => egui::CursorIcon::Crosshair,
            });
        }

        // --- picture
        let painter = ui.painter_at(rect);
        if cfg.preview_split {
            let (l, r) = rect.split_left_right_at_x(self.origin.x.clamp(rect.left(), rect.right()));
            painter.rect_filled(l, 0.0, SPLIT_LIGHT);
            painter.rect_filled(r, 0.0, SPLIT_DARK);
        } else {
            let [r, g, b] = cfg.preview_colors[cfg.preview_color];
            painter.rect_filled(rect, 0.0, Color32::from_rgb(r, g, b));
        }
        let mut shown = Profile { custom: true, layers: doc.clone(), name: String::new(), games: Vec::new(), ..p.clone() };
        shown.layers.extend(self.draft.clone());
        self.draw_picture(&painter, &ctx, &shown, rect, ppp);
        self.draw_grid(&painter, rect, ppp);
        self.draw_overlay(&painter, doc, pointer.filter(|_| over), ppp);
    }

    fn draw_picture(&mut self, painter: &egui::Painter, ctx: &egui::Context, shown: &Profile, rect: Rect, ppp: f32) {
        let z = self.zoom;
        let (w, h) = ((rect.width() * ppp).ceil(), (rect.height() * ppp).ceil());
        let c = (self.origin - rect.min) * ppp;
        let key = format!("{shown:?}|{w}|{h}|{c:?}|{z}|{}", self.pixels);
        // In pixel view the real crosshair is drawn and then blown up.
        let (cw, ch) = ((w / z / 2.0).ceil() + self.pan.x.abs() * ppp / z + 1.0, (h / z / 2.0).ceil() + self.pan.y.abs() * ppp / z + 1.0);
        let (cw, ch) = (cw.ceil().min(art::LIMIT), ch.ceil().min(art::LIMIT));
        if key != self.view_key || self.view.is_none() {
            let f = if self.pixels {
                render::render_view(shown, cw as u32 * 2, ch as u32 * 2, 1.0, cw, ch)
            } else {
                render::render_view(shown, w as u32, h as u32, z, c.x.round(), c.y.round())
            };
            let img = frame_image(&f);
            match &mut self.view {
                Some(t) => t.set(img, egui::TextureOptions::NEAREST),
                None => self.view = Some(ctx.load_texture("editor", img, egui::TextureOptions::NEAREST)),
            }
            self.view_key = key;
        }
        if let Some(t) = &self.view {
            let area = if self.pixels {
                Rect::from_center_size(self.origin, vec2(cw, ch) * 2.0 * z / ppp)
            } else {
                Rect::from_min_size(rect.min, vec2(w, h) / ppp)
            };
            painter.image(t.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
    }

    fn draw_grid(&self, painter: &egui::Painter, rect: Rect, ppp: f32) {
        if !self.grid {
            return;
        }
        let unit = self.unit(ppp);
        let line = |v: f32, vertical: bool, s: Stroke| {
            if vertical {
                painter.vline(self.origin.x + v * unit, rect.y_range(), s);
            } else {
                painter.hline(rect.x_range(), self.origin.y + v * unit, s);
            }
        };
        // Gray lines stay visible on light and dark backgrounds.
        let fade = (unit * 2.2).clamp(12.0, 40.0) as u8;
        let faint = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 128, 128, fade));
        let clear = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 70));
        for vertical in [true, false] {
            let (lo, hi, o) = if vertical { (rect.left(), rect.right(), self.origin.x) } else { (rect.top(), rect.bottom(), self.origin.y) };
            let every = if unit >= 7.0 { 1 } else { 10 };
            for k in ((lo - o) / unit).ceil() as i32..=((hi - o) / unit).floor() as i32 {
                if k % every == 0 {
                    line(k as f32, vertical, if k % 10 == 0 { clear } else { faint });
                }
            }
            line(0.0, vertical, Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.45)));
        }
    }

    fn draw_overlay(&self, painter: &egui::Painter, doc: &[Layer], mouse: Option<Pos2>, ppp: f32) {
        let s = |p: Pt| self.to_screen(ppp, p);
        let thin = Stroke::new(1.0_f32, ACCENT);
        let knob = |at: Pos2, round: bool, on: bool| {
            let (fill, edge) = if on { (ACCENT, Color32::WHITE) } else { (Color32::WHITE, Color32::from_rgb(16, 120, 84)) };
            if round {
                painter.circle(at, 4.5, fill, Stroke::new(1.5_f32, edge));
            } else {
                painter.rect(Rect::from_center_size(at, vec2(8.0, 8.0)), 1.5, fill, Stroke::new(1.5_f32, edge));
            }
        };
        let quiet = matches!(self.drag, Drag::Draw { .. } | Drag::Freehand { .. });
        // Fainter: the parts that change along, and what a click would select.
        let mut also = if self.together { self.matching(doc) } else { Vec::new() };
        if let (Some(at), Drag::None, Tool::Select) = (mouse, &self.drag, self.tool) {
            also.extend(self.top_hit(doc, self.to_art(ppp, at), 6.0 * ppp / self.zoom).map(|h| h.0));
        }
        also.retain(|i| !self.sel.contains(i));
        for i in self.sel.iter().chain(&also).filter(|_| !quiet) {
            let thin = if also.contains(i) { Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.55)) } else { thin };
            for c in &doc[*i].path {
                let mut v: Vec<Pos2> = c.flatten().into_iter().map(s).collect();
                if c.closed && !v.is_empty() {
                    v.push(v[0]);
                }
                painter.add(egui::Shape::line(v, thin));
            }
        }
        if self.tool == Tool::Points {
            for (l, c, n) in self.all_nodes(doc) {
                let node = doc[l].path[c].nodes[n];
                let on = self.nodes.contains(&(l, c, n));
                if on {
                    for h in [node.i, node.o].into_iter().filter(|h| h.length() > 1e-3) {
                        painter.line_segment([s(node.p), s(node.p + h)], thin);
                        knob(s(node.p + h), true, false);
                    }
                }
                knob(s(node.p), !node.is_corner(), on);
            }
            // Show where a click would grab a line.
            if let (Some(at), Drag::None) = (mouse, &self.drag) {
                if self.node_at(doc, at, ppp).is_none() {
                    if let Some((l, (c, k, t, _))) = self.line_at(doc, self.to_art(ppp, at), 6.0 * ppp / self.zoom) {
                        painter.circle_stroke(s(doc[l].path[c].point_on(k, t)), 5.0, Stroke::new(2.0_f32, ACCENT));
                    }
                }
            }
        } else if self.tool == Tool::Select && !self.sel.is_empty() {
            if let Some(i) = self.lone_line(doc) {
                let c = &doc[i].path[0];
                knob(s(c.point_on(0, 0.5)), true, true);
                c.nodes.iter().for_each(|n| knob(s(n.p), false, false));
            } else {
                let b = self.bounds(doc);
                painter.rect_stroke(Rect::from_min_max(s(pt(b.x0, b.y0)), s(pt(b.x1, b.y1))), 0.0, Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.7)));
                let top = self.rotate_knob(&b, ppp);
                painter.line_segment([top, top + vec2(0.0, 26.0)], thin);
                knob(top, true, false);
                Self::scale_handles(&b).into_iter().for_each(|(_, q)| knob(s(q), false, false));
            }
        }
        for (k, n) in self.pen.nodes.iter().enumerate() {
            if k + 1 == self.pen.nodes.len() && n.o.length() > 1e-3 {
                painter.line_segment([s(n.p + n.i), s(n.p + n.o)], thin);
                knob(s(n.p + n.o), true, false);
            }
            knob(s(n.p), false, k == 0);
        }
        let guide = Stroke::new(1.0_f32, Color32::from_rgb(255, 80, 160));
        if let Some(x) = self.guides.0 {
            painter.vline(s(pt(x, 0.0)).x, self.canvas.y_range(), guide);
        }
        if let Some(y) = self.guides.1 {
            painter.hline(self.canvas.x_range(), s(pt(0.0, y)).y, guide);
        }
        if let (Drag::Marquee { from }, Some(at)) = (&self.drag, mouse) {
            let r = Rect::from_two_pos(s(*from), at);
            painter.rect(r, 0.0, ACCENT.gamma_multiply(0.12), thin);
        }
        if let (Tool::Eraser, Some(at)) = (self.tool, mouse) {
            painter.circle_stroke(at, self.eraser / 2.0 * self.unit(ppp), Stroke::new(1.0_f32, WARN));
        }
        if let (Tool::Pixel, Some(at)) = (self.tool, mouse) {
            let p = self.to_art(ppp, at);
            let a = pt(p.x.floor(), p.y.floor());
            painter.rect_stroke(Rect::from_min_max(s(a), s(pt(a.x + 1.0, a.y + 1.0))), 0.0, thin);
        }
        // Axes of the symmetry that new shapes get.
        if self.drawing() {
            let far = self.canvas.size().length();
            let axis = Stroke::new(1.0_f32, Color32::from_rgb(255, 80, 160).gamma_multiply(0.6));
            let mut dirs = Vec::new();
            if self.brush.repeat > 1 {
                dirs.extend((0..self.brush.repeat).map(|k| (360.0 * k as f32 / self.brush.repeat as f32 - 90.0 - 180.0 / self.brush.repeat as f32, false)));
            }
            if self.brush.mirror_x {
                dirs.push((90.0, true));
            }
            if self.brush.mirror_y {
                dirs.push((0.0, true));
            }
            for (deg, both) in dirs {
                let d = art::polar(far, deg);
                let d = vec2(d.x, d.y);
                let from = if both { self.origin - d } else { self.origin };
                painter.extend(egui::Shape::dashed_line(&[from, self.origin + d], axis, 5.0, 5.0));
            }
        }
    }
}

/// The shape with its symmetric copies turned into real ones.
fn placed(l: &Layer) -> Vec<Contour> {
    let mut v = Vec::new();
    for copy in l.copies() {
        for c in &l.path {
            let mut c = c.clone();
            c.transform(copy.tf);
            v.push(c);
        }
    }
    v
}

// --------------------------------------------------------------------- pixels

fn rect_of(c: &Contour) -> Option<Bounds> {
    let whole = |v: f32| (v - v.round()).abs() < 1e-3;
    let b = Bounds::of(c.nodes.iter().map(|n| n.p));
    let boxy = c.closed && c.nodes.len() == 4 && c.nodes.iter().all(|n| n.is_corner() && whole(n.p.x) && whole(n.p.y) && (n.p.x == b.x0 || n.p.x == b.x1) && (n.p.y == b.y0 || n.p.y == b.y1));
    boxy.then_some(b)
}

fn is_pixel_art(l: &Layer) -> bool {
    l.crisp && l.style == Style::Fill && !l.erase && l.path.iter().all(|c| rect_of(c).is_some())
}

fn has_pixel(l: &Layer, (x, y): (i32, i32)) -> bool {
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    l.path.iter().filter_map(rect_of).any(|b| x > b.x0 && x < b.x1 && y > b.y0 && y < b.y1)
}

/// Cuts one pixel out of a pixel drawing, splitting the block it is in.
fn remove_pixel(l: &mut Layer, (x, y): (i32, i32)) {
    if !has_pixel(l, (x, y)) {
        return;
    }
    let (px, py) = (x as f32, y as f32);
    let mut out = Vec::new();
    for c in std::mem::take(&mut l.path) {
        match rect_of(&c) {
            Some(b) if px >= b.x0 && px < b.x1 && py >= b.y0 && py < b.y1 => {
                for (x0, y0, x1, y1) in [(b.x0, b.y0, b.x1, py), (b.x0, py + 1.0, b.x1, b.y1), (b.x0, py, px, py + 1.0), (px + 1.0, py, b.x1, py + 1.0)] {
                    if x1 - x0 > 0.5 && y1 - y0 > 0.5 {
                        out.push(Contour::rect(pt(x0, y0), pt(x1, y1)));
                    }
                }
            }
            _ => out.push(c),
        }
    }
    l.path = out;
}

// ---------------------------------------------------------------- the page

impl App {
    pub(super) fn open_editor(&mut self) {
        self.page = Page::Editor;
        self.ed_back = Page::Crosshair;
        self.ed.profile = None;
    }

    pub(super) fn editor_page(&mut self, ctx: &egui::Context, changed: &mut bool) {
        let mut ed = std::mem::take(&mut self.ed);
        if ed.profile != Some(self.sel) {
            ed.begin(self.sel);
        }
        // Every part can be picked on its own. That is only written down once
        // something really changes.
        let before = parts::separate(&self.cfg.profiles[self.sel].drawing()).0;
        (ed.together, ed.alone) = (self.cfg.change_together, false);
        let mut doc = before.clone();
        ed.check_selection(&doc);
        if self.modal == Modal::None && self.rec.is_none() {
            ed.keys(ctx, &mut doc);
        }
        let mut leave = false;

        egui::TopBottomPanel::top("ed_top").exact_height(52.0).frame(side_frame(12.0, 0.0)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| leave = self.editor_bar(ui, &mut ed, &mut doc, changed));
        });
        egui::TopBottomPanel::bottom("ed_help").exact_height(30.0).frame(side_frame(14.0, 0.0)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pos = ed.cursor.map(|p| format!("{:.1}, {:.1}", p.x, p.y)).unwrap_or_default();
                    ui.label(RichText::new(format!("{pos}    {}x", ed.zoom)).size(12.0).color(MUTED));
                    let help = TOOLS.iter().find(|t| t.0 == ed.tool).map(|t| t.3).unwrap_or("");
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(help).size(12.5).color(SOFT_TEXT)).truncate()));
                });
            });
        });
        egui::SidePanel::left("ed_tools").exact_width(54.0).resizable(false).frame(side_frame(8.0, 8.0)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                for (t, name, key, _) in TOOLS {
                    if tool_button(ui, t, ed.tool == t).on_hover_text(format!("{name}  ({})", key.name())).clicked() {
                        ed.set_tool(t, &mut doc);
                    }
                    if matches!(t, Tool::Points | Tool::Pen | Tool::Arc | Tool::Eraser) {
                        ui.add(egui::Separator::default().spacing(7.0));
                    }
                }
            });
        });
        egui::SidePanel::right("ed_props").exact_width(PANEL).resizable(false).frame(side_frame(12.0, 10.0)).show(ctx, |ui| {
            self.layer_list(ui, &mut ed, &mut doc, changed);
            egui::CentralPanel::default().frame(egui::Frame::none()).show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    for (v, label) in [(Panel::Shape, "Shape"), (Panel::Whole, "Whole crosshair")] {
                        let on = ed.panel == v;
                        let b = egui::Button::new(RichText::new(label).font(bold(13.5)).color(if on { TEXT } else { MUTED }))
                            .fill(if on { CARD_HI } else { Color32::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .min_size(vec2(0.0, 28.0));
                        if ui.add(b).clicked() {
                            ed.panel = v;
                        }
                    }
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical().id_salt(ed.panel == Panel::Shape).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(PANEL - 38.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    match ed.panel {
                        Panel::Shape => shape_panel(ui, &mut ed, &mut doc),
                        Panel::Whole => self.whole_panel(ui, &mut doc, changed),
                    }
                    ui.add_space(12.0);
                });
            });
        });
        let cfg_view = &self.cfg;
        let p = cfg_view.profiles[self.sel].clone();
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG)).show(ctx, |ui| ed.show_canvas(ui, &mut doc, &p, cfg_view));

        if leave {
            ed.finish_pen(&mut doc);
            ed.profile = None;
            self.page = self.ed_back;
        }
        if ed.together && !ed.alone {
            parts::follow(&before, &mut doc);
        }
        if matches!(ed.drag, Drag::None) {
            ed.take_apart(&mut doc);
        }
        if doc != before {
            let p = &mut self.cfg.profiles[self.sel];
            p.layers = doc;
            p.custom = true;
            *changed = true;
        }
        self.ed = ed;
    }

    /// The bar at the top. Returns true for "Done".
    fn editor_bar(&mut self, ui: &mut Ui, ed: &mut Editor, doc: &mut Vec<Layer>, changed: &mut bool) -> bool {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding = vec2(10.0, 4.0);
        let leave = primary(ui, "←  Done");
        let name = &mut self.cfg.profiles[self.sel].name;
        *changed |= ui.add(egui::TextEdit::singleline(name).font(bold(15.5)).frame(false).desired_width(130.0)).on_hover_text("Click to rename").changed();
        if icon_button(ui, "Undo", !self.undo.is_empty(), "Undo (Ctrl+Z)") {
            self.pending_history = Some(History::Undo);
        }
        if icon_button(ui, "Redo", !self.redo.is_empty(), "Redo (Ctrl+Y)") {
            self.pending_history = Some(History::Redo);
        }
        ui.menu_button("+ Shape", |ui| {
            ui.set_width(372.0);
            hint(ui, "Adds a ready-made figure in the middle.");
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    let look = Layer { repeat: 1, mirror_x: false, mirror_y: false, ..ed.brush.clone() };
                    for k in 0..library::FIGURES {
                        let (name, layers) = library::figure(k, 14.0, &look);
                        let (tex, size) = self.thumb(ui.ctx(), &Profile { custom: true, layers: layers.clone(), ..Profile::default() });
                        let (r, resp) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::click());
                        let painter = ui.painter();
                        painter.rect_filled(r, 8.0, if resp.hovered() { CARD_HI } else { INPUT });
                        draw_thumb(&painter.with_clip_rect(r), r, tex, size);
                        if resp.on_hover_text(name).clicked() {
                            ed.insert(doc, layers, false);
                            ui.close_menu();
                        }
                    }
                });
            });
        });
        ui.menu_button("Edit", |ui| {
            ui.set_min_width(230.0);
            let some = !ed.sel.is_empty();
            let mut item = |ui: &mut Ui, on: bool, text: &str, key: &str, cmd: Cmd| {
                if ui.add_enabled(on, egui::Button::new(text).shortcut_text(key)).clicked() {
                    let ctx = ui.ctx().clone();
                    ed.run(cmd, doc, &ctx);
                    ui.close_menu();
                }
            };
            item(ui, true, "Select all", "Ctrl+A", Cmd::SelectAll);
            item(ui, some, "Duplicate", "Ctrl+D", Cmd::Duplicate);
            item(ui, some, "Copy", "Ctrl+C", Cmd::Copy);
            item(ui, some, "Cut", "Ctrl+X", Cmd::Cut);
            item(ui, some, "Delete", "Del", Cmd::Delete);
            ui.separator();
            item(ui, some, "To the front", "Shift+]", Cmd::Front);
            item(ui, some, "Forward", "]", Cmd::Forward);
            item(ui, some, "Backward", "[", Cmd::Backward);
            item(ui, some, "To the back", "Shift+[", Cmd::Back);
            ui.separator();
            item(ui, some, "Merge into one shape", "Ctrl+G", Cmd::Merge);
            item(ui, some, "Split into separate shapes", "Ctrl+Shift+G", Cmd::Split);
            item(ui, some, "Select matching parts", "Ctrl+M", Cmd::Matching);
        });

        // Symmetry for new shapes.
        let b = &mut ed.brush;
        let label = match (b.repeat, b.mirror_x, b.mirror_y) {
            (1, false, false) => "Symmetry: off".to_string(),
            (1, true, false) => "Symmetry: left-right".into(),
            (1, false, true) => "Symmetry: up-down".into(),
            (1, true, true) => "Symmetry: both ways".into(),
            (n, ..) => format!("Symmetry: {n} around"),
        };
        ui.menu_button(label, |ui| {
            ui.set_min_width(210.0);
            hint(ui, "Everything you draw next is copied around the middle.");
            for (text, set) in [
                ("Off", (1, false, false)),
                ("Left and right", (1, true, false)),
                ("Up and down", (1, false, true)),
                ("Both ways", (1, true, true)),
                ("3 around", (3, false, false)),
                ("4 around", (4, false, false)),
                ("6 around", (6, false, false)),
                ("8 around", (8, false, false)),
            ] {
                if ui.selectable_label((b.repeat, b.mirror_x, b.mirror_y) == set, text).clicked() {
                    (b.repeat, b.mirror_x, b.mirror_y) = set;
                    ui.close_menu();
                }
            }
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.menu_button("Save as", |ui| {
                ui.set_min_width(230.0);
                if ui.button("Preset in the Explorer").on_hover_text("Find it back under Explorer, My presets").clicked() {
                    let p = Profile { custom: true, layers: doc.clone(), games: Vec::new(), ..self.cfg.profiles[self.sel].clone() };
                    self.save_preset(p);
                    ui.close_menu();
                }
                if ui.button("Share code").on_hover_text("Copies a code your friend can paste under + Add").clicked() {
                    let p = Profile { custom: true, layers: doc.clone(), ..self.cfg.profiles[self.sel].clone() };
                    ui.ctx().copy_text(config::export_code(&p));
                    self.toast("Share code copied");
                    ui.close_menu();
                }
                if ui.button("PNG picture...").on_hover_text("8 times bigger, with a see-through background").clicked() {
                    ui.close_menu();
                    let p = Profile { custom: true, layers: doc.clone(), ..self.cfg.profiles[self.sel].clone() };
                    let file = rfd::FileDialog::new().set_file_name(format!("{}.png", p.name)).add_filter("PNG image", &["png"]).save_file();
                    if let Some(f) = file {
                        match render::save_png(&p, 8.0, &f) {
                            Ok(()) => self.toast("Picture saved"),
                            Err(e) => self.toast(format!("Could not save the picture: {e}")),
                        }
                    }
                }
            });
            ui.menu_button("View", |ui| {
                ui.set_min_width(240.0);
                ui.checkbox(&mut ed.grid, "Grid");
                ui.checkbox(&mut ed.snap, "Snap to the grid (Ctrl: not now)");
                ui.horizontal(|ui| {
                    ui.label("Grid step");
                    for (v, t) in [(1.0, "1"), (0.5, "1/2"), (0.25, "1/4")] {
                        ui.selectable_value(&mut ed.step, v, t);
                    }
                });
                ui.checkbox(&mut ed.pixels, "Show real pixels").on_hover_text("Exactly the pixels you get in your game, only bigger");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for i in 0..self.cfg.preview_colors.len() {
                        let [r, g, b] = self.cfg.preview_colors[i];
                        if swatch(ui, Color32::from_rgb(r, g, b), !self.cfg.preview_split && self.cfg.preview_color == i, 24.0).clicked() {
                            self.cfg.preview_color = i;
                            self.cfg.preview_split = false;
                            *changed = true;
                        }
                    }
                    if split_swatch(ui, self.cfg.preview_split).clicked() {
                        self.cfg.preview_split = true;
                        *changed = true;
                    }
                });
            });
            if ui.selectable_label(ed.pixels, "Pixels").on_hover_text("Show exactly the pixels you get in your game").clicked() {
                ed.pixels = !ed.pixels;
            }
            let (ppp, c) = (ui.ctx().pixels_per_point(), ed.canvas.center());
            if ui.button("+").on_hover_text("Zoom in (scroll)").clicked() {
                ed.zoom_by(1, c, ppp);
            }
            if ui.button("Fit").on_hover_text("Show everything (Ctrl+0)").clicked() {
                ed.fit = true;
            }
            if ui.button("-").on_hover_text("Zoom out (scroll)").clicked() {
                ed.zoom_by(-1, c, ppp);
            }
        });
        leave
    }

    fn layer_list(&mut self, ui: &mut Ui, ed: &mut Editor, doc: &mut Vec<Layer>, changed: &mut bool) {
        egui::TopBottomPanel::bottom("ed_layers").exact_height(222.0).resizable(false).show_separator_line(false).frame(egui::Frame::none()).show_inside(ui, |ui| {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("PARTS  {}", doc.len())).font(bold(11.0)).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().button_padding = vec2(7.0, 1.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().interact_size.y = 22.0;
                    let on = !ed.sel.is_empty();
                    for (t, tip, cmd) in [("Delete", "Delete (Del)", Cmd::Delete), ("↓", "Backward ([)", Cmd::Backward), ("↑", "Forward (])", Cmd::Forward)] {
                        if ui.add_enabled(on, egui::Button::new(RichText::new(t).size(12.5))).on_hover_text(tip).clicked() {
                            let ctx = ui.ctx().clone();
                            ed.nodes.clear();
                            ed.run(cmd, doc, &ctx);
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                let on = &mut self.cfg.change_together;
                *changed |= toggle(ui, on);
                let text = egui::Label::new(RichText::new("Change matching parts together").size(13.0)).sense(Sense::click());
                if ui.add(text).on_hover_text(TOGETHER_TIP).clicked() {
                    *on = !*on;
                    *changed = true;
                }
            });
            if doc.is_empty() {
                hint(ui, "Nothing here yet. Pick a tool on the left and draw, or press + Shape.");
            }
            let n = doc.len();
            egui::ScrollArea::vertical().id_salt("layers").auto_shrink([false, false]).show_rows(ui, 30.0, n, |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row in range {
                    // The top of the list is the front of the drawing.
                    let i = n - 1 - row;
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                    let on = ed.sel.contains(&i);
                    let painter = ui.painter().clone();
                    if on || resp.hovered() {
                        painter.rect_filled(rect, 7.0, if on { ACCENT_SOFT } else { CARD });
                    }
                    let tr = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(24.0, 24.0));
                    painter.rect_filled(tr, 5.0, INPUT);
                    let look = icon_of(&doc[i]);
                    let (tex, size) = self.thumb(ui.ctx(), &Profile { custom: true, layers: vec![look], ..Profile::default() });
                    draw_thumb(&painter.with_clip_rect(tr), tr, tex, size);
                    let color = if doc[i].hidden { MUTED } else { TEXT };
                    let clip = Rect::from_min_max(rect.min, pos2(rect.right() - 56.0, rect.bottom()));
                    painter.with_clip_rect(clip).text(pos2(tr.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, &doc[i].name, FontId::proportional(13.5), color);
                    let icon = |k: f32| Rect::from_center_size(pos2(rect.right() - 14.0 - 26.0 * k, rect.center().y), vec2(24.0, 26.0));
                    let eye = ui.interact(icon(0.0), resp.id.with("eye"), Sense::click()).on_hover_text("Show or hide");
                    let lock = ui.interact(icon(1.0), resp.id.with("lock"), Sense::click()).on_hover_text("Lock: can't be selected or changed on the canvas");
                    draw_eye(&painter, eye.rect.center(), !doc[i].hidden, if eye.hovered() { TEXT } else { MUTED });
                    if doc[i].locked || resp.hovered() || lock.hovered() {
                        draw_lock(&painter, lock.rect.center(), doc[i].locked, if doc[i].locked { WARN } else { MUTED });
                    }
                    if eye.clicked() {
                        doc[i].hidden = !doc[i].hidden;
                    } else if lock.clicked() {
                        doc[i].locked = !doc[i].locked;
                    } else if resp.clicked() {
                        if ui.input(|x| x.modifiers.shift || x.modifiers.ctrl) {
                            if on { ed.sel.retain(|x| *x != i) } else { ed.sel.push(i) }
                        } else {
                            ed.sel = vec![i];
                        }
                        ed.nodes.clear();
                        ed.panel = Panel::Shape;
                        if !matches!(ed.tool, Tool::Select | Tool::Points) {
                            ed.tool = Tool::Select;
                        }
                    }
                }
            });
        });
    }

    /// Settings for the crosshair as a whole.
    fn whole_panel(&mut self, ui: &mut Ui, doc: &mut Vec<Layer>, changed: &mut bool) {
        let p = &mut self.cfg.profiles[self.sel];
        section(ui, "One color for everything", |ui| {
            let mut c = doc.iter().rev().find(|l| !l.erase).map(|l| l.color).unwrap_or(p.color);
            if color_tools(ui, "all", &mut c) {
                let mut q = Profile { custom: true, layers: std::mem::take(doc), ..p.clone() };
                q.recolor([c[0], c[1], c[2]]);
                *doc = std::mem::take(&mut q.layers);
                p.recolor([c[0], c[1], c[2]]);
                *changed = true;
            }
            ui.horizontal(|ui| {
                for (t, d) in [("Shift colors  -", -15.0), ("+", 15.0)] {
                    if ui.button(t).on_hover_text("Turns every color a little around the color wheel").clicked() {
                        for l in doc.iter_mut() {
                            l.color = art::shift_hue(l.color, d);
                            l.color2 = art::shift_hue(l.color2, d);
                            l.fill_color = art::shift_hue(l.fill_color, d);
                        }
                        p.glow_color = art::shift_hue(p.glow_color, d);
                        *changed = true;
                    }
                }
            });
        });
        section(ui, "Size and turn", |ui| {
            ui.spacing_mut().button_padding.x = 8.0;
            ui.horizontal(|ui| {
                for (t, k) in [("Smaller", 1.0 / 1.1), ("Bigger", 1.1), ("Half", 0.5), ("Double", 2.0)] {
                    if ui.button(t).clicked() {
                        doc.iter_mut().for_each(|l| parts::grow(l, k, pt(0.0, 0.0)));
                    }
                }
            });
            ui.horizontal(|ui| {
                for (t, d) in [("-45°", -45.0), ("-5°", -5.0), ("+5°", 5.0), ("+45°", 45.0)] {
                    if ui.button(t).clicked() {
                        doc.iter_mut().for_each(|l| l.transform(Transform::from_rotate(d)));
                    }
                }
            });
        });
        section(ui, "Glow", |ui| *changed |= glow_controls(ui, p));
        section(ui, "Outline", |ui| {
            check(ui, "On", &mut p.outline, changed);
            if p.outline {
                prop(ui, "Thickness", |ui| *changed |= small_slider(ui, &mut p.outline_thick, 1..=6, " px"));
                prop(ui, "Color", |ui| *changed |= color_button(ui, &mut p.outline_color));
            }
        });
        section(ui, "See-through", |ui| {
            prop(ui, "Opacity", |ui| *changed |= percent(ui, &mut p.opacity, 5));
        });
        let mut record = false;
        section(ui, "Fade with a button", |ui| {
            check(ui, "On", &mut p.fade, changed);
            if p.fade {
                record = loadouts::button_box(ui, &p.fade_key, 180.0);
                prop(ui, "Visible", |ui| *changed |= percent(ui, &mut p.fade_to, 0));
                check(ui, "Press to switch instead of hold", &mut p.fade_switch, changed);
            }
        });
        if record {
            self.record_button(ui.ctx(), loadouts::For::Fade(self.sel));
        }
    }
}

// -------------------------------------------------------------- shape panel

fn shape_panel(ui: &mut Ui, ed: &mut Editor, doc: &mut Vec<Layer>) {
    let ctx = ui.ctx().clone();
    if ed.sel.is_empty() && !ed.drawing() {
        ui.add_space(6.0);
        hint(ui, "Click a shape to change it here.");
        hint(ui, "Draw something new with the tools on the left, or add a figure with + Shape.");
        if !doc.is_empty() && ui.button("Select everything").clicked() {
            ed.run(Cmd::SelectAll, doc, &ctx);
        }
        return;
    }
    // With a drawing tool and nothing selected, this sets the look of what
    // comes next.
    let next = ed.sel.is_empty();
    if next {
        match ed.tool {
            Tool::Polygon => section(ui, "Polygon", |ui| {
                prop(ui, "Sides", |ui| small_slider(ui, &mut ed.sides, 3..=16, ""));
            }),
            Tool::Star => section(ui, "Star", |ui| {
                prop(ui, "Points", |ui| small_slider(ui, &mut ed.points, 2..=20, ""));
                prop(ui, "Depth", |ui| small_slider(ui, &mut ed.inner, 0.05..=0.95, ""));
            }),
            Tool::Arc => section(ui, "Arc", |ui| {
                prop(ui, "Length", |ui| small_slider(ui, &mut ed.sweep, 5.0..=355.0, "°"));
            }),
            Tool::Eraser => {
                section(ui, "Eraser", |ui| {
                    prop(ui, "Size", |ui| small_slider(ui, &mut ed.eraser, 0.5..=30.0, " px"));
                });
                return;
            }
            _ => {}
        }
    }
    let first = if next { ed.brush.clone() } else { doc[ed.sel[0]].clone() };
    let mut e = first.clone();
    let mut cmd = None;
    let mut to = |ui: &mut Ui, text: &str, tip: &str, c: Cmd| {
        if ui.add(egui::Button::new(RichText::new(text).size(13.0))).on_hover_text(tip).clicked() {
            cmd = Some(c);
        }
    };

    if next {
        ui.label(RichText::new("What you draw next").font(bold(14.0)).color(TEXT));
    } else {
        if ed.sel.len() == 1 {
            ui.add(egui::TextEdit::singleline(&mut e.name).font(bold(14.5)).desired_width(f32::INFINITY));
        } else {
            ui.label(RichText::new(format!("{} shapes selected", ed.sel.len())).font(bold(14.5)).color(TEXT));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            ui.spacing_mut().button_padding = vec2(7.0, 2.0);
            to(ui, "Duplicate", "Ctrl+D", Cmd::Duplicate);
            to(ui, "Flip ↔", "Mirror left and right", Cmd::FlipH);
            to(ui, "Flip ↕", "Mirror up and down", Cmd::FlipV);
            to(ui, "-45°", "Turn left", Cmd::Turn(-45.0));
            to(ui, "+45°", "Turn right", Cmd::Turn(45.0));
            to(ui, "90°", "Quarter turn", Cmd::Turn(90.0));
            to(ui, "To the middle", "Exactly in the middle of the crosshair", Cmd::Center);
        });
        if e.erase {
            hint(ui, "This is an eraser line. Move it, change its thickness, or delete it to get back what it removed.");
        }
    }

    if !e.erase {
        section(ui, "Color", |ui| {
            color_tools(ui, "main", &mut e.color);
            prop(ui, "Opacity", |ui| percent(ui, &mut e.opacity, 0));
            prop(ui, "Gradient", |ui| {
                choice(ui, "gradient", &mut e.gradient, &[(Gradient::None, "Off"), (Gradient::Linear, "Straight"), (Gradient::Radial, "From the middle"), (Gradient::Rainbow, "Rainbow")]);
            });
            if matches!(e.gradient, Gradient::Linear | Gradient::Radial) {
                prop(ui, "To", |ui| color_button(ui, &mut e.color2));
            }
            if matches!(e.gradient, Gradient::Linear | Gradient::Rainbow) {
                prop(ui, "Direction", |ui| small_slider(ui, &mut e.angle, -180.0..=180.0, "°"));
            }
        });
    }
    if !next {
        section(ui, "Bend and straighten", |ui| {
            let mut bend = e.path.first().map(|c| (c.bend_amount() * 100.0).round()).unwrap_or(0.0);
            let was = bend;
            prop(ui, "Bend", |ui| small_slider(ui, &mut bend, -100.0..=100.0, " %"));
            if bend != was {
                for i in &ed.sel {
                    if !doc[*i].locked {
                        doc[*i].path.iter_mut().for_each(|c| c.bend(bend / 100.0));
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                ui.spacing_mut().button_padding = vec2(7.0, 2.0);
                to(ui, "Straighten", "Makes every piece between two points straight", Cmd::Straighten);
                to(ui, "One straight line", "Straight from the first to the last point", Cmd::MakeLine);
                to(ui, "Smooth", "Flowing curves through all points", Cmd::Smooth);
                to(ui, "Simplify", "Fewer points, same shape", Cmd::Simplify);
                to(ui, "Close / open", "Connects the last point to the first one", Cmd::CloseOpen);
                to(ui, "Points to grid", "Moves every point to the nearest grid line", Cmd::ToGrid);
            });
        });
    }
    section(ui, "Line and fill", |ui| {
        if !e.erase {
            prop(ui, "Draw as", |ui| choice(ui, "style", &mut e.style, &[(Style::Line, "Line"), (Style::Fill, "Filled"), (Style::Both, "Line and fill")]));
        }
        if e.has_line() {
            prop(ui, "Thickness", |ui| small_slider(ui, &mut e.width, 0.5..=20.0, " px"));
            prop(ui, "Dashes", |ui| small_slider(ui, &mut e.dash, 0.0..=20.0, " px"));
            if e.dash > 0.0 {
                prop(ui, "Dash gap", |ui| small_slider(ui, &mut e.dash_gap, 0.5..=20.0, " px"));
            }
            prop(ui, "Ends", |ui| choice(ui, "cap", &mut e.cap, &[(Cap::Flat, "Flat"), (Cap::Round, "Round"), (Cap::Square, "Longer")]));
            prop(ui, "Corners", |ui| choice(ui, "join", &mut e.join, &[(Join::Sharp, "Sharp"), (Join::Round, "Round"), (Join::Cut, "Cut off")]));
        }
        prop(ui, "Roundness", |ui| small_slider(ui, &mut e.radius, 0.0..=30.0, " px"));
        if e.style == Style::Both {
            prop(ui, "Fill color", |ui| color_button(ui, &mut e.fill_color));
            let mut a = e.fill_color[3] as f32 / 255.0;
            prop(ui, "Fill opacity", |ui| percent(ui, &mut a, 0));
            e.fill_color[3] = (a * 255.0).round() as u8;
        }
    });
    if !next {
        let b = ed.bounds(doc);
        section(ui, "Position and size", |ui| {
            let c = b.center();
            let (mut x, mut y, mut w, mut h, mut turn) = (c.x, c.y, b.w(), b.h(), 0.0_f32);
            ui.horizontal(|ui| {
                number(ui, "X", &mut x, 0.25, " px");
                number(ui, "Y", &mut y, 0.25, " px");
            });
            ui.horizontal(|ui| {
                number(ui, "W", &mut w, 0.25, " px");
                number(ui, "H", &mut h, 0.25, " px");
            });
            ui.horizontal(|ui| number(ui, "Turn by", &mut turn, 1.0, "°"));
            let sx = if b.w() > 0.01 && w > 0.01 { w / b.w() } else { 1.0 };
            let sy = if b.h() > 0.01 && h > 0.01 { h / b.h() } else { 1.0 };
            let moved = (x - c.x).abs() + (y - c.y).abs() > 1e-4;
            if moved || (sx - 1.0).abs() + (sy - 1.0).abs() > 1e-5 || turn != 0.0 {
                let tf = scale_at(sx, sy, c).post_concat(turn_at(turn, c)).post_concat(Transform::from_translate(x - c.x, y - c.y));
                for i in &ed.sel {
                    if !doc[*i].locked {
                        doc[*i].transform(tf);
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                ui.spacing_mut().button_padding = vec2(7.0, 2.0);
                let many = ed.sel.len() > 1;
                let tip = if many { "Line the shapes up with each other" } else { "Line it up with the middle of the crosshair" };
                for (t, x, y) in [("Left", -1, 2), ("Center", 0, 2), ("Right", 1, 2), ("Top", 2, -1), ("Middle", 2, 0), ("Bottom", 2, 1)] {
                    to(ui, t, tip, Cmd::Align(x, y));
                }
            });
        });
    }
    section(ui, "Symmetry", |ui| {
        if next {
            prop(ui, "Around", |ui| small_slider(ui, &mut e.repeat, 1..=36, "x"));
            let mut ignore = false;
            check(ui, "Mirror left and right", &mut e.mirror_x, &mut ignore);
            check(ui, "Mirror up and down", &mut e.mirror_y, &mut ignore);
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = vec2(7.0, 2.0);
            ui.add(egui::DragValue::new(&mut ed.around).range(2..=36).suffix(" x"));
            to(ui, "Copy around the middle", "Every copy becomes a part you can change on its own", Cmd::Around(ed.around));
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = vec2(7.0, 2.0);
            to(ui, "Mirror copy ↔", "Adds the same shape on the other side", Cmd::Mirror(true, false));
            to(ui, "Mirror copy ↕", "Adds the same shape above or below", Cmd::Mirror(false, true));
        });
    });
    section(ui, "Extra", |ui| {
        let mut ignore = false;
        if !e.erase {
            check(ui, "Gets the outline", &mut e.outline, &mut ignore);
            check(ui, "Gets the glow", &mut e.glow, &mut ignore);
        }
        check(ui, "Hard pixel edges", &mut e.crisp, &mut ignore);
        if e.has_fill() {
            check(ui, "Holes where it overlaps", &mut e.holes, &mut ignore);
        }
        if !next {
            check(ui, "Use as eraser", &mut e.erase, &mut ignore);
            ui.horizontal(|ui| {
                to(ui, "Merge", "Selected shapes become one shape (Ctrl+G)", Cmd::Merge);
                to(ui, "Split", "Every separate piece becomes its own shape (Ctrl+Shift+G)", Cmd::Split);
            });
        }
    });

    // Give every selected shape only the settings that were changed.
    macro_rules! apply {
        ($($f:ident),*) => {$(
            if e.$f != first.$f {
                ed.brush.$f = e.$f.clone();
                for i in &ed.sel {
                    doc[*i].$f = e.$f.clone();
                }
            }
        )*};
    }
    let brush = ed.brush.clone();
    apply!(style, width, color, fill_color, gradient, color2, angle, dash, dash_gap, cap, join, radius, opacity, outline, glow, crisp, holes, repeat, mirror_x, mirror_y, erase);
    if !next {
        // Symmetry and erasing belong to that one shape.
        ed.brush = Layer { repeat: brush.repeat, mirror_x: brush.mirror_x, mirror_y: brush.mirror_y, erase: false, ..ed.brush.clone() };
        if first.erase {
            ed.brush = brush;
        }
        if ed.sel.len() == 1 && e.name != first.name {
            doc[ed.sel[0]].name = e.name;
        }
    }
    if let Some(c) = cmd {
        ed.run(c, doc, &ctx);
    }
}

// ------------------------------------------------------------------- widgets

fn side_frame(x: f32, y: f32) -> egui::Frame {
    egui::Frame::none().fill(SIDE).stroke(Stroke::new(1.0_f32, BORDER)).inner_margin(egui::Margin::symmetric(x, y))
}

/// A titled block that folds open and shut by clicking its title.
fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(4.0);
    egui::Frame::none().fill(CARD).rounding(9.0).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let id = egui::Id::new(("section", title));
        let mut shut: bool = ui.data(|d| d.get_temp(id).unwrap_or(false));
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
        let col = if resp.hovered() { TEXT } else { SOFT_TEXT };
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, title, bold(13.0), col);
        let c = r.right_center() - vec2(8.0, 0.0);
        let v = if shut { [vec2(-2.0, -4.0), vec2(2.5, 0.0), vec2(-2.0, 4.0)] } else { [vec2(-4.0, -2.0), vec2(0.0, 2.5), vec2(4.0, -2.0)] };
        ui.painter().add(egui::Shape::line(v.iter().map(|d| c + *d).collect::<Vec<_>>(), Stroke::new(1.6_f32, MUTED)));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            shut = !shut;
            ui.data_mut(|d| d.insert_temp(id, shut));
        }
        if !shut {
            add(ui);
        }
    });
}

fn prop<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(72.0, 24.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(13.0), MUTED);
        add(ui)
    })
    .inner
}

fn small_slider<N: egui::emath::Numeric>(ui: &mut Ui, v: &mut N, range: RangeInclusive<N>, suffix: &str) -> bool {
    ui.spacing_mut().slider_width = 78.0;
    ui.spacing_mut().interact_size = vec2(46.0, 24.0);
    ui.spacing_mut().button_padding = vec2(6.0, 2.0);
    let decimals = if N::INTEGRAL { 0 } else { 2 };
    ui.add(egui::Slider::new(v, range).suffix(suffix).max_decimals(decimals).trailing_fill(true).clamping(egui::SliderClamping::Edits)).changed()
}

fn percent(ui: &mut Ui, v: &mut f32, min: u32) -> bool {
    let mut p = (*v * 100.0).round() as u32;
    let changed = small_slider(ui, &mut p, min..=100, " %");
    if changed {
        *v = p.min(100) as f32 / 100.0;
    }
    changed
}

fn number(ui: &mut Ui, label: &str, v: &mut f32, speed: f64, suffix: &str) {
    ui.label(RichText::new(label).size(13.0).color(MUTED));
    ui.add(egui::DragValue::new(v).speed(speed).max_decimals(2).suffix(suffix)).on_hover_text("Drag, or click to type");
}

fn check(ui: &mut Ui, label: &str, v: &mut bool, changed: &mut bool) {
    *changed |= ui.checkbox(v, RichText::new(label).size(13.5)).changed();
}

pub(super) fn choice<T: PartialEq + Copy>(ui: &mut Ui, id: &str, v: &mut T, opts: &[(T, &str)]) {
    let cur = opts.iter().find(|o| o.0 == *v).map(|o| o.1).unwrap_or("");
    egui::ComboBox::from_id_salt(id).width(130.0).selected_text(cur).show_ui(ui, |ui| {
        for (x, label) in opts {
            ui.selectable_value(v, *x, *label);
        }
    });
}

/// A grid of ready colors, a picker for any color, and a box for a color code.
pub(super) fn color_tools(ui: &mut Ui, id: &str, color: &mut [u8; 4]) -> bool {
    let before = *color;
    let (cols, rows) = (12, 5);
    let w = ui.available_width().min(260.0);
    let cell = vec2(w / cols as f32, 17.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, cell.y * rows as f32), Sense::click_and_drag());
    let shade = |x: usize, y: usize| {
        let h = x as f32 * 30.0;
        match y {
            0 => [(255.0 * x as f32 / (cols - 1) as f32) as u8; 3],
            1 => art::hsv(h, 0.35, 1.0),
            2 => art::hsv(h, 0.7, 1.0),
            3 => art::hsv(h, 1.0, 1.0),
            _ => art::hsv(h, 1.0, 0.65),
        }
    };
    for y in 0..rows {
        for x in 0..cols {
            let r = Rect::from_min_size(rect.min + vec2(x as f32 * cell.x, y as f32 * cell.y), cell).shrink(1.0);
            let [cr, cg, cb] = shade(x, y);
            ui.painter().rect_filled(r, 2.5, Color32::from_rgb(cr, cg, cb));
            if color[..3] == [cr, cg, cb] {
                ui.painter().rect_stroke(r, 2.5, Stroke::new(2.0_f32, TEXT));
            }
        }
    }
    if resp.is_pointer_button_down_on() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos().filter(|p| rect.contains(*p)) {
            let d = p - rect.min;
            let [r, g, b] = shade(((d.x / cell.x) as usize).min(cols - 1), ((d.y / cell.y) as usize).min(rows - 1));
            *color = [r, g, b, color[3]];
        }
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("Any color").size(13.0).color(MUTED));
        color_button(ui, color);
        let key = ui.id().with((id, "hex"));
        let shown = format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2]);
        let mut text = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| shown.clone());
        let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(74.0)).on_hover_text("Color code, for example #00FF66");
        if r.has_focus() {
            if let Some([a, b, c]) = parse_hex(&text) {
                *color = [a, b, c, color[3]];
            }
            ui.data_mut(|d| d.insert_temp(key, text));
        } else {
            ui.data_mut(|d| d.remove::<String>(key));
        }
    });
    *color != before
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub(super) fn glow_controls(ui: &mut Ui, p: &mut Profile) -> bool {
    let mut changed = false;
    check(ui, "On", &mut p.glow, &mut changed);
    if p.glow {
        prop(ui, "Size", |ui| changed |= small_slider(ui, &mut p.glow_size, 1.0..=20.0, " px"));
        prop(ui, "Brightness", |ui| changed |= small_slider(ui, &mut p.glow_strength, 0.2..=4.0, "x"));
        check(ui, "Its own color", &mut p.glow_own_color, &mut changed);
        if p.glow_own_color {
            prop(ui, "Color", |ui| changed |= color_button(ui, &mut p.glow_color));
        }
    }
    changed
}

fn tool_button(ui: &mut Ui, t: Tool, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(38.0, 33.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    if on {
        p.rect_filled(r, 8.0, ACCENT);
    } else if resp.hovered() {
        p.rect_filled(r, 8.0, CARD_HI);
    }
    let col = if on { ON_ACCENT } else { SOFT_TEXT };
    let s = Stroke::new(1.8_f32, col);
    let c = r.center();
    let at = |x: f32, y: f32| c + vec2(x, y);
    let line = |v: &[(f32, f32)]| {
        p.add(egui::Shape::line(v.iter().map(|q| at(q.0, q.1)).collect::<Vec<_>>(), s));
    };
    let closed = |k: Contour| {
        p.add(egui::Shape::closed_line(k.flatten().iter().map(|q| at(q.x, q.y)).collect::<Vec<_>>(), s));
    };
    let open = |k: Contour| {
        p.add(egui::Shape::line(k.flatten().iter().map(|q| at(q.x, q.y)).collect::<Vec<_>>(), s));
    };
    let square = |x: f32, y: f32| {
        p.rect_filled(Rect::from_center_size(at(x, y), vec2(5.0, 5.0)), 1.0, col);
    };
    let bow = |a: (f32, f32), b: (f32, f32), bend: f32| {
        let mut k = Contour::line(pt(a.0, a.1), pt(b.0, b.1));
        k.bend(bend);
        k
    };
    match t {
        Tool::Select => {
            p.add(egui::Shape::convex_polygon(vec![at(-5.0, -8.0), at(6.5, 2.5), at(0.5, 3.0), at(-5.0, 7.5)], col, Stroke::NONE));
        }
        Tool::Points => {
            open(bow((-8.0, 5.0), (8.0, 5.0), 1.2));
            square(-8.0, 5.0);
            square(8.0, 5.0);
            p.circle_filled(at(0.0, -5.0), 3.0, col);
        }
        Tool::Pencil => {
            line(&[(-7.0, 7.0), (-5.5, 2.5), (4.5, -7.5), (7.5, -4.5), (-2.5, 5.5), (-7.0, 7.0)]);
            line(&[(2.0, -5.0), (5.0, -2.0)]);
        }
        Tool::Line => {
            line(&[(-7.0, 7.0), (7.0, -7.0)]);
            square(-7.0, 7.0);
            square(7.0, -7.0);
        }
        Tool::Pen => {
            open(bow((-8.0, 5.0), (0.0, 0.0), 0.9));
            open(bow((0.0, 0.0), (8.0, -5.0), -0.9));
            square(0.0, 0.0);
        }
        Tool::Rect => {
            p.rect_stroke(Rect::from_center_size(c, vec2(15.0, 12.0)), 1.0, s);
        }
        Tool::Ellipse => {
            p.circle_stroke(c, 7.5, s);
        }
        Tool::Polygon => closed(Contour::polygon(pt(0.0, 0.0), 8.5, 6)),
        Tool::Star => closed(Contour::star(pt(0.0, 1.0), 9.0, 0.45, 5)),
        Tool::Arc => open(Contour::arc(pt(0.0, 4.0), 9.0, -170.0, 160.0)),
        Tool::Pixel => {
            for (x, y) in [(-5.0, 5.0), (0.0, 0.0), (5.0, -5.0), (5.0, 0.0), (0.0, 5.0)] {
                square(x, y);
            }
        }
        Tool::Eraser => {
            line(&[(-8.0, 2.0), (0.0, -6.5), (7.0, 0.0), (0.0, 7.0), (-3.0, 7.0), (-8.0, 2.0)]);
            line(&[(-4.0, -2.0), (3.0, 4.5)]);
        }
        Tool::Fill => {
            line(&[(-7.0, 0.0), (0.0, -7.0), (6.0, -1.0), (-1.0, 6.0), (-7.0, 0.0), (6.0, -1.0)]);
            p.circle_filled(at(7.5, 5.0), 2.2, col);
        }
        Tool::Pick => {
            line(&[(-7.0, 7.0), (2.0, -2.0)]);
            line(&[(-1.0, -5.0), (5.0, 1.0)]);
            p.circle_filled(at(5.0, -5.0), 3.2, col);
        }
        Tool::Hand => {
            line(&[(0.0, -8.0), (0.0, 8.0)]);
            line(&[(-8.0, 0.0), (8.0, 0.0)]);
            for (x, y) in [(0.0_f32, -8.0_f32), (0.0, 8.0), (-8.0, 0.0), (8.0, 0.0)] {
                let (a, b) = (x * 0.65, y * 0.65);
                let (q, w) = (y.signum() * 2.8 * (y != 0.0) as i32 as f32, x.signum() * 2.8 * (x != 0.0) as i32 as f32);
                line(&[(a + q, b + w), (x, y), (a - q, b - w)]);
            }
        }
    }
    resp
}

/// A layer drawn to fill its little picture in the list.
pub(super) fn icon_of(l: &Layer) -> Layer {
    let mut l = Layer { hidden: false, erase: false, color: if l.erase { [255, 196, 92, 255] } else { l.color }, ..l.clone() };
    let single = l.copies().len() == 1;
    let b = l.bounds();
    let c = if single { b.center() } else { pt(0.0, 0.0) };
    let half = if single { b.w().max(b.h()) / 2.0 } else { l.reach() };
    let k = (7.0 / half.max(0.5)).min(4.0);
    l.transform(scale_at(k, k, c).post_translate(-c.x, -c.y));
    l.width = (l.width * k).clamp(1.5, 4.0);
    (l.radius, l.dash, l.dash_gap) = (l.radius * k, l.dash * k, l.dash_gap * k);
    l
}

fn draw_eye(p: &egui::Painter, c: Pos2, open: bool, col: Color32) {
    let s = Stroke::new(1.5_f32, col);
    for up in [-0.8, 0.8] {
        let mut k = Contour::line(pt(-7.0, 0.0), pt(7.0, 0.0));
        k.bend(up);
        p.add(egui::Shape::line(k.flatten().iter().map(|q| c + vec2(q.x, q.y)).collect::<Vec<_>>(), s));
    }
    if open {
        p.circle_filled(c, 2.4, col);
    } else {
        p.line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, -6.0)], s);
    }
}

fn draw_lock(p: &egui::Painter, c: Pos2, shut: bool, col: Color32) {
    let s = Stroke::new(1.5_f32, col);
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, 3.0), vec2(10.0, 7.5)), 1.5, col);
    let lift = if shut { 0.0 } else { -2.0 };
    let k = Contour::arc(pt(0.0, -1.0 + lift), 3.2, -180.0, 180.0);
    p.add(egui::Shape::line(k.flatten().iter().map(|q| c + vec2(q.x, q.y)).collect::<Vec<_>>(), s));
}
