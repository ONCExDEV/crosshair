# Changelog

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
