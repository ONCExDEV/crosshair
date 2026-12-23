//! What the overlay should show. Shared by the Linux and macOS overlays; the
//! Windows one has its own copy of this in `daemon.rs`.

use crate::config::{Config, Profile};
use crate::live::Live;
use crate::sys::MonitorInfo;

pub struct State {
    pub cfg: Config,
    /// The crosshair is being moved with the mouse or arrow keys.
    pub moving: bool,
    /// Profile matched by the foreground game, if any.
    pub game: Option<usize>,
    /// Profile picked by hotkey/tray; cleared on the next foreground change.
    pub manual: Option<usize>,
    /// See-through and loadout buttons.
    pub live: Live,
    /// The settings window is recording a button.
    pub paused: bool,
}

impl State {
    pub fn load() -> Self {
        if !crate::config::path().exists() {
            let _ = Config::default().save();
        }
        Self { cfg: Config::load(), moving: false, game: None, manual: None, live: Live::default(), paused: false }
    }

    pub fn displayed(&self) -> usize {
        let auto = if self.cfg.auto_switch { self.game } else { None };
        self.manual.or(self.live.crosshair(&self.cfg)).or(auto).unwrap_or(self.cfg.active).min(self.cfg.profiles.len() - 1)
    }

    pub fn profile(&self) -> &Profile {
        &self.cfg.profiles[self.displayed()]
    }

    pub fn visible(&self) -> bool {
        self.moving || (self.cfg.enabled && (!self.cfg.hide_outside_games || self.game.is_some() || self.live.in_game()))
    }

    /// Is there a button to look at right now?
    pub fn wants_buttons(&self) -> bool {
        self.visible() && !self.moving && !self.paused && self.live.wants(&self.cfg, self.profile())
    }

    /// Looks at the recorded buttons. True when the picture has to change.
    pub fn look_at_buttons(&mut self, down: &dyn Fn(&str) -> bool) -> bool {
        let picked = self.live.look_at_slots(&self.cfg, down);
        if picked {
            self.manual = None;
        }
        let i = self.displayed();
        self.live.look_at_fade(&self.cfg.profiles[i], down) || picked
    }

    /// How much of the crosshair is left while it is see-through.
    pub fn strength(&self) -> f32 {
        if self.moving { 1.0 } else { self.live.strength(self.profile()) }
    }

    pub fn pause(&mut self, on: bool) {
        self.paused = on;
        // The button that was just recorded may still be down.
        self.live.start_over(&self.cfg);
    }

    pub fn reload(&mut self) {
        self.cfg = Config::load();
        self.manual = None;
        self.live.start_over(&self.cfg);
    }

    /// Show or hide the crosshair and remember the choice for the next start.
    /// The file is read first, so a change made in the window is never lost.
    pub fn toggle(&mut self) {
        let was = self.cfg.enabled;
        self.cfg = Config::load();
        self.cfg.enabled = !was;
        let _ = self.cfg.save();
    }

    pub fn pick(&mut self, i: usize) {
        self.cfg = Config::load();
        if i < self.cfg.profiles.len() {
            self.cfg.active = i;
            self.manual = Some(i);
            let _ = self.cfg.save();
        }
    }

    pub fn next(&mut self) {
        self.pick((self.displayed() + 1) % self.cfg.profiles.len());
    }

    /// Does anything depend on which program is in front?
    pub fn needs_front(&self) -> bool {
        self.cfg.hide_outside_games || (self.cfg.auto_switch && self.cfg.has_games())
    }

    pub fn front_changed(&mut self, name: Option<String>) {
        let name = name.filter(|_| self.needs_front());
        self.game = name.as_ref().and_then(|n| self.cfg.game_profile(n));
        self.live.set_front(&self.cfg, name.as_deref());
        self.manual = None;
    }

    /// Where the middle of the crosshair goes.
    pub fn center(&self, mons: &[MonitorInfo]) -> (i32, i32) {
        let p = self.profile();
        let m = mons.get(p.monitor as usize).unwrap_or(&mons[0]);
        (m.cx() + p.offset_x, m.cy() + p.offset_y)
    }

    /// Keeps the place it was moved to.
    pub fn save_center(&mut self, (x, y): (i32, i32), mons: &[MonitorInfo]) {
        self.cfg = Config::load();
        let inside = |m: &MonitorInfo| x >= m.left && x < m.right && y >= m.top && y < m.bottom;
        let i = mons.iter().position(inside).unwrap_or(0);
        let d = self.displayed();
        let p = &mut self.cfg.profiles[d];
        p.monitor = i as u32;
        p.offset_x = x - mons[i].cx();
        p.offset_y = y - mons[i].cy();
        let _ = self.cfg.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State { cfg: Config::default(), moving: false, game: None, manual: None, live: Live::default(), paused: false }
    }

    #[test]
    fn a_loadout_goes_before_the_games_tab() {
        use crate::config::{Hotkey, Loadout, Slot};
        let mut s = state();
        s.cfg.sanitize();
        s.cfg.hide_outside_games = true;
        let slots = [3, 4].map(|i| Slot { crosshair: s.cfg.profiles[i].id, key: Hotkey::just(["1", "2"][i - 3]) }).to_vec();
        s.cfg.loadouts.push(Loadout { games: vec!["cs2".into()], slots, ..Loadout::default() });
        s.front_changed(Some("firefox".into()));
        assert!(!s.visible() && !s.wants_buttons());
        s.front_changed(Some("cs2.exe".into()));
        assert_eq!((s.displayed(), s.visible(), s.wants_buttons()), (3, true, true));
        s.look_at_buttons(&|_| false);
        assert!(s.look_at_buttons(&|k| k == "2"));
        assert_eq!(s.displayed(), 4);
        s.manual = Some(0);
        assert_eq!(s.displayed(), 0, "picked by hand");
        s.look_at_buttons(&|_| false);
        s.look_at_buttons(&|k| k == "1");
        assert_eq!(s.displayed(), 3);
    }

    #[test]
    fn games_switch_and_hide_the_crosshair() {
        let mut s = state();
        s.cfg.profiles[2].games.push("cs2.exe".into());
        s.front_changed(Some("cs2".into()));
        assert_eq!(s.displayed(), 2, "the Linux name of the same game");
        s.front_changed(Some("firefox".into()));
        assert_eq!((s.displayed(), s.visible()), (0, true));
        s.cfg.hide_outside_games = true;
        assert!(!s.visible());
        s.front_changed(Some("CS2.exe".into()));
        assert!(s.visible());
    }

    #[test]
    fn the_middle_of_each_screen() {
        let mut s = state();
        let mons = [(0, 2560, 1440), (2560, 1920, 1080)].map(|(left, w, h)| MonitorInfo { left, top: 0, right: left + w, bottom: h, primary: left == 0 });
        assert_eq!(s.center(&mons), (1280, 720));
        s.cfg.profiles[0].monitor = 1;
        s.cfg.profiles[0].offset_y = -10;
        assert_eq!(s.center(&mons), (3520, 530));
        s.cfg.profiles[0].monitor = 7;
        assert_eq!(s.center(&mons), (1280, 710), "a screen that is gone");
    }
}
