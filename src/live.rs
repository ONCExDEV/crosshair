//! What the recorded buttons do while you play: make the crosshair
//! see-through, and switch crosshairs with a loadout. Shared by the overlays
//! of all three systems.
//!
//! Buttons are only looked at, never taken: the game still gets every press.
//! An overlay asks for this a few dozen times per second, and only while
//! `wants` says there is something to look for.

use crate::config::{Config, Profile};

/// How often the overlay looks at the recorded buttons, in milliseconds.
pub const INTERVAL: u32 = 12;

#[derive(Default)]
pub struct Live {
    /// Loadout that belongs to the game in front.
    game: Option<usize>,
    /// Loadout the fields below belong to.
    current: Option<usize>,
    /// The button of that loadout that was pressed last.
    slot: Option<usize>,
    /// Which buttons were down the last time. Empty: not looked yet.
    was: Vec<bool>,
    faded: bool,
    fade_was: bool,
    /// Crosshair the fade belongs to.
    fade_of: u32,
}

impl Live {
    /// Another program came to the front.
    pub fn set_front(&mut self, cfg: &Config, program: Option<&str>) {
        self.game = program.and_then(|p| cfg.game_loadout(p));
        if self.current != self.loadout(cfg) {
            self.start_over(cfg);
        }
    }

    /// The settings changed.
    pub fn start_over(&mut self, cfg: &Config) {
        self.game = self.game.filter(|i| *i < cfg.loadouts.len());
        *self = Self { game: self.game, current: self.loadout(cfg), ..Self::default() };
    }

    /// Is a game of one of the loadouts in front?
    pub fn in_game(&self) -> bool {
        self.game.is_some()
    }

    fn by_game(&self, cfg: &Config) -> Option<usize> {
        self.game.filter(|_| cfg.auto_switch)
    }

    fn loadout(&self, cfg: &Config) -> Option<usize> {
        self.by_game(cfg).or_else(|| cfg.loadouts.iter().position(|l| l.everywhere))
    }

    /// The crosshair the loadout asks for. In its own game a loadout starts
    /// with its first crosshair; elsewhere it waits for a button.
    pub fn crosshair(&self, cfg: &Config) -> Option<usize> {
        let slots = &cfg.loadouts.get(self.loadout(cfg)?)?.slots;
        let find = |id: u32| cfg.profiles.iter().position(|p| p.id == id && id != 0);
        match self.slot {
            Some(i) => find(slots.get(i)?.crosshair),
            None if self.by_game(cfg).is_some() => slots.iter().find_map(|s| find(s.crosshair)),
            None => None,
        }
    }

    /// Is there any button to look at?
    pub fn wants(&self, cfg: &Config, shown: &Profile) -> bool {
        let slots = self.loadout(cfg).and_then(|i| cfg.loadouts.get(i)).map(|l| l.slots.as_slice()).unwrap_or_default();
        (shown.fade && shown.fade_key.is_set()) || slots.iter().any(|s| s.key.is_set() && s.crosshair != 0)
    }

    /// Looks at the buttons of the loadout. True when one was just pressed.
    pub fn look_at_slots(&mut self, cfg: &Config, down: &dyn Fn(&str) -> bool) -> bool {
        let Some(l) = self.loadout(cfg).and_then(|i| cfg.loadouts.get(i)) else { return false };
        let now: Vec<bool> = l.slots.iter().map(|s| s.crosshair != 0 && s.key.held(down)).collect();
        // The first time, a button that is already down does not count.
        let new = |i: usize| now[i] && self.was.get(i) == Some(&false);
        // Shift + 1 goes before 1. With the same number of keys, the first wins.
        let pressed = (0..now.len()).filter(|i| new(*i)).min_by_key(|i| std::cmp::Reverse(l.slots[*i].key.modifiers()));
        self.was = now;
        if pressed.is_some() {
            self.slot = pressed;
        }
        pressed.is_some()
    }

    /// Looks at the see-through button of the crosshair on screen. True when
    /// it has to be drawn again.
    pub fn look_at_fade(&mut self, shown: &Profile, down: &dyn Fn(&str) -> bool) -> bool {
        let before = self.faded;
        if self.fade_of != shown.id {
            (self.fade_of, self.fade_was, self.faded) = (shown.id, true, false);
        }
        let held = shown.fade && shown.fade_key.held(down);
        if !shown.fade || !shown.fade_switch {
            self.faded = held;
        } else if held && !self.fade_was {
            self.faded = !self.faded;
        }
        self.fade_was = held;
        self.faded != before
    }

    /// How much of the crosshair is left right now, 1 is all of it.
    pub fn strength(&self, shown: &Profile) -> f32 {
        if self.faded && shown.fade && self.fade_of == shown.id { shown.fade_to } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Hotkey, Loadout, Slot};

    fn config() -> Config {
        let mut c = Config::default();
        c.sanitize();
        let slot = |key: Hotkey, i: usize| Slot { key, crosshair: c.profiles[i].id };
        let slots = vec![slot(Hotkey::just("1"), 3), slot(Hotkey::just("2"), 1), slot(Hotkey { shift: true, ..Hotkey::just("2") }, 4)];
        c.loadouts = vec![Loadout { name: "Fortnite".into(), games: vec!["fn.exe".into()], slots, everywhere: false }];
        c
    }

    fn press(l: &mut Live, c: &Config, keys: &[&str]) -> bool {
        l.look_at_slots(c, &|_| false);
        l.look_at_slots(c, &|k| keys.contains(&k))
    }

    #[test]
    fn a_loadout_works_in_its_own_game() {
        let (c, mut l) = (config(), Live::default());
        l.set_front(&c, Some("firefox"));
        assert_eq!((l.crosshair(&c), l.in_game(), press(&mut l, &c, &["1"])), (None, false, false));
        l.set_front(&c, Some("FN.exe"));
        assert_eq!((l.crosshair(&c), l.in_game()), (Some(3), true), "starts with the first one");
        assert!(press(&mut l, &c, &["2"]));
        assert_eq!(l.crosshair(&c), Some(1));
        assert!(press(&mut l, &c, &["2", "Shift"]), "the longer shortcut goes first");
        assert_eq!(l.crosshair(&c), Some(4));
        assert!(press(&mut l, &c, &["1", "Shift"]), "running with Shift does not get in the way");
        assert_eq!(l.crosshair(&c), Some(3));
        l.set_front(&c, Some("firefox"));
        assert_eq!(l.crosshair(&c), None);
    }

    #[test]
    fn everywhere_waits_for_a_button() {
        let (mut c, mut l) = (config(), Live::default());
        c.loadouts[0].everywhere = true;
        l.set_front(&c, Some("firefox"));
        assert_eq!(l.crosshair(&c), None);
        assert!(!l.look_at_slots(&c, &|k| k == "2"), "already down when it started");
        assert!(press(&mut l, &c, &["2"]));
        assert_eq!(l.crosshair(&c), Some(1));
        c.loadouts.clear();
        assert_eq!(l.crosshair(&c), None, "a loadout that is gone");
        l.start_over(&c);
        assert!(!press(&mut l, &c, &["2"]));
    }

    #[test]
    fn see_through_by_holding_or_switching() {
        let (mut c, mut l) = (config(), Live::default());
        let p = &mut c.profiles[0];
        p.fade = false;
        assert!(!l.look_at_fade(p, &|_| true), "turned off");
        (p.fade, p.fade_to) = (true, 0.25);
        let right = |k: &str| k == "Mouse2";
        l.look_at_fade(p, &|_| false);
        assert!(l.look_at_fade(p, &right));
        assert_eq!(l.strength(p), 0.25);
        assert!(!l.look_at_fade(p, &right), "nothing new");
        assert!(l.look_at_fade(p, &|_| false));
        assert_eq!(l.strength(p), 1.0);
        p.fade_switch = true;
        assert!(l.look_at_fade(p, &right));
        assert!(!l.look_at_fade(p, &|_| false), "stays after letting go");
        assert_eq!(l.strength(p), 0.25);
        assert!(l.look_at_fade(p, &right));
        assert_eq!(l.strength(p), 1.0);
    }

    #[test]
    fn nothing_to_do_means_nothing_to_look_at() {
        let (mut c, mut l) = (config(), Live::default());
        assert!(l.wants(&c, &c.profiles[0]), "see-through is on by default");
        c.profiles.iter_mut().for_each(|p| p.fade = false);
        assert!(!l.wants(&c, &c.profiles[0]));
        c.profiles[0].fade = true;
        assert!(l.wants(&c, &c.profiles[0]));
        l.set_front(&c, Some("fn"));
        assert!(l.wants(&c, &c.profiles[1]));
    }
}
