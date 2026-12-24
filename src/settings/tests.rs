//! Drives the real window code with made-up mouse and keyboard input, without
//! opening a window. Settings go to a temporary folder.

use super::editor::Tool;
use super::*;
use egui::{Event, Key, Modifiers, PointerButton};
use xh::art::{Contour, Layer};

struct Robot {
    ctx: egui::Context,
    app: App,
    time: f64,
    mods: Modifiers,
    copied: String,
}

impl Robot {
    fn new(page: Page) -> Self {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let dir = std::env::temp_dir().join(format!("pinpoint-test-{}", std::process::id()));
            std::env::set_var("APPDATA", &dir);
            std::env::set_var("XDG_CONFIG_HOME", &dir);
            std::env::set_var("HOME", &dir);
            assert!(config::dir().starts_with(&dir), "never touch the real settings");
            Config { check_updates: false, welcome_done: true, shortcuts_asked: true, ..Config::default() }.save().unwrap();
        });
        let ctx = egui::Context::default();
        setup_style(&ctx);
        let mut app = App::new(&ctx);
        app.cfg = Config { check_updates: false, welcome_done: true, shortcuts_asked: true, ..Config::default() };
        app.sel = 0;
        app.page = page;
        // All tests share one settings file. Never reload it, or a slow
        // computer picks up the drawing of another test halfway.
        app.last_poll = Instant::now() + Duration::from_secs(24 * 3600);
        app.modal = Modal::None;
        // The real shortcuts on this computer can add a banner.
        app.shortcuts = Default::default();
        let mut r = Self { ctx, app, time: 1.0, mods: Modifiers::NONE, copied: String::new() };
        r.frames(3);
        r
    }

    fn step(&mut self, dt: f64, events: Vec<Event>) {
        self.time += dt;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1160.0, 780.0))),
            time: Some(self.time),
            modifiers: self.mods,
            events,
            focused: true,
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let out = ctx.run(input, |ctx| self.app.show(ctx));
        if !out.platform_output.copied_text.is_empty() {
            self.copied = out.platform_output.copied_text;
        }
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.step(0.02, vec![]);
        }
    }

    /// Crosshair coordinates to a place in the window.
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.app.ed.origin + vec2(x, y) * self.app.ed.unit(self.ctx.pixels_per_point())
    }

    fn button(&self, pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: self.mods }
    }

    fn down(&mut self, x: f32, y: f32) {
        // Far apart in time, so two actions never count as a double click.
        self.step(0.6, vec![]);
        let p = self.at(x, y);
        self.step(0.02, vec![Event::PointerMoved(p)]);
        self.step(0.02, vec![self.button(p, true)]);
    }

    fn go(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        self.step(0.02, vec![Event::PointerMoved(p)]);
    }

    fn up(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        self.step(0.02, vec![self.button(p, false)]);
        self.frames(1);
    }

    fn drag(&mut self, a: (f32, f32), b: (f32, f32)) {
        self.down(a.0, a.1);
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            self.go(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        }
        self.up(b.0, b.1);
    }

    fn click(&mut self, x: f32, y: f32) {
        self.down(x, y);
        self.up(x, y);
    }

    fn double_click(&mut self, x: f32, y: f32) {
        self.click(x, y);
        let p = self.at(x, y);
        self.step(0.05, vec![self.button(p, true)]);
        self.step(0.05, vec![self.button(p, false)]);
        self.frames(1);
    }

    fn key_with(&mut self, key: Key, mods: Modifiers) {
        self.mods = mods;
        let e = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: mods };
        self.step(0.02, vec![e(true)]);
        self.step(0.02, vec![e(false)]);
        self.mods = Modifiers::NONE;
        self.frames(1);
    }

    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::NONE);
    }

    fn layers(&self) -> Vec<Layer> {
        self.app.cfg.profiles[self.app.sel].drawing()
    }

    /// Starts with nothing on the canvas.
    fn empty(page: Page) -> Self {
        let mut r = Self::new(page);
        let p = &mut r.app.cfg.profiles[0];
        p.custom = true;
        p.layers = Vec::new();
        r.frames(2);
        r
    }
}

const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

fn ends(c: &Contour) -> [(f32, f32); 2] {
    let (a, b) = (c.nodes[0].p, c.nodes[c.nodes.len() - 1].p);
    [(a.x, a.y), (b.x, b.y)]
}

#[test]
fn it_stays_dark_on_a_light_system() {
    let mut r = Robot::new(Page::Crosshair);
    let input = egui::RawInput { system_theme: Some(egui::Theme::Light), ..Default::default() };
    let ctx = r.ctx.clone();
    let _ = ctx.run(input, |ctx| r.app.show(ctx));
    assert_eq!(ctx.style().visuals.override_text_color, Some(TEXT));
}

#[test]
fn every_letter_in_the_window_can_be_drawn() {
    let r = Robot::new(Page::Crosshair);
    for family in [FontFamily::Proportional, bold_family()] {
        for c in "Aa09%°←↑→↓↔↕✔".chars() {
            assert!(r.ctx.fonts(|f| f.has_glyph(&FontId::new(14.0, family.clone()), c)), "{c} in {family}");
        }
    }
}

#[test]
fn opening_the_editor_changes_nothing() {
    let mut r = Robot::new(Page::Editor);
    r.frames(5);
    assert!(!r.app.cfg.profiles[0].custom);
    assert_eq!(r.layers().len(), 4, "the classic cross shows as four lines");
    assert!(r.app.undo.is_empty());
}

#[test]
fn every_drawing_tool_draws() {
    for (key, tool, name) in [
        (Key::L, Tool::Line, "Line"),
        (Key::R, Tool::Rect, "Rectangle"),
        (Key::O, Tool::Ellipse, "Circle"),
        (Key::G, Tool::Polygon, "Polygon"),
        (Key::S, Tool::Star, "Star"),
        (Key::C, Tool::Arc, "Arc"),
        (Key::P, Tool::Pencil, "Drawing"),
        (Key::E, Tool::Eraser, "Eraser"),
    ] {
        let mut r = Robot::empty(Page::Editor);
        r.key(key);
        assert_eq!(r.app.ed.tool, tool);
        r.drag((0.0, 0.0), (6.0, 4.0));
        let l = r.layers();
        assert_eq!(l.len(), 1, "{name}");
        assert_eq!(l[0].name, name);
        assert_eq!(r.app.ed.sel, [0], "the new shape is selected");
    }
}

#[test]
fn lines_snap_to_the_grid_and_shift_keeps_them_level() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::L);
    r.drag((1.2, 2.1), (8.9, 2.9));
    assert_eq!(ends(&r.layers()[0].path[0]), [(1.0, 2.0), (9.0, 3.0)]);
    r.mods = Modifiers::SHIFT;
    r.drag((-14.0, 0.0), (-2.0, 1.0));
    let [a, b] = ends(&r.layers()[1].path[0]);
    assert!((a.1 - b.1).abs() < 1e-3, "{a:?} {b:?}");
}

#[test]
fn holding_the_pencil_still_makes_it_straight() {
    let wobble = |k: i32| (k as f32 * 0.5 - 5.0, (k as f32 * 0.8).sin() * 0.8);
    let draw = |hold: bool| {
        let mut r = Robot::empty(Page::Editor);
        r.key(Key::P);
        let (x, y) = wobble(0);
        r.down(x, y);
        for k in 1..=20 {
            let (x, y) = wobble(k);
            r.go(x, y);
        }
        if hold {
            for _ in 0..12 {
                r.step(0.06, vec![]);
            }
        }
        let (x, y) = wobble(20);
        r.up(x, y);
        r.layers()[0].path[0].clone()
    };
    assert!(draw(false).nodes.len() > 3, "a quick line keeps its shape");
    let held = draw(true);
    assert_eq!(held.nodes.len(), 2);
    assert!(held.segment(0).1, "held still: one straight line");
}

#[test]
fn a_held_loop_becomes_a_circle() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::P);
    let spot = |k: i32| {
        let a = (k as f32 * 12.0).to_radians();
        let rad = 8.0 + (k % 3) as f32 * 0.3;
        (a.cos() * rad, a.sin() * rad)
    };
    r.down(spot(0).0, spot(0).1);
    for k in 1..=30 {
        r.go(spot(k).0, spot(k).1);
    }
    for _ in 0..12 {
        r.step(0.06, vec![]);
    }
    r.up(spot(30).0, spot(30).1);
    let c = &r.layers()[0].path[0];
    assert!(c.closed && c.nodes.len() == 4);
}

#[test]
fn select_move_and_undo() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::R);
    r.drag((-10.0, -8.0), (-4.0, -3.0));
    r.key(Key::V);
    r.key(Key::Escape);
    r.drag((-10.0, -6.0), (-7.0, -5.0));
    let b = r.layers()[0].bounds();
    assert_eq!((b.x0, b.y0), (-7.0, -7.0));
    r.key_with(Key::Z, CTRL);
    let b = r.layers()[0].bounds();
    assert_eq!((b.x0, b.y0), (-10.0, -8.0), "one undo takes back one move");
    r.key_with(Key::Z, CTRL);
    assert!(r.layers().is_empty(), "the next one takes back the drawing");
    r.key_with(Key::Y, CTRL);
    r.key_with(Key::Y, CTRL);
    assert_eq!(r.layers()[0].bounds().x0, -7.0);
}

#[test]
fn a_click_selects_without_moving() {
    let mut r = Robot::new(Page::Editor);
    let before = r.layers();
    r.click(7.0, 0.0);
    assert_eq!(r.app.ed.sel.len(), 1);
    assert_eq!(r.layers(), before);
    r.click(20.0, 20.0);
    assert!(r.app.ed.sel.is_empty(), "clicking nothing lets go");
}

#[test]
fn bending_a_line_and_straightening_it() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::L);
    r.drag((-8.0, 4.0), (8.0, 4.0));
    // The knob in the middle bends it.
    r.key(Key::V);
    r.drag((0.0, 4.0), (0.0, -3.0));
    let c = r.layers()[0].path[0].clone();
    assert!(!c.segment(0).1 && (c.point_on(0, 0.5).y + 3.0).abs() < 0.1, "{:?}", c.point_on(0, 0.5));
    // Dragging it back to almost straight makes it exactly straight.
    r.drag((0.0, -3.0), (0.0, 4.1));
    assert!(r.layers()[0].path[0].segment(0).1);
}

#[test]
fn points_can_be_added_moved_and_removed() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::L);
    r.drag((-8.0, 4.0), (8.0, 4.0));
    r.key(Key::A);
    r.double_click(2.0, 4.0);
    assert_eq!(r.layers()[0].path[0].nodes.len(), 3);
    r.drag((2.0, 4.0), (2.0, -4.0));
    let n = r.layers()[0].path[0].nodes[1].p;
    assert_eq!((n.x, n.y), (2.0, -4.0));
    r.double_click(2.0, -4.0);
    assert!(!r.layers()[0].path[0].nodes[1].is_corner(), "double-click makes it smooth");
    r.click(2.0, -4.0);
    r.key(Key::Delete);
    assert_eq!(r.layers()[0].path[0].nodes.len(), 2);
}

#[test]
fn curves_with_the_pen() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::B);
    r.click(-8.0, 0.0);
    r.click(0.0, -8.0);
    r.click(8.0, 0.0);
    r.click(-8.0, 0.0);
    let l = r.layers();
    assert_eq!((l.len(), l[0].path[0].nodes.len(), l[0].path[0].closed), (1, 3, true));
    r.click(-8.0, 8.0);
    r.click(8.0, 8.0);
    r.key(Key::Enter);
    assert!(!r.layers()[1].path[0].closed);
}

#[test]
fn resizing_and_turning() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::R);
    r.drag((-4.0, -4.0), (4.0, 4.0));
    r.key(Key::V);
    r.drag((4.0, 4.0), (8.0, 6.0));
    let b = r.layers()[0].bounds();
    assert_eq!((b.x0, b.y0, b.x1, b.y1), (-4.0, -4.0, 8.0, 6.0));
    r.app.ed.sel = vec![0];
    let knob = -4.0 - 26.0 / r.app.ed.unit(r.ctx.pixels_per_point());
    r.mods = Modifiers::SHIFT;
    r.drag((2.0, knob), (20.0, 1.0));
    r.mods = Modifiers::NONE;
    let b = r.layers()[0].bounds();
    assert!((b.w() - 10.0).abs() < 0.01 && (b.h() - 12.0).abs() < 0.01, "a quarter turn swaps the sides: {b:?}");
}

#[test]
fn copy_paste_duplicate_and_delete() {
    let mut r = Robot::new(Page::Editor);
    r.key_with(Key::A, CTRL);
    assert_eq!(r.app.ed.sel.len(), 4);
    r.step(0.02, vec![Event::Copy]);
    let text = r.copied.clone();
    r.step(0.02, vec![Event::Paste(text)]);
    r.frames(1);
    assert_eq!(r.layers().len(), 8);
    r.key_with(Key::D, CTRL);
    assert_eq!(r.layers().len(), 12);
    r.key(Key::Delete);
    assert_eq!(r.layers().len(), 8);
    r.step(0.02, vec![Event::Paste("just some text".into())]);
    assert_eq!(r.layers().len(), 8);
}

#[test]
fn deleting_everything_stays_empty() {
    let mut r = Robot::new(Page::Editor);
    r.key_with(Key::A, CTRL);
    r.key(Key::Delete);
    assert!(r.layers().is_empty());
    assert!(r.app.cfg.profiles[0].custom);
    r.key_with(Key::Z, CTRL);
    assert_eq!(r.layers().len(), 4);
}

#[test]
fn merging_and_splitting() {
    let mut r = Robot::new(Page::Editor);
    r.key_with(Key::A, CTRL);
    r.key_with(Key::G, CTRL);
    assert_eq!((r.layers().len(), r.layers()[0].path.len()), (1, 4));
    r.key_with(Key::G, Modifiers { shift: true, ..CTRL });
    assert_eq!(r.layers().len(), 4);
}

#[test]
fn pixels_are_drawn_and_removed() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::X);
    r.drag((0.5, 0.5), (4.5, 0.5));
    let l = r.layers();
    assert_eq!((l.len(), l[0].path.len()), (1, 5), "five pixels in one shape");
    r.click(2.5, 0.5);
    assert_eq!(r.layers()[0].path.len(), 4, "clicking a pixel removes it");
}

#[test]
fn the_eraser_cuts_a_hole() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::L);
    r.drag((-10.0, 0.0), (10.0, 0.0));
    let alpha = |r: &Robot| {
        let f = render::render(&r.app.cfg.profiles[0], false);
        f.rgba[((f.h / 2 * f.w + f.w / 2) * 4 + 3) as usize]
    };
    assert_eq!(alpha(&r), 255);
    r.key(Key::E);
    r.drag((0.0, -5.0), (0.0, 5.0));
    assert_eq!(alpha(&r), 0);
}

#[test]
fn locked_and_hidden_shapes_are_left_alone() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::R);
    r.drag((-5.0, -5.0), (5.0, 5.0));
    r.key(Key::V);
    r.app.cfg.profiles[0].layers[0].locked = true;
    let before = r.layers();
    r.drag((-5.0, 0.0), (3.0, 3.0));
    r.key_with(Key::A, CTRL);
    r.key(Key::Delete);
    assert_eq!(r.layers(), before);
}

#[test]
fn dragging_a_mirrored_copy_follows_the_mouse() {
    let mut r = Robot::empty(Page::Editor);
    r.key(Key::R);
    r.drag((4.0, -2.0), (8.0, 2.0));
    r.app.cfg.profiles[0].layers[0].mirror_x = true;
    r.app.cfg.change_together = true;
    r.key(Key::V);
    r.key(Key::Escape);
    // Grab the copy on the left and pull it further left.
    r.drag((-8.0, 1.0), (-11.0, 1.0));
    let x: Vec<_> = r.layers().iter().map(|l| (l.bounds().x0, l.bounds().x1)).collect();
    assert_eq!(x, [(7.0, 11.0), (-11.0, -7.0)], "the other one goes the other way");
}

/// Ten arms made with symmetry, and a dot. Just like in the Explorer.
fn snowflake(page: Page) -> Robot {
    let mut r = Robot::empty(page);
    let mut arm = Layer::new("Arm", vec![Contour::line(xh::art::pt(6.0, 0.0), xh::art::pt(16.0, 0.0))]);
    arm.repeat = 10;
    r.app.cfg.profiles[0].layers = vec![arm, Layer::filled("Dot", vec![Contour::circle(2.0)])];
    r.frames(3);
    r
}

#[test]
fn every_arm_can_be_changed_on_its_own() {
    let mut r = snowflake(Page::Editor);
    assert_eq!(r.layers().len(), 2, "only looking changes nothing");
    let spot = |k: f32| ((k * 36.0).to_radians().cos() * 9.0, (k * 36.0).to_radians().sin() * 9.0);
    for k in [0.0, 1.0, 5.0, 9.0] {
        r.click(spot(k).0, spot(k).1);
        assert_eq!(r.app.ed.sel, [k as usize]);
    }
    r.click(0.0, 0.0);
    assert_eq!(r.app.ed.sel, [10], "and the dot");
    assert_eq!(r.layers().len(), 2);
    r.key(Key::Escape);
    let before = xh::parts::separate(&r.layers()).0;
    r.drag((9.0, 0.0), (15.0, 0.0));
    let now = r.layers();
    assert_eq!(now.len(), 11);
    assert_eq!(now[0].bounds().x0, 12.0);
    assert_eq!(now[1..], before[1..], "the rest stays where it is");
    r.key(Key::Delete);
    assert_eq!(r.layers().len(), 10);
    r.key_with(Key::Z, CTRL);
    r.key_with(Key::Z, CTRL);
    assert_eq!(r.layers().len(), 2, "undo goes all the way back");
}

#[test]
fn arms_change_together_when_you_want() {
    let mut r = snowflake(Page::Editor);
    r.click_text("Change matching parts together");
    assert!(r.app.cfg.change_together);
    r.drag((9.0, 0.0), (15.0, 0.0));
    for l in &r.layers()[..10] {
        let near = l.path[0].nodes[0].p.length();
        assert!((near - 12.0).abs() < 0.05, "{} {near}", l.name);
    }
    r.key(Key::OpenBracket);
    assert_eq!(r.layers().len(), 11);
    r.key(Key::Delete);
    assert_eq!(r.layers().len(), 1, "only the dot is left");
}

#[test]
fn merged_shapes_stay_merged() {
    let mut r = snowflake(Page::Editor);
    r.key_with(Key::A, CTRL);
    r.key_with(Key::G, CTRL);
    assert_eq!(r.layers().len(), 1);
    r.app.ed = Default::default();
    r.frames(3);
    r.click(9.0, 0.0);
    r.key(Key::ArrowUp);
    assert_eq!(r.layers().len(), 1);
}

impl Robot {
    /// Drags the slider next to this text to the right.
    fn pull_slider(&mut self, text: &str) {
        let y = self.find(text)[0].y;
        let from = pos2(1160.0 - 26.0 - 16.0 - 230.0, y);
        self.step(0.6, vec![Event::PointerMoved(from)]);
        self.step(0.02, vec![self.button(from, true)]);
        self.step(0.02, vec![Event::PointerMoved(from + vec2(60.0, 0.0))]);
        self.step(0.02, vec![self.button(from + vec2(60.0, 0.0), false)]);
        self.frames(2);
    }
}

#[test]
fn a_drawing_can_be_changed_in_the_normal_tabs() {
    let mut r = snowflake(Page::Crosshair);
    let reach = |r: &Robot| xh::parts::bounds(r.layers().iter()).x1;
    let was = reach(&r);
    r.pull_slider("Size");
    assert!(reach(&r) > was + 5.0, "{was} {}", reach(&r));
    assert_eq!(r.layers().len(), 11);
    // One arm, picked by clicking it in the preview.
    let before = r.layers();
    r.app.pick_at(before[3].bounds().center(), false);
    r.frames(2);
    assert_eq!(r.app.picked, [3]);
    assert!(!r.find("Arm 4").is_empty());
    r.pull_slider("Thickness");
    let now = r.layers();
    assert!(now[3].width > before[3].width + 1.0);
    assert!((0..11).filter(|i| *i != 3).all(|i| now[i] == before[i]));
    r.click_text("Color");
    assert!(!r.find("Color mix").is_empty());
}

#[test]
fn colors_go_to_the_picked_part_only() {
    let mut r = snowflake(Page::Crosshair);
    r.app.picked = vec![2];
    r.app.tab = Tab::Color;
    r.frames(2);
    let before = xh::parts::separate(&r.layers()).0;
    // The first swatch, right under the title.
    let at = r.find("Arm 3").last().copied().unwrap();
    let p = pos2(236.0 + 26.0 + 16.0 + 14.0, at.y + 30.0);
    r.step(0.6, vec![Event::PointerMoved(p)]);
    r.step(0.02, vec![r.button(p, true)]);
    r.step(0.02, vec![r.button(p, false)]);
    r.frames(2);
    let now = r.layers();
    assert_eq!(now.len(), 11);
    assert_ne!(now[2].color, before[2].color);
    assert!((0..11).filter(|i| *i != 2).all(|i| now[i].color == before[i].color));
}

#[test]
fn adding_a_dot_to_a_drawing() {
    let mut r = snowflake(Page::Crosshair);
    let mut changed = false;
    let mut p = Profile { cross: false, circle: true, ..Profile::default() };
    p.circle_radius = 20;
    let mut doc = r.layers();
    xh::parts::join(&mut doc, p.drawing());
    xh::parts::join(&mut doc, Profile::default().drawing());
    xh::parts::join(&mut doc, Profile::default().drawing());
    assert_ne!(doc[3].link, doc[7].link, "two crosses do not follow each other");
    changed |= doc.len() == 11;
    assert!(changed);
    r.app.cfg.profiles[0].layers = doc;
    r.frames(3);
}

#[test]
fn the_explorer_searches_filters_and_adds() {
    let mut r = Robot::new(Page::Explorer);
    r.frames(10);
    assert_eq!(r.app.ex.found(), xh::library::COUNT as usize);
    r.app.ex.look_for("neon heart");
    r.frames(2);
    let n = r.app.ex.found();
    assert!(n > 10 && n < 200, "{n}");
    let before = r.app.cfg.profiles.len();
    // Double-click the first tile that is on screen.
    let p = pos2(300.0, 330.0);
    r.step(0.5, vec![Event::PointerMoved(p)]);
    for _ in 0..2 {
        r.step(0.04, vec![r.button(p, true)]);
        r.step(0.04, vec![r.button(p, false)]);
    }
    r.frames(2);
    assert_eq!(r.app.cfg.profiles.len(), before + 1);
    let added = r.app.cfg.profiles.last().unwrap();
    assert!(added.name.contains("neon heart"), "{}", added.name);
    assert_eq!(r.app.cfg.active, before, "it is on screen right away");
    assert!(r.app.page == Page::Explorer, "you can keep browsing");
}

impl Robot {
    /// Clicks the middle of a piece of text in the window.
    fn click_text(&mut self, text: &str) {
        self.click_nth(text, 0);
    }

    fn click_nth(&mut self, text: &str, n: usize) {
        let p = self.find(text).get(n).copied().unwrap_or_else(|| panic!("\"{text}\" is not in the window, but this is: {:?}", self.texts()));
        self.step(0.6, vec![Event::PointerMoved(p)]);
        self.step(0.02, vec![self.button(p, true)]);
        self.step(0.02, vec![self.button(p, false)]);
        self.frames(2);
    }

    /// Where this exact text is, from top to bottom.
    fn find(&mut self, text: &str) -> Vec<Pos2> {
        fn walk(s: &egui::Shape, clip: Rect, text: &str, out: &mut Vec<Pos2>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, text, out)),
                egui::Shape::Text(t) if t.galley.text() == text => {
                    let c = t.visual_bounding_rect().center();
                    if clip.contains(c) {
                        out.push(c);
                    }
                }
                _ => {}
            }
        }
        self.time += 0.02;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1160.0, 780.0))), time: Some(self.time), focused: true, ..Default::default() };
        let ctx = self.ctx.clone();
        let out = ctx.run(input, |ctx| self.app.show(ctx));
        let mut found = Vec::new();
        out.shapes.iter().for_each(|s| walk(&s.shape, s.clip_rect, text, &mut found));
        found.sort_by(|a, b| a.y.total_cmp(&b.y));
        found
    }

    /// Everything that can be read, for when a test fails.
    fn texts(&mut self) -> Vec<String> {
        fn walk(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => out.push(t.galley.text().into()),
                _ => {}
            }
        }
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1160.0, 780.0))), time: Some(self.time), focused: true, ..Default::default() };
        let ctx = self.ctx.clone();
        let mut v = Vec::new();
        ctx.run(input, |ctx| self.app.show(ctx)).shapes.iter().for_each(|s| walk(&s.shape, &mut v));
        v
    }

    fn mouse(&mut self, button: PointerButton) {
        for pressed in [true, false] {
            self.step(0.02, vec![Event::PointerButton { pos: pos2(600.0, 400.0), button, pressed, modifiers: self.mods }]);
        }
        self.frames(2);
    }
}

#[test]
fn making_sharing_and_adding_a_loadout() {
    let mut r = Robot::new(Page::Crosshair);
    r.click_text("Loadouts");
    r.click_text("Fortnite");
    assert_eq!(r.app.cfg.loadouts[0].games, ["FortniteClient-Win64-Shipping.exe"]);
    r.click_text("+  Add a button");
    assert!(r.app.rec.is_some(), "the click itself is not recorded");
    r.key(Key::Num1);
    r.click_text("+  Add a button");
    r.mouse(PointerButton::Extra1);
    r.click_text("+  Add a button");
    r.key_with(Key::Num1, Modifiers::SHIFT);
    let keys = |r: &Robot| r.app.cfg.loadouts[0].slots.iter().map(|s| loadouts::button_text(&s.key)).collect::<Vec<_>>();
    assert_eq!(keys(&r), ["1", "Mouse side button 1", "Shift + 1"]);
    let ids: Vec<u32> = r.app.cfg.loadouts[0].slots.iter().map(|s| s.crosshair).collect();
    assert!(ids[0] != ids[1] && ids[1] != ids[2] && !ids.contains(&0), "each has its own crosshair");

    // The same button twice, and Esc.
    r.click_text("+  Add a button");
    r.key(Key::Num1);
    r.click_text("+  Add a button");
    r.key(Key::Escape);
    assert_eq!(keys(&r).len(), 3);
    // Changing one: Shift on its own, then a button another row has.
    r.click_text("Shift + 1");
    for mods in [Modifiers::SHIFT, Modifiers::NONE] {
        r.mods = mods;
        r.frames(2);
    }
    assert_eq!(keys(&r)[2], "Shift");
    r.click_text("Shift");
    r.key(Key::Num1);
    assert_eq!(keys(&r), ["Not set", "Mouse side button 1", "1"]);

    // The name can be emptied to type a new one.
    r.app.cfg.loadouts[0].name.clear();
    r.app.commit();
    r.app.lo_open = false;
    r.frames(2);
    r.click_text("No name");
    assert!(r.app.lo_open);
    r.app.cfg.loadouts[0].name = "Mine".into();

    r.click_text("Share");
    let code = r.copied.clone();
    assert!(code.starts_with("XL1:"));
    r.click_text("Delete");
    assert!(r.app.cfg.loadouts.is_empty());
    r.app.pending_history = Some(History::Undo);
    r.frames(2);
    assert_eq!(r.app.cfg.loadouts.len(), 1, "undo brings it back");
    r.app.code_text = code;
    let mut changed = false;
    r.app.import_code(&mut changed);
    assert!(changed && r.app.page == Page::Loadouts);
    assert_eq!((r.app.cfg.loadouts.len(), r.app.lo, r.app.cfg.profiles.len()), (2, 1, 5), "known crosshairs are used again");

    // Into the editor and back.
    r.click_nth("Edit", 1);
    assert!(r.app.page == Page::Editor);
    r.click_text("←  Done");
    assert!(r.app.page == Page::Loadouts && r.app.lo_open);

    // Where it is on, and the list of all loadouts.
    r.click_text("Everywhere");
    assert!(r.app.cfg.loadouts[1].everywhere && !r.app.cfg.loadouts[0].everywhere);
    r.click_text("Only in my games");
    r.click_text("Fortnite   ×");
    assert!(r.app.cfg.loadouts[1].games.is_empty());
    assert_eq!(r.find("Not on yet: choose a game").len(), 1);
    r.click_text("←  All loadouts");
    r.click_nth("Mine", 0);
    assert_eq!((r.app.lo_open, r.app.lo), (true, 0));
}

#[test]
fn recording_the_see_through_button() {
    let mut r = Robot::new(Page::Crosshair);
    r.app.cfg.profiles[0].fade = true;
    r.click_text("Color");
    r.click_text("Right mouse button");
    r.mouse(PointerButton::Middle);
    assert_eq!(r.app.cfg.profiles[0].fade_key, Hotkey::just("Mouse3"));
    // Letters are tools in the editor, but not while recording.
    r.app.open_editor();
    r.frames(3);
    r.click_text("Whole crosshair");
    for title in ["One color for everything", "Size and turn", "Glow", "Outline"] {
        r.click_text(title);
    }
    r.click_text("Middle mouse button");
    let tool = r.app.ed.tool;
    r.key(Key::E);
    assert_eq!(r.app.cfg.profiles[0].fade_key, Hotkey::just("E"));
    assert!(r.app.ed.tool == tool);
}

#[test]
fn the_news_shows_once() {
    let mut r = Robot::new(Page::Crosshair);
    (r.app.cfg.welcome_done, r.app.modal) = (false, Modal::Welcome);
    r.frames(3);
    r.click_text("Got it");
    assert!(r.app.modal == Modal::News, "new users see it after the welcome");
    r.frames(3);
    r.click_text("Make a loadout");
    assert!(r.app.modal == Modal::None && r.app.page == Page::Loadouts);
    assert_eq!(r.app.cfg.news_seen, config::NEWS);
}

/// Random clicking and typing must never crash the editor.
fn random_input(mut seed: u64) {
    let mut r = Robot::new(Page::Editor);
    let mut dice = move |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let keys = [Key::V, Key::A, Key::P, Key::L, Key::B, Key::R, Key::O, Key::G, Key::S, Key::C, Key::X, Key::E, Key::F, Key::I, Key::Delete, Key::Escape, Key::Enter, Key::ArrowUp, Key::OpenBracket, Key::CloseBracket];
    for _ in 0..400 {
        let mods = [Modifiers::NONE, Modifiers::NONE, Modifiers::NONE, Modifiers::SHIFT, Modifiers::ALT, CTRL][dice(6) as usize];
        let mut spot = || (dice(60) as f32 - 30.0, dice(50) as f32 - 25.0);
        let (a, b) = (spot(), spot());
        match dice(10) {
            0..=3 => {
                r.mods = mods;
                r.drag(a, b);
                r.mods = Modifiers::NONE;
            }
            4 => r.double_click(a.0, a.1),
            5 => {
                // Anywhere in the window, including the panels.
                let p = pos2(60.0 + dice(1090) as f32, 60.0 + dice(700) as f32);
                r.step(0.1, vec![Event::PointerMoved(p)]);
                r.step(0.02, vec![r.button(p, true)]);
                r.step(0.02, vec![r.button(p, false)]);
            }
            6 => r.key_with([Key::Z, Key::Y, Key::A, Key::D, Key::G][dice(5) as usize], CTRL),
            _ => r.key_with(keys[dice(keys.len() as u64) as usize], if dice(8) == 0 { mods } else { Modifiers::NONE }),
        }
        if r.app.page != Page::Editor {
            r.app.page = Page::Editor;
        }
        r.app.sel = r.app.sel.min(r.app.cfg.profiles.len() - 1);
        if r.layers().len() > 40 {
            r.app.cfg.profiles[r.app.sel].layers.truncate(3);
        }
        let mut p = r.app.cfg.profiles[r.app.sel].clone();
        p.sanitize();
        render::render(&p, false);
    }
}

// In parts, so they run at the same time.
#[test]
fn random_input_never_breaks_it_1() {
    random_input(12345);
}

#[test]
fn random_input_never_breaks_it_2() {
    random_input(777);
}

#[test]
fn random_input_never_breaks_it_3() {
    random_input(2024);
}

#[test]
fn random_input_never_breaks_it_4() {
    random_input(98765);
}
