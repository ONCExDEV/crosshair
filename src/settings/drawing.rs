//! The Shape and Color tabs for a crosshair that is a drawing: from the
//! Explorer or made in the editor. Everything at once, or part by part.

use super::editor::{choice, icon_of, TOGETHER_TIP};
use super::*;
use xh::art::{pt, Gradient, Layer, Style};
use xh::parts;
use tiny_skia::Transform;

/// A slider for a size: any number works, shown with at most one decimal.
fn measure(ui: &mut Ui, v: &mut f32, range: RangeInclusive<f32>, suffix: &str) -> bool {
    let width = ui.spacing().slider_width + 96.0;
    let s = egui::Slider::new(v, range).suffix(suffix).max_decimals(1).trailing_fill(true).clamping(egui::SliderClamping::Edits);
    ui.allocate_ui_with_layout(vec2(width, 28.0), Layout::left_to_right(Align::Center), |ui| ui.add(s).changed()).inner
}

impl App {
    /// The parts of the crosshair, each on its own.
    fn open_drawing(&mut self) -> Vec<Layer> {
        let doc = parts::separate(&self.cfg.profiles[self.sel].drawing()).0;
        if self.picked_in != self.sel {
            self.picked.clear();
            self.picked_in = self.sel;
        }
        self.picked.retain(|i| *i < doc.len());
        doc
    }

    /// Writes the drawing back if something changed.
    fn close_drawing(&mut self, before: &[Layer], mut doc: Vec<Layer>, changed: &mut bool) {
        if self.cfg.change_together {
            parts::follow(before, &mut doc);
        }
        if doc != before {
            let p = &mut self.cfg.profiles[self.sel];
            p.layers = doc;
            p.custom = true;
            *changed = true;
        }
    }

    /// What the sliders work on: the picked parts, or everything.
    fn targets(&self, doc: &[Layer]) -> Vec<usize> {
        if self.picked.is_empty() { (0..doc.len()).collect() } else { self.picked.clone() }
    }

    /// Clicking a part in the preview picks it. `at` is in crosshair pixels.
    pub(super) fn pick_at(&mut self, at: tiny_skia::Point, add: bool) {
        let doc = self.open_drawing();
        let slack = 3.0 / self.zoom as f32;
        let hit = (0..doc.len()).rev().find(|i| !doc[*i].hidden && doc[*i].hit(at, slack).is_some());
        self.pick(hit, add);
    }

    fn pick(&mut self, i: Option<usize>, add: bool) {
        match i {
            Some(i) if add && self.picked.contains(&i) => self.picked.retain(|x| *x != i),
            Some(i) if add => self.picked.push(i),
            Some(i) => self.picked = vec![i],
            None => self.picked.clear(),
        }
    }

    /// Shows in the preview which part is picked.
    pub(super) fn draw_picked(&mut self, painter: &egui::Painter, middle: Pos2) {
        if self.picked.is_empty() || !self.cfg.profiles[self.sel].custom || !matches!(self.tab, Tab::Shape | Tab::Color) {
            return;
        }
        let doc = self.open_drawing();
        let k = self.zoom as f32;
        for l in self.picked.iter().map(|i| &doc[*i]) {
            let b = l.bounds();
            let pad = if l.has_line() { l.width / 2.0 * k } else { 0.0 } + 3.0;
            let r = Rect::from_min_max(middle + vec2(b.x0, b.y0) * k, middle + vec2(b.x1, b.y1) * k).expand(pad);
            painter.rect_stroke(r, 4.0, Stroke::new(3.0_f32, Color32::from_black_alpha(150)));
            painter.rect_stroke(r, 4.0, Stroke::new(1.5_f32, ACCENT));
        }
    }

    /// Little pictures of all parts. Nothing picked means everything.
    fn part_picker(&mut self, ui: &mut Ui, doc: &[Layer], changed: &mut bool) {
        card(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("What do you want to change?").font(bold(15.5)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    *changed |= toggle(ui, &mut self.cfg.change_together);
                    ui.label(RichText::new("Change matching parts together").size(13.0).color(MUTED)).on_hover_text(TOGETHER_TIP);
                });
            });
            hint(ui, "Click a part here or in the preview above. Shift + click picks more than one.");
            ui.add_space(6.0);
            let together = self.cfg.change_together;
            let shown: Vec<usize> = (0..doc.len()).filter(|i| !together || doc[*i].link == 0 || !doc[..*i].iter().any(|l| l.link == doc[*i].link)).collect();
            egui::ScrollArea::vertical().id_salt("parts").max_height(156.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    let all = self.picked.is_empty();
                    let b = egui::Button::new(RichText::new("Everything").font(bold(13.5)).color(if all { TEXT } else { MUTED }))
                        .fill(if all { ACCENT_SOFT } else { INPUT })
                        .stroke(Stroke::new(1.0_f32, if all { ACCENT } else { BORDER }))
                        .rounding(9.0)
                        .min_size(vec2(96.0, 46.0));
                    if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.picked.clear();
                    }
                    for i in shown {
                        let mates = if together && doc[i].link != 0 { doc.iter().filter(|l| l.link == doc[i].link).count() } else { 1 };
                        let on = self.picked.iter().any(|p| *p == i || (mates > 1 && doc[*p].link == doc[i].link));
                        let (r, resp) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::click());
                        let (tex, size) = self.thumb(ui.ctx(), &Profile { custom: true, layers: vec![icon_of(&doc[i])], ..Profile::default() });
                        let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                        let edge = if on { ACCENT } else if resp.hovered() { MUTED } else { BORDER };
                        painter.rect(r.shrink(0.5), 9.0, if on { ACCENT_SOFT } else { INPUT }, Stroke::new(1.0_f32, edge));
                        draw_thumb(&painter, r, tex, size);
                        if doc[i].hidden {
                            painter.rect_filled(r, 9.0, Color32::from_black_alpha(150));
                        }
                        if mates > 1 {
                            painter.text(r.right_bottom() - vec2(4.0, 2.0), Align2::RIGHT_BOTTOM, format!("{mates}x"), bold(10.5), SOFT_TEXT);
                        }
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&doc[i].name);
                        if resp.clicked() {
                            let add = ui.input(|x| x.modifiers.shift || x.modifiers.command);
                            // Clicking the only picked part lets go of it.
                            let off = !add && self.picked == [i];
                            self.pick((!off).then_some(i), add);
                        }
                    }
                });
            });
            ui.add_space(8.0);
        });
    }

    fn picked_title(&self, doc: &[Layer]) -> String {
        match self.picked[..] {
            [] => "Everything".into(),
            [i] if self.cfg.change_together && doc[i].link != 0 => format!("{} and matching parts", doc[i].name),
            [i] if doc[i].name.trim().is_empty() => "This part".into(),
            [i] => doc[i].name.clone(),
            _ => format!("{} parts", self.picked.len()),
        }
    }

    pub(super) fn drawing_shape(&mut self, ui: &mut Ui, changed: &mut bool) {
        let before = self.open_drawing();
        let mut doc = before.clone();
        self.part_picker(ui, &doc, changed);
        let on = self.targets(&doc);
        let all = self.picked.is_empty();
        let title = self.picked_title(&doc);
        let mut delete = false;
        if !doc.is_empty() {
            let p = &mut self.cfg.profiles[self.sel];
            part_card(ui, &title, "", |ui| {
                let b = parts::bounds(on.iter().map(|i| &doc[*i]));
                let mid = if all { pt(0.0, 0.0) } else { b.center() };
                let old = if all { doc.iter().map(|l| l.reach()).fold(0.0, f32::max) * 2.0 } else { b.w().max(b.h()) }.max(0.1);
                let mut size = old;
                row(ui, "Size", "", |ui| {
                    if measure(ui, &mut size, 2.0..=if all { 200.0 } else { 120.0 }, " px") {
                        let k = (size / old).clamp(0.01, 100.0);
                        for i in &on {
                            let width = doc[*i].width;
                            parts::grow(&mut doc[*i], k, mid);
                            if !all {
                                // One part gets longer, not fatter.
                                doc[*i].width = width;
                            }
                        }
                    }
                });
                let lines: Vec<usize> = on.iter().copied().filter(|i| doc[*i].has_line()).collect();
                if !lines.is_empty() {
                    let old = lines.iter().map(|i| doc[*i].width).fold(0.1, f32::max);
                    let mut width = old;
                    row(ui, "Thickness", "", |ui| {
                        if measure(ui, &mut width, 0.5..=20.0, " px") {
                            lines.iter().for_each(|i| doc[*i].width = (doc[*i].width * width / old).clamp(0.1, 100.0));
                        }
                    });
                }
                if all {
                    if let Some(old) = parts::gap(&doc) {
                        let mut gap = old;
                        row(ui, "Gap", "Empty space in the middle", |ui| {
                            if measure(ui, &mut gap, 0.0..=60.0, " px") {
                                parts::spread(&mut doc, gap - old);
                            }
                        });
                    }
                    let old = p.rotation;
                    row(ui, "Turn", "", |ui| {
                        if slider(ui, &mut p.rotation, -180.0..=180.0, "°") {
                            doc.iter_mut().for_each(|l| l.transform(Transform::from_rotate(p.rotation - old)));
                            *changed = true;
                        }
                    });
                } else {
                    let (mut x, mut y) = (mid.x, mid.y);
                    row(ui, "Left / right", "From the middle. Negative is left.", |ui| {
                        measure(ui, &mut x, -80.0..=80.0, " px");
                    });
                    row(ui, "Up / down", "Negative is up", |ui| {
                        measure(ui, &mut y, -80.0..=80.0, " px");
                    });
                    let mut turn = 0.0;
                    row(ui, "Turn", "", |ui| {
                        for (t, d) in [("+45°", 45.0), ("+5°", 5.0), ("-5°", -5.0), ("-45°", -45.0)] {
                            if ui.button(t).clicked() {
                                turn = d;
                            }
                        }
                    });
                    if (x, y, turn) != (mid.x, mid.y, 0.0) {
                        let tf = Transform::from_rotate_at(turn, mid.x, mid.y).post_concat(Transform::from_translate(x - mid.x, y - mid.y));
                        on.iter().for_each(|i| doc[*i].transform(tf));
                    }
                }
                // A bare line has no inside to fill.
                let has_inside = |l: &Layer| l.path.iter().any(|c| c.nodes.len() > 2);
                let first = on.iter().map(|i| &doc[*i]).find(|l| has_inside(l)).unwrap_or(&doc[on[0]]).clone();
                let mut e = first.clone();
                if has_inside(&first) {
                    row(ui, "Drawn as", "", |ui| choice(ui, "drawn_as", &mut e.style, &[(Style::Line, "Lines"), (Style::Fill, "Filled"), (Style::Both, "Lines and filled")]));
                }
                row(ui, "Round corners", "", |ui| {
                    measure(ui, &mut e.radius, 0.0..=30.0, " px");
                });
                row(ui, "Dashes", "0 is a solid line", |ui| {
                    measure(ui, &mut e.dash, 0.0..=20.0, " px");
                });
                for i in &on {
                    let l = &mut doc[*i];
                    if e.style != first.style && has_inside(l) {
                        l.style = e.style;
                    }
                    if e.radius != first.radius {
                        l.radius = e.radius;
                    }
                    if e.dash != first.dash {
                        l.dash = if e.dash < 0.25 { 0.0 } else { e.dash };
                    }
                }
                if !all {
                    let mut show = !doc[on[0]].hidden;
                    row(ui, "Show it", "", |ui| {
                        if toggle(ui, &mut show) {
                            on.iter().for_each(|i| doc[*i].hidden = !show);
                        }
                    });
                    row(ui, "Remove it", "You can undo this", |ui| delete = ui.button(RichText::new("Delete").color(DANGER)).clicked());
                }
            });
        }

        let mut add = None;
        let (mut edit, mut simple) = (false, false);
        part_card(ui, "Add something", "It becomes a new part that you can change like the others.", |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for part in PARTS.into_iter().filter(|p| *p != Part::Image) {
                    if part_chip(ui, part, false).clicked() {
                        add = Some(part);
                    }
                }
            });
            ui.add_space(6.0);
        });
        part_card(ui, "More", "", |ui| {
            row(ui, "Draw and bend", "Draw new shapes and move single points", |ui| edit = primary(ui, "Open in editor"));
            row(ui, "Go back to simple parts", "Removes this drawing. You can undo this.", |ui| simple = ui.button("Remove the drawing").clicked());
        });

        if delete {
            let gone: Vec<u32> = if self.cfg.change_together { on.iter().map(|i| doc[*i].link).filter(|l| *l != 0).collect() } else { Vec::new() };
            let mut i = 0;
            doc.retain(|l| {
                i += 1;
                !on.contains(&(i - 1)) && !gone.contains(&l.link)
            });
            self.picked.clear();
        }
        if let Some(part) = add {
            let color = doc.iter().rev().find(|l| !l.erase).map(|l| l.color).unwrap_or(self.cfg.profiles[self.sel].color);
            let mut p = Profile { cross: false, color, ..Profile::default() };
            *part.flag(&mut p) = true;
            let at = doc.len();
            parts::join(&mut doc, p.drawing());
            self.picked = (at..doc.len()).collect();
        }
        self.close_drawing(&before, doc, changed);
        if simple {
            let p = &mut self.cfg.profiles[self.sel];
            p.custom = false;
            p.layers.clear();
            self.picked.clear();
            *changed = true;
        }
        if edit {
            self.open_editor();
        }
    }

    /// The first card of the Color tab.
    pub(super) fn drawing_color(&mut self, ui: &mut Ui, changed: &mut bool) {
        let before = self.open_drawing();
        let mut doc = before.clone();
        self.part_picker(ui, &doc, changed);
        let on: Vec<usize> = self.targets(&doc).into_iter().filter(|i| !doc[*i].erase).collect();
        let all = self.picked.is_empty();
        let title = self.picked_title(&doc);
        if let Some(first) = on.first().map(|i| doc[*i].clone()) {
            part_card(ui, &title, "", |ui| {
                ui.add_space(6.0);
                let mut c = first.color;
                if swatch_row(ui, &mut c, &SWATCHES) {
                    on.iter().for_each(|i| config::tint(&mut doc[*i], [c[0], c[1], c[2]]));
                    if all {
                        self.cfg.profiles[self.sel].recolor([c[0], c[1], c[2]]);
                        *changed = true;
                    }
                }
                ui.add_space(4.0);
                let mut e = first.clone();
                row(ui, "Color mix", "Lets the color change across the shape", |ui| {
                    if matches!(e.gradient, Gradient::Linear | Gradient::Radial) {
                        color_button(ui, &mut e.color2);
                    }
                    choice(ui, "color_mix", &mut e.gradient, &[(Gradient::None, "Off"), (Gradient::Linear, "Two colors"), (Gradient::Radial, "From the middle"), (Gradient::Rainbow, "Rainbow")]);
                });
                if !all {
                    row(ui, "See-through", "100% is fully solid", |ui| {
                        let mut pct = (e.opacity * 100.0).round() as u32;
                        if slider(ui, &mut pct, 0..=100, " %") {
                            e.opacity = pct as f32 / 100.0;
                        }
                    });
                }
                for i in &on {
                    let l = &mut doc[*i];
                    if e.gradient != first.gradient {
                        l.gradient = e.gradient;
                    }
                    if e.color2 != first.color2 {
                        l.color2 = e.color2;
                    }
                    if e.opacity != first.opacity {
                        l.opacity = e.opacity;
                    }
                }
            });
        }
        self.close_drawing(&before, doc, changed);
    }
}
