//! The explorer: ten thousand ready-made crosshairs with search, categories
//! and colors. Only the tiles on screen are drawn.

use super::*;
use xh::library::{self, Category, Saved, Tint, TINTS};

const TILE: f32 = 100.0;
const GAP: f32 = 8.0;
/// Keep this many small pictures, then start over.
const MAX_TILES: usize = 600;

#[derive(Clone, Copy, PartialEq)]
enum Show {
    All,
    Only(Category),
    Favorites,
    Mine,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Built(u32),
    Mine(usize),
}

/// What search and filters need to know, worked out once.
struct Info {
    /// Lowercase name and category.
    text: String,
    category: Category,
    tint: Tint,
}

#[derive(Default)]
pub struct Explorer {
    info: Vec<Info>,
    saved: Option<Saved>,
    show: Option<Show>,
    tint: Option<Tint>,
    query: String,
    /// Show everything in this color.
    recolor: Option<[u8; 3]>,
    shuffle: u32,
    hits: Vec<Item>,
    stale: bool,
    pub selected: Option<Item>,
    tiles: HashMap<(Item, Option<[u8; 3]>), egui::TextureHandle>,
    big: Option<(String, egui::TextureHandle)>,
    to_top: bool,
}

enum Do {
    Use,
    Edit,
    Combine,
    Favorite(u32),
    Copy,
    Delete(usize),
}

impl Explorer {
    fn saved(&mut self) -> &mut Saved {
        self.saved.get_or_insert_with(Saved::load)
    }

    #[cfg(test)]
    pub fn found(&self) -> usize {
        self.hits.len()
    }

    #[cfg(test)]
    pub fn look_for(&mut self, text: &str) {
        self.query = text.into();
        self.stale = true;
    }

    fn prepare(&mut self) {
        self.saved();
        if self.info.is_empty() {
            self.info = (0..library::COUNT)
                .map(|id| {
                    let e = library::entry(id);
                    Info { text: format!("{} {} #{id}", e.profile.name, e.category.label()).to_lowercase(), category: e.category, tint: e.tint }
                })
                .collect();
            self.stale = true;
        }
        if std::mem::take(&mut self.stale) {
            self.search();
        }
    }

    fn search(&mut self) {
        let words: Vec<String> = self.query.to_lowercase().split_whitespace().map(String::from).collect();
        let fits = |text: &str| words.iter().all(|w| text.contains(w.as_str()));
        let saved = self.saved.as_ref();
        let show = self.show.unwrap_or(Show::All);
        self.hits = match show {
            Show::Mine => saved.map(|s| (0..s.presets.len()).rev().filter(|i| fits(&s.presets[*i].name.to_lowercase())).map(Item::Mine).collect()).unwrap_or_default(),
            Show::Favorites => saved.map(|s| s.favorites.iter().rev().filter(|id| fits(&self.info[**id as usize].text)).map(|id| Item::Built(*id)).collect()).unwrap_or_default(),
            _ => {
                // Walk through the numbers in big steps, so neighbours differ.
                // The step shares no factor with the total: nothing is skipped.
                let n = library::COUNT as u64;
                let step = 3779 + 20 * (self.shuffle as u64 % 300);
                (0..n)
                    .map(|i| ((i * step + self.shuffle as u64 * 1237) % n) as u32)
                    .filter(|id| {
                        let x = &self.info[*id as usize];
                        show == Show::All || show == Show::Only(x.category)
                    })
                    .filter(|id| self.tint.map(|t| self.info[*id as usize].tint == t).unwrap_or(true))
                    .filter(|id| words.is_empty() || fits(&self.info[*id as usize].text))
                    .map(Item::Built)
                    .collect()
            }
        };
        self.to_top = true;
    }

    /// The crosshair as it is shown, in the chosen color.
    fn profile(&self, item: Item) -> Option<Profile> {
        let mut p = match item {
            Item::Built(id) => library::entry(id).profile,
            Item::Mine(i) => self.saved.as_ref()?.presets.get(i)?.clone(),
        };
        if let Some(c) = self.recolor {
            p.recolor(c);
        }
        Some(p)
    }

    fn change_saved(&mut self, f: impl FnOnce(&mut Saved)) -> Result<(), String> {
        let s = self.saved();
        f(s);
        let r = s.save().map_err(|e| format!("Could not save: {e}"));
        self.stale = true;
        r
    }

    fn is_favorite(&self, item: Item) -> bool {
        matches!((item, &self.saved), (Item::Built(id), Some(s)) if s.favorites.contains(&id))
    }
}

impl App {
    pub(super) fn save_preset(&mut self, p: Profile) {
        let name = p.name.clone();
        match self.ex.change_saved(|s| s.presets.push(p)) {
            Ok(()) => self.toast(format!("Saved \"{name}\". Find it under Explorer, My presets.")),
            Err(e) => self.toast(e),
        }
    }

    pub(super) fn explorer_page(&mut self, ui: &mut Ui, changed: &mut bool) {
        self.ex.prepare();
        let mut act: Option<(Item, Do)> = None;
        let ex = &mut self.ex;

        ui.horizontal(|ui| {
            ui.label(RichText::new("Explorer").font(bold(24.0)).color(TEXT));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("{} crosshairs", grouped(ex.hits.len()))).color(MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Shuffle").on_hover_text("Mix them up differently").clicked() {
                    ex.shuffle += 1;
                    ex.stale = true;
                }
                if ui.button("Surprise me").on_hover_text("Pick a random one").clicked() && !ex.hits.is_empty() {
                    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
                    ex.selected = Some(ex.hits[(t / 100) as usize % ex.hits.len()]);
                }
                let r = ui.add(egui::TextEdit::singleline(&mut ex.query).hint_text(RichText::new("Search: neon heart, red dot...").color(MUTED)).desired_width(230.0));
                ex.stale |= r.changed();
            });
        });
        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let favorites = ex.saved.as_ref().map(|s| s.favorites.len()).unwrap_or(0);
            let mine = ex.saved.as_ref().map(|s| s.presets.len()).unwrap_or(0);
            let mut all = vec![(Show::All, "All".to_string())];
            all.extend(Category::all().map(|c| (Show::Only(c), c.label().to_string())));
            all.push((Show::Favorites, format!("Favorites {favorites}")));
            all.push((Show::Mine, format!("My presets {mine}")));
            for (v, label) in all {
                let on = ex.show.unwrap_or(Show::All) == v;
                if chip(ui, &label, on).clicked() {
                    ex.show = Some(v);
                    ex.stale = true;
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("Color").size(13.0).color(MUTED));
            for (t, name, c) in TINTS {
                let on = ex.tint == Some(t);
                if swatch(ui, Color32::from_rgb(c[0], c[1], c[2]), on, 24.0).on_hover_text(format!("Only {}", name.to_lowercase())).clicked() {
                    ex.tint = if on { None } else { Some(t) };
                    ex.stale = true;
                }
            }
            if chip(ui, "Multi", ex.tint == Some(Tint::Multi)).on_hover_text("Gradients and rainbows").clicked() {
                ex.tint = if ex.tint == Some(Tint::Multi) { None } else { Some(Tint::Multi) };
                ex.stale = true;
            }
            ui.add_space(14.0);
            let mut on = ex.recolor.is_some();
            if ui.checkbox(&mut on, RichText::new("Show all in my color").size(13.5)).on_hover_text("Every crosshair in exactly the color you pick").changed() {
                ex.recolor = on.then_some([0, 255, 102]);
            }
            if let Some(c) = &mut ex.recolor {
                egui::color_picker::color_edit_button_srgb(ui, c);
            }
        });
        ui.add_space(8.0);

        // Details of the chosen one on the right. There is always one chosen, so
        // the tiles never move away under a double-click.
        if ex.selected.and_then(|i| ex.profile(i)).is_none() {
            ex.selected = ex.hits.first().copied();
        }
        if let Some((item, p)) = ex.selected.and_then(|i| ex.profile(i).map(|p| (i, p))) {
            egui::SidePanel::right("ex_detail").exact_width(236.0).resizable(false).show_separator_line(false).frame(egui::Frame::none().inner_margin(egui::Margin { left: 14.0, ..Default::default() })).show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("detail").show(ui, |ui| {
                    if let Some(d) = detail(ui, ex, &self.cfg, item, &p) {
                        act = Some((item, d));
                    }
                });
            });
        }

        // As many tiles as fit, stretched to fill the row.
        let room = ui.available_width() - 14.0;
        let cols = (((room + GAP) / (TILE + GAP)).floor() as usize).max(1);
        let side = ((room + GAP) / cols as f32 - GAP).floor();
        let rows = ex.hits.len().div_ceil(cols);
        if ex.hits.is_empty() {
            ui.add_space(30.0);
            let text = match ex.show {
                Some(Show::Favorites) if ex.query.is_empty() => "No favorites yet. Click the heart on a crosshair to keep it here.",
                Some(Show::Mine) if ex.query.is_empty() => "No presets yet. In the editor, choose Save as, Preset in the Explorer.",
                _ => "Nothing found. Try another word, category or color.",
            };
            ui.vertical_centered(|ui| ui.label(RichText::new(text).color(MUTED)));
        }
        let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if std::mem::take(&mut ex.to_top) {
            area = area.vertical_scroll_offset(0.0);
        }
        // Drawing new pictures stops after a few milliseconds per frame, so
        // scrolling stays smooth. The rest follows in the next frames.
        let started = Instant::now();
        let mut waiting = false;
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        area.show_rows(ui, side, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    for k in row * cols..((row + 1) * cols).min(ex.hits.len()) {
                        let item = ex.hits[k];
                        let key = (item, ex.recolor);
                        if !ex.tiles.contains_key(&key) {
                            if started.elapsed() < Duration::from_millis(9) {
                                if ex.tiles.len() > MAX_TILES {
                                    ex.tiles.clear();
                                }
                                if let Some(p) = ex.profile(item) {
                                    let ppp = ui.ctx().pixels_per_point();
                                    let f = render::render_fit(&p, (TILE * ppp) as u32, 2.0 * ppp);
                                    ex.tiles.insert(key, ui.ctx().load_texture("tile", frame_image(&f), egui::TextureOptions::LINEAR));
                                }
                            } else {
                                waiting = true;
                            }
                        }
                        let tex = ex.tiles.get(&key).map(|t| t.id());
                        let (r, heart) = tile(ui, item, side, tex, ex.selected == Some(item), matches!(item, Item::Built(_)), ex.is_favorite(item));
                        if let (true, Item::Built(id)) = (heart, item) {
                            act = Some((item, Do::Favorite(id)));
                        } else if r.double_clicked() {
                            act = Some((item, Do::Use));
                        } else if r.clicked() {
                            ex.selected = Some(item);
                        }
                    }
                });
            }
        });
        if waiting {
            ui.ctx().request_repaint();
        }
        if let Some((item, what)) = act {
            self.explorer_act(item, what, ui.ctx(), changed);
        }
    }

    fn explorer_act(&mut self, item: Item, what: Do, ctx: &egui::Context, changed: &mut bool) {
        let Some(p) = self.ex.profile(item) else { return };
        let name = p.name.clone();
        match what {
            Do::Use => {
                self.add_profile(p, changed);
                self.page = Page::Explorer;
                self.toast(format!("\"{name}\" is now on your screen and in My crosshairs"));
            }
            Do::Edit => {
                self.add_profile(p, changed);
                self.open_editor();
            }
            Do::Combine => {
                let mine = &mut self.cfg.profiles[self.sel];
                let mut layers = mine.drawing();
                layers.extend(p.drawing());
                layers.truncate(xh::art::MAX_LAYERS);
                mine.layers = layers;
                mine.custom = true;
                let to = mine.name.clone();
                *changed = true;
                self.toast(format!("Added \"{name}\" to \"{to}\". Undo takes it off again."));
            }
            Do::Copy => {
                ctx.copy_text(config::export_code(&p));
                self.toast("Share code copied. Your friend pastes it under + Add.");
            }
            Do::Favorite(id) => {
                let r = self.ex.change_saved(|s| {
                    s.toggle_favorite(id);
                });
                // Only the favorites page itself changes; keep the place in the list.
                if self.ex.show != Some(Show::Favorites) {
                    self.ex.stale = false;
                }
                if let Err(e) = r {
                    self.toast(e);
                }
            }
            Do::Delete(i) => {
                let r = self.ex.change_saved(|s| {
                    s.presets.remove(i);
                });
                self.ex.selected = None;
                self.ex.tiles.clear();
                self.toast(r.err().unwrap_or_else(|| format!("Deleted the preset \"{name}\"")));
            }
        }
    }
}

fn grouped(n: usize) -> String {
    if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }
}

fn chip(ui: &mut Ui, text: &str, on: bool) -> egui::Response {
    let b = egui::Button::new(RichText::new(text).size(13.0).color(if on { ON_ACCENT } else { SOFT_TEXT }))
        .fill(if on { ACCENT } else { CARD_HI })
        .stroke(Stroke::NONE)
        .rounding(13.0)
        .min_size(vec2(0.0, 26.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn draw_heart(p: &egui::Painter, c: Pos2, s: f32, full: bool, col: Color32) {
    let v: Vec<Pos2> = library::heart(s).flatten().iter().map(|q| c + vec2(q.x, q.y)).collect();
    if full {
        // Two halves, because the notch makes the whole shape hollow there.
        for half in [1.0_f32, -1.0] {
            let mut side: Vec<Pos2> = v.iter().copied().filter(|q| (q.x - c.x) * half >= -0.01).collect();
            side.push(c);
            let mid = side.iter().fold(vec2(0.0, 0.0), |a, q| a + q.to_vec2()) / side.len() as f32;
            side.sort_by(|a, b| (a.to_vec2() - mid).angle().total_cmp(&(b.to_vec2() - mid).angle()));
            p.add(egui::Shape::convex_polygon(side, col, Stroke::new(0.5_f32, col)));
        }
    } else {
        p.add(egui::Shape::closed_line(v, Stroke::new(1.5_f32, col)));
    }
}

/// One crosshair in the grid. Also returns whether its heart was clicked.
fn tile(ui: &mut Ui, item: Item, side: f32, tex: Option<egui::TextureId>, selected: bool, can_like: bool, liked: bool) -> (egui::Response, bool) {
    let (r, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let resp = ui.interact(r, egui::Id::new(("tile", item)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let hot = resp.hovered();
    p.rect_filled(r, 11.0, if hot { Color32::from_rgb(22, 24, 30) } else { Color32::from_rgb(12, 13, 16) });
    let edge = if selected { Stroke::new(2.0_f32, ACCENT) } else { Stroke::new(1.0_f32, if hot { MUTED } else { BORDER }) };
    p.rect_stroke(r, 11.0, edge);
    if let Some(t) = tex {
        p.image(t, Rect::from_center_size(r.center().round(), vec2(TILE, TILE)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    let mut heart = false;
    let corner = Rect::from_center_size(r.right_top() + vec2(-15.0, 15.0), vec2(26.0, 26.0));
    if can_like && (liked || ui.rect_contains_pointer(r)) {
        let h = ui.interact(corner, resp.id.with("heart"), Sense::click()).on_hover_text(if liked { "Remove from favorites" } else { "Add to favorites" });
        draw_heart(ui.painter(), corner.center(), 7.0, liked, if liked { Color32::from_rgb(255, 90, 120) } else if h.hovered() { TEXT } else { MUTED });
        heart = h.clicked();
    }
    (resp, heart)
}

fn detail(ui: &mut Ui, ex: &mut Explorer, cfg: &Config, item: Item, p: &Profile) -> Option<Do> {
    let mut act = None;
    let w = ui.available_width();
    let ppp = ui.ctx().pixels_per_point();
    let (r, _) = ui.allocate_exact_size(vec2(w, 164.0), Sense::hover());
    let painter = ui.painter_at(r);
    let [cr, cg, cb] = cfg.preview_colors[cfg.preview_color];
    painter.rect_filled(r, 12.0, Color32::from_rgb(cr, cg, cb));
    let px = (156.0 * ppp) as u32;
    let key = format!("{item:?}{:?}{px}", ex.recolor);
    if ex.big.as_ref().map(|b| b.0 != key).unwrap_or(true) {
        let f = render::render_fit(p, px, 4.0 * ppp);
        ex.big = Some((key, ui.ctx().load_texture("big", frame_image(&f), egui::TextureOptions::LINEAR)));
    }
    if let Some((_, t)) = &ex.big {
        painter.image(t.id(), Rect::from_center_size(r.center(), vec2(156.0, 156.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    ui.add_space(4.0);
    ui.add(egui::Label::new(RichText::new(&p.name).font(bold(17.0)).color(TEXT)).wrap());
    let sub = match item {
        Item::Built(id) => format!("{}  #{id}", library::entry(id).category.label()),
        Item::Mine(_) => "My preset".into(),
    };
    ui.label(RichText::new(sub).size(12.5).color(MUTED));
    ui.add_space(6.0);
    let wide = |ui: &mut Ui, text: &str, tip: &str| ui.add_sized(vec2(w, 32.0), egui::Button::new(text)).on_hover_text(tip).clicked();
    let main = egui::Button::new(RichText::new("Use this one").font(bold(14.5)).color(ON_ACCENT)).fill(ACCENT).stroke(Stroke::NONE);
    if ui.add_sized(vec2(w, 36.0), main).on_hover_text("Puts it on your screen right away. Double-clicking a tile does the same.").clicked() {
        act = Some(Do::Use);
    }
    if wide(ui, "Open in the editor", "Use it as a start and change everything") {
        act = Some(Do::Edit);
    }
    if wide(ui, "Add to my current crosshair", "Combines it with the crosshair you are using now") {
        act = Some(Do::Combine);
    }
    if wide(ui, "Copy share code", "Send it to a friend") {
        act = Some(Do::Copy);
    }
    match item {
        Item::Built(id) => {
            if wide(ui, if ex.is_favorite(item) { "Remove from favorites" } else { "Add to favorites" }, "") {
                act = Some(Do::Favorite(id));
            }
        }
        Item::Mine(i) => {
            if ui.add_sized(vec2(w, 32.0), egui::Button::new(RichText::new("Delete this preset").color(DANGER))).clicked() {
                act = Some(Do::Delete(i));
            }
        }
    }
    act
}
