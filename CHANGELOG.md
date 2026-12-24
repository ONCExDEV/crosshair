# Changelog

## 2.4.1

### Changed
- **See-through while you aim is on by default**, with the right mouse button. Crosshairs you already have get it once too. Another button, how much stays visible, or off: it's in the Color tab.
- "What's new" also shows see-through.

## 2.4.0

### New
- **Change every part on its own.** Every arm, ring, corner and dot of a crosshair can be picked, moved, resized, recolored or removed separately, also when it comes from the Explorer. Want them to change together? Turn on **Change matching parts together**: drag one arm and all arms follow.
- **The Shape and Color tabs work for every crosshair.** Size, thickness, gap, turn, round corners, dashes, filled or not, and color mixes, for everything at once or for one part. Click a part in the preview to pick it. You no longer need the editor to make an Explorer crosshair bigger.
- **Add something**: put lines, a dot, a circle, a square, corners or an arrow on any crosshair with one click.

### Changed
- **Loadouts are clearer.** You see all your loadouts with their keys and crosshairs, and setting one up takes two steps: which key shows which crosshair, and when it is on.
- Pinpoint now has the **Apache License 2.0**.

## 2.3.0

### New
- **Loadouts.** Give every key or mouse button its own crosshair, for example one per weapon. Make a set per game, such as Fortnite or Valorant, and it turns on by itself when that game is in front. Click a button in the list, press the new one, done. Your game still gets every press.
- **Share a loadout** with one code (`XL1:...`). It carries the buttons, the games and all crosshairs.
- **See-through while you press a button.** Hold the right mouse button, or any other key, and the crosshair fades so you can see your target. You choose the button, how much stays visible, and whether to hold it or press it once. In the Color tab and in the editor.
- **What's new** shows once after an update, and is always under Settings, About.
- Backups contain your loadouts too.

### Changed
- The Games tab of a crosshair keeps working. When a loadout and a crosshair have the same game, the loadout goes first.

## 2.2.0

### New
- **Linux version**, for X11 and for Wayland through XWayland. With a tray icon, shortcuts, a crosshair per game (also for Proton and Wine games), and commands such as `pinpoint --toggle`.
- **macOS version**, for Apple and Intel Macs. It lives in the menu bar.
- **The Update button is back.** One click downloads the new version, checks it, replaces the old one and restarts. Nothing is downloaded until you press it, and only a file whose size and SHA-256 match what GitHub lists is installed.

### Changed
- Pinpoint stays dark when your system is set to light. Before, buttons turned white and some text could not be read.
- A game in the Games tab matches with and without `.exe`, so the same settings work on every system.
- `crosshair.exe` is no longer part of a release. The Update button in versions 1.x needed it; from 1.x, download Pinpoint by hand.

## 2.1.0

### New
- **Explorer** with 10,000 different crosshairs in 13 kinds: classic, dots, rings, boxes, arrows, neon, two colors, rainbow, shapes, scopes, tech, flowers and pixel art. Search by name, filter by color, show them all in your own color, shuffle, and keep favorites.
- **Editor** to draw and change crosshairs: select, points, pencil, line, pen, rectangle, ellipse, polygon, star, arc, pixel brush, eraser, fill, color picker and hand. Hold still while drawing to make a line perfectly straight. Bend and straighten lines, change single points, and use layers, symmetry, gradients, dashes, snapping, merge, split and align.
- **Glow** for every crosshair, in the Color tab and in the editor.
- **My presets.** Save your own crosshairs and find them back in the Explorer.
- Save a crosshair as a PNG picture.

### Changed
- Crosshairs are drawn by one new renderer. Straight shapes look exactly the same as before. Round and rotated shapes can differ a tiny bit at the edges, and the outline of corners and arrows now also goes around the ends of their lines.
- The window is a bit bigger, to make room for the editor.

## 2.0.2

### New
- **Quit Pinpoint** at the bottom left (and under Settings → About). It stops the crosshair and closes everything, not just the window. The tray menu item is now called *Quit Pinpoint* too.
- **Your own preview backgrounds.** Pick a background under the preview, add colors with **+**, change one with **Edit color**, and right-click one to remove it. Pinpoint remembers them.
- **Sharp zoom.** The zoomed preview (now 1x to 4x) is drawn at that size, so circles and corners stay smooth instead of turning into blocks. 1x matches your screen pixel for pixel, also with Windows display scaling.

### Fixed
- **The window didn't open in 2.0.0 and 2.0.1.** Starting the app showed a small white "Pinpoint" box in the top left corner instead. The overlay's hidden helper window had the same title as the main window, so Pinpoint found and showed the wrong one. Starting 2.0.2 also closes a stuck 2.0.0/2.0.1 and takes over.

## 2.0.1

### New
- **Quick access.** The welcome screen asks whether you want a shortcut on your desktop and in the Start menu. Nothing is created until you press *Got it*. If you already saw the welcome in 2.0.0, Pinpoint asks this once on its own.
- If a shortcut still opens an older copy (for example after a new download was saved as `Pinpoint (1).exe`), Pinpoint offers to update it.
- **Settings → Opening Pinpoint** has switches for the desktop and Start menu shortcuts.

### Fixed
- Starting Pinpoint while Crosshair 1.x was still running opened the old window. Pinpoint now closes 1.x and takes over.
- When "Start with Windows" still starts an older copy, Pinpoint offers to fix it with one click.

## 2.0.0

*Crosshair* is now **Pinpoint**.

### Safety
- Fixed the Windows Defender false alarm ([#1](https://github.com/ONCExDEV/crosshair/issues/1)). The app no longer downloads or replaces its own exe. The update check only tells you a new version exists, and **Download** opens the release page in your browser.
- "Start with Windows" is only written when you flip the switch. 1.x re-wrote it on every launch.
- The exe has full version information and a Windows manifest.
- Releases include `SHA256SUMS.txt` and a signed build attestation (`gh attestation verify Pinpoint.exe -R ONCExDEV/crosshair`).
- The build workflow pins every third-party action to a fixed commit.

### New
- A new, simpler window: an on/off switch, *My crosshairs* with small previews, and four tabs (Shape, Color, Position, Games).
- Build a crosshair by clicking parts: lines, dot, circle, square, corners, arrow, image.
- A gallery with 20 ready-made crosshairs.
- Import Valorant crosshair codes.
- Undo and redo (`Ctrl + Z`, `Ctrl + Y`).
- A separate color for the center dot.
- One-click colors, 4x preview zoom and a half light, half dark preview background.
- Save and load backups of all crosshairs.
- A welcome screen with the shortcuts on first start.
- "Reset to default" for shortcuts, and an option to turn the update check off.
- New logo and icons.

### Moving from 1.x
- Crosshairs are copied from `%APPDATA%\Crosshair` to `%APPDATA%\Pinpoint` on first start. The old folder is left alone.
- The old "Start with Windows" entry keeps working and is replaced the next time you change the switch.
- Releases also contain `crosshair.exe`, so the Update button in 1.x still finds version 2.

## 1.3.0 and earlier

See the [releases page](https://github.com/ONCExDEV/crosshair/releases).
