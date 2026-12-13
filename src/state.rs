//! What the overlay should show. Shared by the Linux and macOS overlays; the
//! Windows one has its own copy of this in `daemon.rs`.

use crate::config::{Config, Profile};
use crate::sys::MonitorInfo;

pub struct State {
    pub cfg: Config,
    /// The crosshair is being moved with the mouse or arrow keys.
    pub moving: bool,
    /// Profile matched by the foreground game, if any.
    pub game: Option<usize>,
    /// Profile picked by hotkey/tray; cleared on the next foreground change.
    pub manual: Option<usize>,
}

impl State {
    pub fn load() -> Self {
        if !crate::config::path().exists() {
            let _ = Config::default().save();
        }
        Self { cfg: Config::load(), moving: false, game: None, manual: None }
    }

    pub fn displayed(&self) -> usize {
        let auto = if self.cfg.auto_switch { self.game } else { None };
        self.manual.or(auto).unwrap_or(self.cfg.active).min(self.cfg.profiles.len() - 1)
    }

    pub fn profile(&self) -> &Profile {
        &self.cfg.profiles[self.displayed()]
    }

    pub fn visible(&self) -> bool {
        self.moving || (self.cfg.enabled && (!self.cfg.hide_outside_games || self.game.is_some()))
    }

    pub fn reload(&mut self) {
        self.cfg = Config::load();
        self.manual = None;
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
        self.game = name.filter(|_| self.needs_front()).and_then(|n| self.cfg.game_profile(&n));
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
        State { cfg: Config::default(), moving: false, game: None, manual: None }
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
