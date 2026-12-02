//! Import of Valorant crosshair codes, such as `0;P;c;5;h;0;0l;4;0o;2;0a;1;1b;0`.
//!
//! A code is a list of `key;value` pairs. Only the primary crosshair (`P`)
//! is used. Keys that are left out have Valorant's default value. Pinpoint
//! has one set of lines, so the inner lines are used and the outer lines only
//! when the inner ones are off. Values are in pixels, the same as Pinpoint.

use std::collections::HashMap;

use crate::config::Profile;

/// Valorant's built-in colors, by index.
const COLORS: [[u8; 3]; 8] = [
    [255, 255, 255], // white
    [0, 255, 0],     // green
    [127, 255, 0],   // yellowish green
    [223, 255, 0],   // greenish yellow
    [255, 255, 0],   // yellow
    [0, 255, 255],   // cyan
    [255, 0, 255],   // pink
    [255, 0, 0],     // red
];

fn hex_color(s: &str) -> Option<[u8; 4]> {
    let s = s.trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

pub fn import(code: &str) -> Option<Profile> {
    let code = code.trim().trim_end_matches(';');
    let parts: Vec<&str> = code.split(';').map(str::trim).collect();
    if parts.len() < 2 || parts[0] != "0" {
        return None;
    }

    // Keys of the primary crosshair. Keys before any section header are
    // general settings and are skipped, as are the ADS and sniper sections.
    let mut primary: HashMap<&str, &str> = HashMap::new();
    let mut section = "";
    let mut i = 1;
    while i < parts.len() {
        let k = parts[i];
        if matches!(k, "P" | "A" | "S") {
            section = k;
            i += 1;
            continue;
        }
        let v = *parts.get(i + 1)?;
        if section == "P" {
            primary.insert(k, v);
        }
        i += 2;
    }

    let num = |k: &str, default: f32| -> f32 { primary.get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(default) };
    let on = |k: &str, default: bool| -> bool { primary.get(k).map(|v| *v == "1").unwrap_or(default) };
    let px = |k: &str, default: f32| -> u32 { num(k, default).round().max(0.0) as u32 };

    let idx = num("c", 0.0) as usize;
    let mut color = match (idx, primary.get("u").and_then(|u| hex_color(u))) {
        (8, Some(c)) => c,
        _ => {
            let c = COLORS.get(idx).copied().unwrap_or(COLORS[0]);
            [c[0], c[1], c[2], 255]
        }
    };
    color[3] = 255;

    let mut p = Profile { name: "Valorant import".into(), color, ..Profile::default() };

    // Outline
    p.outline = on("h", true);
    p.outline_thick = px("t", 1.0).max(1);
    p.outline_color = [0, 0, 0, (num("o", 0.5).clamp(0.0, 1.0) * 255.0).round() as u8];

    // Center dot
    p.dot = on("d", false);
    p.dot_size = px("z", 2.0).max(1);
    p.dot_round = false;
    let dot_alpha = num("a", 1.0);

    // Lines: inner (0x) first, outer (1x) as a fallback.
    let lines = |n: &str, show: bool, t: f32, l: f32, o: f32, a: f32| {
        let k = |s: &str| format!("{n}{s}");
        let shown = on(&k("b"), show);
        let thick = px(&k("t"), t);
        let len = px(&k("l"), l);
        let split = on(&k("g"), false);
        let len_v = if split { px(&k("v"), len as f32) } else { len };
        (shown && thick > 0 && (len > 0 || len_v > 0), thick, len, len_v, split, px(&k("o"), o), num(&k("a"), a))
    };
    let inner = lines("0", true, 2.0, 4.0, 2.0, 0.8);
    let outer = lines("1", true, 2.0, 2.0, 10.0, 0.35);
    let used = if inner.0 { Some(inner) } else if outer.0 { Some(outer) } else { None };

    let mut alpha: f32 = if p.dot { dot_alpha } else { 0.0 };
    match used {
        Some((_, thick, len, len_v, split, gap, a)) => {
            p.cross = true;
            p.cross_thick = thick;
            p.cross_len = len;
            p.cross_split = split;
            p.cross_len_v = len_v;
            p.cross_gap = gap;
            alpha = alpha.max(a);
        }
        None => p.cross = false,
    }
    if !p.cross && !p.dot {
        // Nothing visible in Valorant either; show a dot so the import is not empty.
        p.dot = true;
        alpha = 1.0;
    }
    p.opacity = alpha.clamp(0.05, 1.0);
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyan_no_outline_inner_only() {
        let p = import("0;P;c;5;h;0;0l;4;0o;2;0a;1;0f;0;1b;0").unwrap();
        assert_eq!(&p.color[..3], &[0, 255, 255]);
        assert!(!p.outline);
        assert!(p.cross);
        assert_eq!((p.cross_len, p.cross_gap, p.cross_thick), (4, 2, 2));
        assert!((p.opacity - 1.0).abs() < 1e-6);
        assert!(!p.dot);
    }

    #[test]
    fn dot_only_custom_color() {
        let p = import("0;P;c;8;u;FF8800FF;d;1;z;4;a;1;0b;0;1b;0").unwrap();
        assert_eq!(p.color, [255, 136, 0, 255]);
        assert!(p.dot && !p.cross);
        assert_eq!(p.dot_size, 4);
    }

    #[test]
    fn general_keys_and_other_sections_are_skipped() {
        let p = import("0;s;1;P;c;1;0t;1;0l;3;A;c;7;0l;20").unwrap();
        assert_eq!(&p.color[..3], &[0, 255, 0]);
        assert_eq!((p.cross_thick, p.cross_len), (1, 3));
    }

    #[test]
    fn rejects_other_text() {
        assert!(import("XH1:abc").is_none());
        assert!(import("hello;world").is_none());
        assert!(import("0;P;c").is_none());
    }
}
