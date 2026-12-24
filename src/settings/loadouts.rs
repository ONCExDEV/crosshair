//! Loadouts: a set of buttons that each show their own crosshair, usually for
//! one game. Also the dialog that records a button, and "What's new".

use super::*;
use xh::config::{Loadout, Slot, MAX_LOADOUTS, MAX_SLOTS, NEWS};

/// What the recorded button is for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum For {
    /// The see-through button of the crosshair with this number in the list.
    Fade(usize),
    /// A button of a loadout.
    Slot(usize, usize),
    /// A new button for a loadout.
    NewSlot(usize),
}

pub(super) struct Recorder {
    what: For,
    /// The click that opened the dialog must not be recorded.
    ready: bool,
    /// Shift, Ctrl or Alt that is down, to record one of those on its own.
    mods: egui::Modifiers,
}

/// Games offered when making a loadout, with the program they run as.
const STARTERS: [(&str, &[&str]); 5] = [
    ("Fortnite", &["FortniteClient-Win64-Shipping.exe"]),
    ("Valorant", &["VALORANT-Win64-Shipping.exe"]),
    ("Counter-Strike 2", &["cs2.exe"]),
    ("Apex Legends", &["r5apex.exe", "r5apex_dx12.exe"]),
    ("Overwatch 2", &["Overwatch.exe"]),
];

/// Size of a button in a loadout.
const TILE: egui::Vec2 = vec2(176.0, 202.0);
/// Behind the pictures of crosshairs.
const PICTURE: Color32 = Color32::from_rgb(12, 13, 16);

/// The name of a known game, otherwise the program name.
fn game_text(program: &str) -> String {
    let known = STARTERS.iter().find(|(_, v)| v.iter().any(|g| g.eq_ignore_ascii_case(program)));
    known.map(|(name, _)| name.to_string()).unwrap_or_else(|| program.trim_end_matches(".exe").to_string())
}

/// A button in as few letters as possible.
fn short_button(h: &Hotkey) -> String {
    match h.key.as_str() {
        "" => "?".into(),
        k if k.starts_with("Mouse") && !(h.ctrl || h.alt || h.shift) => match k {
            "Mouse1" => "Left".into(),
            "Mouse2" => "Right".into(),
            "Mouse3" => "Middle".into(),
            _ => format!("Side {}", if k == "Mouse4" { 1 } else { 2 }),
        },
        _ => button_text(h).replace(" + ", "+"),
    }
}

/// A card with a number, for things to do one after the other.
fn step_card(ui: &mut Ui, n: u32, title: &str, sub: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    card(ui, |ui| {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 13.0, ACCENT);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, n, bold(14.0), ON_ACCENT);
            ui.label(RichText::new(title).font(bold(16.0)).color(TEXT));
        });
        if !sub.is_empty() {
            hint(ui, sub);
        }
        ui.add_space(8.0);
        add(ui);
        ui.add_space(10.0);
    });
}

/// Ways to add a game: a known one, a program that is open, or its name.
fn game_menu(ui: &mut Ui, games: &mut Vec<String>, running: &[String], typed: &mut String) -> bool {
    let mut add: Vec<String> = Vec::new();
    let has = |games: &[String], g: &str| games.iter().any(|x| x.eq_ignore_ascii_case(g));
    ui.set_width(270.0);
    hint(ui, "Known games");
    ui.horizontal_wrapped(|ui| {
        for (name, v) in STARTERS.iter().filter(|(_, v)| !v.iter().all(|g| has(games, g))) {
            if ui.button(*name).clicked() {
                add.extend(v.iter().map(|g| g.to_string()));
            }
        }
    });
    ui.separator();
    hint(ui, "Open right now");
    egui::ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
        for n in running.iter().filter(|n| !has(games, n)) {
            if ui.selectable_label(false, n).clicked() {
                add.push(n.clone());
            }
        }
    });
    ui.separator();
    hint(ui, "Or type the program name");
    ui.horizontal(|ui| {
        let resp = ui.add(egui::TextEdit::singleline(typed).hint_text(sys::GAME_EXAMPLE).desired_width(190.0));
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button("Add").clicked() || enter) && !typed.trim().is_empty() {
            add.push(sys::game_name(typed));
            typed.clear();
        }
    });
    add.retain(|g| !has(games, g));
    if add.is_empty() {
        return false;
    }
    games.extend(add);
    ui.close_menu();
    true
}

/// A recorded button in words.
pub(super) fn button_text(h: &Hotkey) -> String {
    let name = match h.key.as_str() {
        "" => return "Not set".into(),
        "Mouse1" => "Left mouse button",
        "Mouse2" => "Right mouse button",
        "Mouse3" => "Middle mouse button",
        "Mouse4" => "Mouse side button 1",
        "Mouse5" => "Mouse side button 2",
        "Alt" if cfg!(target_os = "macos") => "Option",
        _ => return hotkey_text(h),
    };
    hotkey_text(&Hotkey { key: name.into(), ..h.clone() })
}

/// Shows the button and records a new one when clicked.
pub(super) fn button_box(ui: &mut Ui, h: &Hotkey, width: f32) -> bool {
    let color = if h.is_set() { TEXT } else { WARN };
    let b = egui::Button::new(RichText::new(button_text(h)).font(bold(13.5)).color(color)).fill(INPUT).stroke(Stroke::new(1.0_f32, BORDER)).rounding(8.0).min_size(vec2(width, 32.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click, then press the new key or mouse button").clicked()
}

/// Name used in the config file for any key that can be recorded.
fn any_key_name(k: egui::Key) -> Option<String> {
    use egui::Key as K;
    let name = match k {
        K::Space => "Space",
        K::Tab => "Tab",
        K::Enter => "Enter",
        K::Backspace => "Backspace",
        K::Comma => ",",
        K::Period => ".",
        K::Slash => "/",
        K::Semicolon => ";",
        K::Quote => "'",
        K::OpenBracket => "[",
        K::CloseBracket => "]",
        K::Backslash => "\\",
        K::Backtick => "`",
        K::Minus => "-",
        K::Equals => "=",
        _ => return key_name(k),
    };
    Some(name.into())
}

impl Recorder {
    /// The key or mouse button that was just pressed. Esc cancels.
    fn listen(&mut self, ctx: &egui::Context) -> Option<Captured> {
        if !std::mem::replace(&mut self.ready, true) {
            return None;
        }
        let was = self.mods;
        let (now, found) = ctx.input(|i| {
            let with = |key: String, m: egui::Modifiers| Some(Captured::Keys(Hotkey { ctrl: m.ctrl, alt: m.alt, shift: m.shift, key }));
            let m = i.modifiers;
            let found = i.events.iter().find_map(|e| match e {
                egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => Some(Captured::Cancel),
                egui::Event::Key { key, pressed: true, modifiers, .. } => with(any_key_name(*key)?, *modifiers),
                // The window turns these three into something else.
                egui::Event::Copy => with("C".into(), m),
                egui::Event::Cut => with("X".into(), m),
                egui::Event::Paste(_) => with("V".into(), m),
                egui::Event::PointerButton { button, pressed: true, modifiers, .. } => {
                    let name = match button {
                        egui::PointerButton::Primary => "Mouse1",
                        egui::PointerButton::Secondary => "Mouse2",
                        egui::PointerButton::Middle => "Mouse3",
                        egui::PointerButton::Extra1 => "Mouse4",
                        egui::PointerButton::Extra2 => "Mouse5",
                    };
                    with(name.into(), *modifiers)
                }
                _ => None,
            });
            (m, found)
        });
        self.mods = now;
        // Shift, Ctrl or Alt on its own counts when it is let go.
        found.or_else(|| {
            let let_go = |a: bool, b: bool| a && !b;
            let name = if let_go(was.shift, now.shift) {
                "Shift"
            } else if let_go(was.ctrl, now.ctrl) {
                "Ctrl"
            } else if let_go(was.alt, now.alt) {
                "Alt"
            } else {
                return None;
            };
            Some(Captured::Keys(Hotkey::just(name)))
        })
    }
}

impl App {
    pub(super) fn record_button(&mut self, ctx: &egui::Context, what: For) {
        // Otherwise the overlay reacts to the buttons that are pressed now.
        sys::notify(sys::MSG_PAUSE_KEYS);
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        self.rec = Some(Recorder { what, ready: false, mods: egui::Modifiers::NONE });
    }

    pub(super) fn recorder(&mut self, ctx: &egui::Context, changed: &mut bool) {
        let Some(rec) = &mut self.rec else { return };
        let got = rec.listen(ctx);
        let what = rec.what;
        modal(ctx, "recorder", 420.0, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("Press a key or mouse button").font(bold(21.0)).color(TEXT));
                let text = match what {
                    For::Fade(_) => "The crosshair becomes see-through with it.",
                    _ => "Your game still gets it too, so 1, 2 and 3 keep working.",
                };
                ui.label(RichText::new(text).color(MUTED));
                ui.add_space(14.0);
                let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                let t = (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
                ui.painter().circle_filled(r.center(), 20.0 + 8.0 * t, ACCENT_SOFT);
                ui.painter().circle_filled(r.center(), 12.0, ACCENT);
                ui.add_space(10.0);
                ui.label(RichText::new("Combinations such as Shift + 1 work as well. Esc cancels.").size(12.5).color(MUTED));
                ui.add_space(4.0);
            });
        });
        ctx.request_repaint_after(Duration::from_millis(30));
        let Some(got) = got else { return };
        self.rec = None;
        if let Captured::Keys(key) = got {
            self.recorded(what, key);
            *changed = true;
        }
        sys::notify(sys::MSG_RESUME_KEYS);
    }

    fn recorded(&mut self, what: For, key: Hotkey) {
        let (l, i) = match what {
            For::Fade(p) => {
                if let Some(p) = self.cfg.profiles.get_mut(p) {
                    p.fade_key = key;
                }
                return;
            }
            For::Slot(l, i) => (l, Some(i)),
            For::NewSlot(l) => (l, None),
        };
        let crosshair = self.unused_crosshair(l);
        let Some(loadout) = self.cfg.loadouts.get_mut(l) else { return };
        // One button can only show one crosshair.
        let taken = loadout.slots.iter().position(|s| s.key == key).filter(|j| Some(*j) != i);
        let text = button_text(&key);
        match (i, taken) {
            (None, Some(_)) => self.toast(format!("{text} is already in this loadout")),
            (None, None) => loadout.slots.push(Slot { crosshair, key }),
            (Some(i), _) => {
                if let Some(j) = taken {
                    loadout.slots[j].key = Hotkey::none();
                }
                if let Some(s) = loadout.slots.get_mut(i) {
                    s.key = key;
                }
                if taken.is_some() {
                    self.toast(format!("{text} moved here. Its old place needs a new button."));
                }
            }
        }
    }

    /// The first crosshair that this loadout does not have yet.
    fn unused_crosshair(&mut self, l: usize) -> u32 {
        self.cfg.give_ids();
        let used = |id: u32| self.cfg.loadouts.get(l).is_some_and(|l| l.slots.iter().any(|s| s.crosshair == id));
        let p = self.cfg.profiles.iter().find(|p| !used(p.id)).unwrap_or(&self.cfg.profiles[self.cfg.active]);
        p.id
    }

    pub(super) fn new_loadout(&mut self, name: &str, games: &[&str], changed: &mut bool) {
        if self.cfg.loadouts.len() >= MAX_LOADOUTS {
            self.toast("That's the maximum number of loadouts");
            return;
        }
        // Works right away, also before a game is chosen.
        let everywhere = !self.cfg.loadouts.iter().any(|l| l.everywhere);
        self.cfg.loadouts.push(Loadout { name: name.into(), everywhere, games: games.iter().map(|g| g.to_string()).collect(), slots: Vec::new() });
        (self.lo, self.lo_open) = (self.cfg.loadouts.len() - 1, true);
        *changed = true;
    }

    /// Adds the loadout behind a code. False if it is another kind of code.
    pub(super) fn import_loadout(&mut self, changed: &mut bool) -> bool {
        let Some(set) = config::import_loadout(&self.code_text) else { return false };
        if self.cfg.loadouts.len() >= MAX_LOADOUTS {
            self.code_error = "You have the maximum number of loadouts. Delete one first.".into();
            return true;
        }
        let name = set.loadouts.first().map(|l| l.name.clone()).unwrap_or_default();
        self.cfg.adopt(set, true);
        (self.lo, self.lo_open) = (self.cfg.loadouts.len().saturating_sub(1), true);
        self.page = Page::Loadouts;
        self.modal = Modal::None;
        self.code_text.clear();
        self.code_error.clear();
        *changed = true;
        self.toast(format!("Added the loadout \"{name}\" and its crosshairs"));
        true
    }

    fn loadout_starters(&mut self, ui: &mut Ui, changed: &mut bool) {
        let mut pick: Option<(&str, &[&str])> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (name, games) in STARTERS.into_iter().chain([("Another game", &[] as &[&str])]) {
                let b = egui::Button::new(RichText::new(name).font(bold(14.0))).fill(CARD_HI).rounding(9.0).min_size(vec2(120.0, 38.0));
                if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pick = Some((if games.is_empty() { "My loadout" } else { name }, games));
                }
            }
        });
        if let Some((name, games)) = pick {
            self.new_loadout(name, games, changed);
            ui.close_menu();
        }
    }

    fn undo_buttons(&mut self, ui: &mut Ui) {
        if icon_button(ui, "Redo", !self.redo.is_empty(), "Redo (Ctrl+Y)") {
            self.pending_history = Some(History::Redo);
        }
        if icon_button(ui, "Undo", !self.undo.is_empty(), "Undo (Ctrl+Z)") {
            self.pending_history = Some(History::Undo);
        }
    }

    pub(super) fn loadouts_page(&mut self, ui: &mut Ui, changed: &mut bool) {
        if self.lo_open && self.lo < self.cfg.loadouts.len() {
            return self.loadout_open(ui, changed);
        }
        self.lo_open = false;
        let any = !self.cfg.loadouts.is_empty();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Loadouts").font(bold(24.0)).color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if any {
                    let b = egui::Button::new(RichText::new("+  New loadout").color(ON_ACCENT).font(bold(14.0))).fill(ACCENT).stroke(Stroke::NONE).rounding(8.0).min_size(vec2(0.0, 30.0));
                    egui::menu::menu_custom_button(ui, b, |ui| {
                        ui.set_width(270.0);
                        hint(ui, "For which game?");
                        self.loadout_starters(ui, changed);
                    });
                }
                self.undo_buttons(ui);
            });
        });
        hint(ui, "Press a key in your game and your crosshair changes. For example 1 for your rifle and 2 for your sniper.");
        ui.add_space(6.0);
        egui::ScrollArea::vertical().id_salt("loadouts").auto_shrink([false, false]).show(ui, |ui| {
            if any {
                for i in 0..self.cfg.loadouts.len() {
                    if self.loadout_tile(ui, i) {
                        (self.lo, self.lo_open) = (i, true);
                    }
                }
            } else {
                part_card(ui, "Make your first loadout", "Which game is it for?", |ui| {
                    ui.add_space(6.0);
                    self.loadout_starters(ui, changed);
                    ui.add_space(8.0);
                });
            }
            self.loadout_code(ui, changed);
            ui.add_space(16.0);
        });
    }

    /// One loadout in the list: its name, when it is on, and what it does.
    fn loadout_tile(&mut self, ui: &mut Ui, i: usize) -> bool {
        const SHOWN: usize = 6;
        ui.add_space(8.0);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::click());
        if !ui.is_rect_visible(r) {
            return false;
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click to open");
        let l = self.cfg.loadouts[i].clone();
        let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        painter.rect(r.shrink(0.5), 12.0, if resp.hovered() { CARD_HI } else { CARD }, Stroke::new(1.0_f32, if resp.hovered() { ACCENT } else { BORDER }));
        let name = if l.name.trim().is_empty() { "No name" } else { &l.name };
        let text = painter.with_clip_rect(Rect::from_min_max(r.min, pos2(r.left() + 300.0, r.bottom())).intersect(ui.clip_rect()));
        text.text(r.left_top() + vec2(18.0, 24.0), Align2::LEFT_TOP, name, bold(18.0), TEXT);
        let (when, ok) = self.when_on(&l);
        text.circle_filled(r.left_top() + vec2(22.0, 61.0), 4.0, if ok { ACCENT } else { WARN });
        text.text(r.left_top() + vec2(33.0, 61.0), Align2::LEFT_CENTER, when, FontId::proportional(13.0), if ok { SOFT_TEXT } else { WARN });

        // Its buttons, each above its crosshair.
        let mut x = r.left() + 316.0;
        if l.slots.is_empty() {
            painter.text(pos2(x, r.center().y), Align2::LEFT_CENTER, "No buttons yet", FontId::proportional(13.0), MUTED);
        }
        let room = (((r.right() - 60.0 - x) / 62.0) as usize).clamp(1, SHOWN);
        for s in l.slots.iter().take(room) {
            let cap = Rect::from_min_size(pos2(x, r.top() + 12.0), vec2(54.0, 20.0));
            painter.rect(cap, 5.0, INPUT, Stroke::new(1.0_f32, BORDER));
            painter.with_clip_rect(cap.intersect(ui.clip_rect())).text(cap.center(), Align2::CENTER_CENTER, short_button(&s.key), bold(11.5), TEXT);
            let pic = Rect::from_min_size(pos2(x + 4.0, r.top() + 36.0), vec2(46.0, 44.0));
            painter.rect_filled(pic, 8.0, PICTURE);
            if let Some(p) = self.cfg.profiles.iter().find(|p| p.id == s.crosshair).cloned() {
                let (tex, size) = self.thumb(ui.ctx(), &p);
                draw_thumb(&painter.with_clip_rect(pic.intersect(ui.clip_rect())), pic, tex, size);
            }
            x += 62.0;
        }
        if l.slots.len() > room {
            painter.text(pos2(x, r.center().y), Align2::LEFT_CENTER, format!("+{}", l.slots.len() - room), bold(13.0), MUTED);
        }
        painter.text(r.right_center() - vec2(20.0, 0.0), Align2::CENTER_CENTER, "→", bold(17.0), MUTED);
        resp.clicked()
    }

    /// When a loadout is on, in words, and whether that works.
    fn when_on(&self, l: &Loadout) -> (String, bool) {
        if l.everywhere {
            return ("On everywhere".into(), true);
        }
        match &l.games[..] {
            [] => ("Not on yet: choose a game".into(), false),
            _ if !self.cfg.auto_switch => ("Switching per game is off".into(), false),
            [g] => (format!("On in {}", game_text(g)), true),
            [g, rest @ ..] if rest.iter().all(|r| game_text(r) == game_text(g)) => (format!("On in {}", game_text(g)), true),
            [g, rest @ ..] => (format!("On in {} and {} more", game_text(g), rest.len()), true),
        }
    }

    fn loadout_code(&mut self, ui: &mut Ui, changed: &mut bool) {
        part_card(ui, "Got a code from a friend?", "Adds the loadout and all of its crosshairs.", |ui| {
            ui.add_space(4.0);
            let mut add = false;
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 80.0).max(200.0);
                let resp = ui.add(egui::TextEdit::singleline(&mut self.code_text).hint_text("XL1:...").desired_width(w));
                if resp.changed() {
                    self.code_error.clear();
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                add = (primary(ui, "Add") || enter) && !self.code_text.trim().is_empty();
            });
            if add {
                self.import_code(changed);
            }
            if !self.code_error.is_empty() {
                ui.label(RichText::new(&self.code_error).size(12.5).color(DANGER));
            }
            ui.add_space(4.0);
        });
    }

    /// One loadout: its buttons, and when it is on.
    fn loadout_open(&mut self, ui: &mut Ui, changed: &mut bool) {
        let li = self.lo;
        let (mut share, mut copy, mut delete) = (false, false, false);
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("←  All loadouts").min_size(vec2(0.0, 30.0))).clicked() {
                self.lo_open = false;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                delete = ui.add(egui::Button::new(RichText::new("Delete").color(DANGER)).min_size(vec2(0.0, 30.0))).clicked();
                copy = ui.add(egui::Button::new("Duplicate").min_size(vec2(0.0, 30.0))).clicked();
                self.undo_buttons(ui);
                share = primary(ui, "Share");
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let name = &mut self.cfg.loadouts[li].name;
            *changed |= ui.add(egui::TextEdit::singleline(name).font(bold(24.0)).frame(false).desired_width(340.0).hint_text("Name your loadout")).on_hover_text("Click to rename").changed();
            let (when, ok) = self.when_on(&self.cfg.loadouts[li]);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ok {
                    pill(ui, &when);
                } else {
                    ui.label(RichText::new(when).font(bold(13.0)).color(WARN));
                }
            });
        });

        let mut record = None;
        egui::ScrollArea::vertical().id_salt(("loadout", li)).auto_shrink([false, false]).show(ui, |ui| {
            record = self.loadout_buttons(ui, changed);
            self.loadout_when(ui, changed);
            if let Some(note) = sys::button_note() {
                ui.add_space(8.0);
                hint(ui, note);
            }
            ui.add_space(16.0);
        });

        if let Some(what) = record {
            self.record_button(ui.ctx(), what);
        }
        if share {
            let l = &self.cfg.loadouts[li];
            ui.ctx().copy_text(config::export_loadout(l, &self.cfg.profiles));
            let picture = self.cfg.profiles.iter().any(|p| p.use_image && !p.custom && l.slots.iter().any(|s| s.crosshair == p.id));
            self.toast(if picture { "Code copied. PNG pictures are not in it." } else { "Code copied. Your friend pastes it under Loadouts." });
        }
        if copy && self.cfg.loadouts.len() < MAX_LOADOUTS {
            let l = &self.cfg.loadouts[li];
            let l = Loadout { name: format!("{} copy", l.name), everywhere: false, games: Vec::new(), slots: l.slots.clone() };
            self.cfg.loadouts.insert(li + 1, l);
            self.lo = li + 1;
            *changed = true;
        }
        if delete {
            let name = self.cfg.loadouts.remove(li).name;
            self.lo_open = false;
            *changed = true;
            self.toast(format!("Deleted \"{name}\". Changed your mind? Press Undo."));
        }
    }

    /// Step 1: a tile per button with the crosshair it shows.
    fn loadout_buttons(&mut self, ui: &mut Ui, changed: &mut bool) -> Option<For> {
        let li = self.lo;
        let thumbs: Vec<_> = {
            let ctx = ui.ctx().clone();
            let shown: Vec<Option<Profile>> = self.cfg.loadouts[li].slots.iter().map(|s| self.cfg.profiles.iter().find(|p| p.id == s.crosshair && p.id != 0).cloned()).collect();
            shown.into_iter().map(|p| p.map(|p| (self.thumb(&ctx, &p), p.name))).collect()
        };
        let (mut record, mut edit, mut remove) = (None, None, None);
        let (profiles, l) = (&self.cfg.profiles, &mut self.cfg.loadouts[li]);
        step_card(ui, 1, "Which key shows which crosshair?", "Click a key to change it. Your game still gets every key press.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                for (i, (s, thumb)) in l.slots.iter_mut().zip(&thumbs).enumerate() {
                    let (r, _) = ui.allocate_exact_size(TILE, Sense::hover());
                    ui.painter().rect(r.shrink(0.5), 11.0, INPUT, Stroke::new(1.0_f32, BORDER));
                    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(9.0)).layout(Layout::top_down(Align::Center)).id_salt(("tile", i)));
                    ui.spacing_mut().item_spacing.y = 7.0;
                    let w = TILE.x - 18.0;
                    let color = if s.key.is_set() { TEXT } else { WARN };
                    let key = egui::Button::new(RichText::new(button_text(&s.key).replace("Mouse side", "Side")).font(bold(13.5)).color(color)).fill(CARD_HI).rounding(8.0).min_size(vec2(w, 30.0)).truncate();
                    if ui.add(key).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click, then press the new key or mouse button").clicked() {
                        record = Some(For::Slot(li, i));
                    }
                    let (pic, _) = ui.allocate_exact_size(vec2(w, 74.0), Sense::hover());
                    ui.painter().rect_filled(pic, 8.0, PICTURE);
                    if let Some(((tex, size), _)) = thumb {
                        draw_thumb(&ui.painter().with_clip_rect(pic.intersect(ui.clip_rect())), pic, *tex, *size);
                    }
                    let name = match thumb {
                        Some((_, name)) => RichText::new(name),
                        None => RichText::new("Choose one").color(WARN),
                    };
                    egui::ComboBox::from_id_salt(("slot", i)).width(w).height(320.0).truncate().selected_text(name).show_ui(&mut ui, |ui| {
                        for p in profiles {
                            *changed |= ui.selectable_value(&mut s.crosshair, p.id, &p.name).changed();
                        }
                    });
                    ui.columns(2, |c| {
                        let small = |t: &str| egui::Button::new(RichText::new(t).size(12.5)).frame(false);
                        c[0].vertical_centered(|ui| {
                            if ui.add_enabled(thumb.is_some(), small("Edit")).on_hover_text("Open this crosshair in the editor").clicked() {
                                edit = Some(s.crosshair);
                            }
                        });
                        c[1].vertical_centered(|ui| {
                            if ui.add(small("Remove")).clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                }
                if l.slots.len() < MAX_SLOTS {
                    let (r, resp) = ui.allocate_exact_size(TILE, Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    ui.painter().rect(r.shrink(0.5), 11.0, if resp.hovered() { ACCENT_SOFT } else { Color32::TRANSPARENT }, Stroke::new(1.0_f32, ACCENT));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "+  Add a button", bold(14.0), ACCENT);
                    if resp.clicked() {
                        record = Some(For::NewSlot(li));
                    }
                }
            });
        });
        if let Some(i) = remove {
            self.cfg.loadouts[li].slots.remove(i);
            *changed = true;
        }
        if let Some(i) = edit.and_then(|id| self.cfg.profiles.iter().position(|p| p.id == id)) {
            self.sel = i;
            self.open_editor();
            self.ed_back = Page::Loadouts;
        }
        record
    }

    /// Step 2: in which games it is on.
    fn loadout_when(&mut self, ui: &mut Ui, changed: &mut bool) {
        let li = self.lo;
        let mut all = self.cfg.loadouts[li].everywhere;
        let mut turn_on = false;
        let auto = self.cfg.auto_switch;
        let (running, typed) = (&mut self.running, &mut self.new_game);
        let games = &mut self.cfg.loadouts[li].games;
        step_card(ui, 2, "When is it on?", "", |ui| {
            *changed |= seg(ui, &mut all, &[(false, "Only in my games"), (true, "Everywhere")]);
            ui.add_space(8.0);
            if all {
                hint(ui, "It works in every program. Only one loadout can be on everywhere. A loadout for a game goes first in that game.");
                return;
            }
            if !auto {
                banner(ui, true, "Switching per game is turned off, so these games do nothing.", |ui| turn_on = primary(ui, "Turn on"));
                ui.add_space(8.0);
            }
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (i, g) in games.iter().enumerate() {
                    let b = egui::Button::new(RichText::new(format!("{}   ×", game_text(g))).size(13.5)).fill(CARD_HI).rounding(9.0).min_size(vec2(0.0, 34.0));
                    if ui.add(b).on_hover_text(format!("{g}\nClick to remove it")).clicked() {
                        remove = Some(i);
                    }
                }
                let b = egui::Button::new(RichText::new("+  Add a game").font(bold(13.5)).color(ACCENT)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32, ACCENT)).rounding(9.0).min_size(vec2(0.0, 34.0));
                let menu = egui::menu::menu_custom_button(ui, b, |ui| *changed |= game_menu(ui, games, running, typed));
                if menu.response.clicked() {
                    *running = sys::running_apps();
                }
            });
            if let Some(i) = remove {
                games.remove(i);
                *changed = true;
            }
        });
        if turn_on {
            self.cfg.auto_switch = true;
            *changed = true;
        }
        if all != self.cfg.loadouts[li].everywhere {
            self.cfg.loadouts.iter_mut().enumerate().for_each(|(i, l)| l.everywhere = all && i == li);
            *changed = true;
        }
    }

    // ------------------------------------------------------------ what's new

    pub(super) fn news(&mut self, ctx: &egui::Context, changed: &mut bool) {
        let (mut close, mut try_it) = (false, false);
        close |= modal(ctx, "news", 560.0, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new((self.logo.id(), vec2(44.0, 44.0))));
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("New in {APP_NAME}")).font(bold(22.0)).color(TEXT));
                    ui.label(RichText::new("Three things to try today.").color(MUTED));
                });
            });
            ui.add_space(12.0);
            news_item(ui, "Change every part on its own", "Pick any arm, ring or dot of a crosshair and give it its own size, color and place. Also for the ones from the Explorer, right in the Shape and Color tabs. Want them to change together? Turn that on with one switch.", |p, c| {
                for k in 0..8 {
                    let d = xh::art::polar(1.0, k as f32 * 45.0);
                    let (d, one) = (vec2(d.x, d.y), k == 7);
                    let (from, to, color) = if one { (14.0, 36.0, WARN) } else { (9.0, 25.0, ACCENT) };
                    p.line_segment([c + d * from, c + d * to], Stroke::new(3.0_f32, color));
                }
            });
            ui.add_space(10.0);
            news_item(ui, "Loadouts are clearer", "Two steps: choose which key shows which crosshair, and choose your game. You see all your loadouts and their crosshairs at once.", |p, c| {
                for (i, part) in [Part::Cross, Part::Dot, Part::Circle].into_iter().enumerate() {
                    let x = c + vec2((i as f32 - 1.0) * 38.0, 0.0);
                    draw_part_icon(p, x + vec2(0.0, 16.0), part, ACCENT);
                    p.rect(Rect::from_center_size(x - vec2(0.0, 19.0), vec2(24.0, 22.0)), 5.0, CARD_HI, Stroke::new(1.0_f32, MUTED));
                    p.text(x - vec2(0.0, 19.0), Align2::CENTER_CENTER, i + 1, bold(13.0), TEXT);
                }
            });
            ui.add_space(10.0);
            news_item(ui, "See-through while you aim", "Hold your right mouse button and the crosshair fades, so you can see your target. This is now on by itself. Choose another button, how much stays visible, or turn it off in the Color tab.", |p, c| {
                draw_part_icon(p, c - vec2(30.0, 0.0), Part::Cross, ACCENT);
                p.text(c, Align2::CENTER_CENTER, "→", bold(18.0), MUTED);
                draw_part_icon(p, c + vec2(30.0, 0.0), Part::Cross, ACCENT.gamma_multiply(0.25));
            });
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                try_it = primary(ui, "Make a loadout");
                close |= ui.button("Got it").clicked();
            });
        });
        if close || try_it {
            if self.cfg.news_seen < NEWS {
                self.cfg.news_seen = NEWS;
                *changed = true;
            }
            self.modal = if std::mem::take(&mut self.ask_shortcuts) { Modal::Shortcuts } else { Modal::None };
        }
        if try_it {
            self.page = Page::Loadouts;
        }
    }
}

fn news_item(ui: &mut Ui, title: &str, text: &str, draw: impl FnOnce(&egui::Painter, Pos2)) {
    egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).rounding(12.0).inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(132.0, 84.0), Sense::hover());
            ui.painter().rect_filled(r, 10.0, INPUT);
            draw(&ui.painter().with_clip_rect(r), r.center());
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).font(bold(16.0)).color(TEXT));
                ui.add(egui::Label::new(RichText::new(text).size(13.5).color(SOFT_TEXT)).wrap());
            });
        });
    });
}

/// The programs a crosshair or loadout belongs to, and ways to add one.
pub(super) fn games_cards(ui: &mut Ui, title: &str, games: &mut Vec<String>, running: &mut Vec<String>, typed: &mut String) -> bool {
    let mut changed = false;
    let mut remove = None;
    part_card(ui, title, "", |ui| {
        if games.is_empty() {
            row(ui, "No games yet", "Add one below", |_| {});
        }
        for (i, g) in games.iter().enumerate() {
            row(ui, g, "", |ui| {
                if ui.button("Remove").clicked() {
                    remove = Some(i);
                }
            });
        }
    });
    part_card(ui, "Add a game", "", |ui| {
        row(ui, "Pick an open program", "Start your game first, then pick it here", |ui| {
            if ui.button("Refresh").on_hover_text("Update the list of open programs").clicked() {
                *running = sys::running_apps();
            }
            egui::ComboBox::from_id_salt("running").width(200.0).selected_text("Choose...").show_ui(ui, |ui| {
                if running.is_empty() {
                    ui.label("No open programs found");
                }
                for n in running.iter() {
                    if ui.selectable_label(false, n).clicked() && !games.iter().any(|g| g.eq_ignore_ascii_case(n)) {
                        games.push(n.clone());
                        changed = true;
                    }
                }
            });
        });
        row(ui, "Or type the program name", &format!("For example {}", sys::GAME_EXAMPLE), |ui| {
            let can_add = !typed.trim().is_empty();
            let add = ui.add_enabled(can_add, egui::Button::new("Add")).clicked();
            let resp = ui.add(egui::TextEdit::singleline(typed).hint_text(sys::GAME_EXAMPLE).desired_width(170.0));
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (add || enter) && can_add {
                let name = sys::game_name(typed);
                if !games.iter().any(|g| g.eq_ignore_ascii_case(&name)) {
                    games.push(name);
                    changed = true;
                }
                typed.clear();
            }
        });
    });
    if let Some(i) = remove {
        games.remove(i);
        changed = true;
    }
    changed
}
