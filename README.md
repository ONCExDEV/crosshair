<div align="center">

<img src="docs/logo.png" width="96" alt="Pinpoint logo">

# Pinpoint

**A crosshair overlay that stays out of your way.**<br>
Tiny, free and open source. Pick a crosshair, make it yours, and it sits pixel-perfect in the middle of your screen.

[![Download](https://img.shields.io/badge/Download-Pinpoint.exe-34E4A0?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint.exe)

![Release](https://img.shields.io/github/v/release/ONCExDEV/crosshair?style=flat-square&color=34E4A0&label=version)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-3B82F6?style=flat-square)
![Size](https://img.shields.io/badge/size-~5%20MB-8B5CF6?style=flat-square)
![License](https://img.shields.io/github/license/ONCExDEV/crosshair?style=flat-square&color=4ADE80)

<br>

<img src="docs/main.png" width="680" alt="The Pinpoint window">

</div>

## Quick start

1. **[Download `Pinpoint.exe`](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint.exe)** and double-click it. Nothing to install.
2. A crosshair appears in the middle of your screen. The welcome screen asks if you want a shortcut on your desktop and in the Start menu, so you can find Pinpoint again later.
3. Open the **Explorer** and pick one of 10,000 crosshairs, or draw your own in the **Editor**. Close the window when you're done; Pinpoint keeps running in the tray, bottom right of your taskbar.

Your game must run in **Borderless** or **Windowed** mode. Windows warning on first start? See [Windows warnings](#windows-warnings).

> [!NOTE]
> **Only see a small white "Pinpoint" box in the top left corner?** That was a bug in 2.0.0 and 2.0.1. Download the latest version and start it; it closes the stuck one by itself.

## What's new in 2.1

| | |
|---|---|
| 🧭 **Explorer** | 10,000 different crosshairs, from a plain dot to neon hearts, scopes, flowers and pixel art. Search, filter by kind or color, save favorites. |
| ✏️ **Editor** | Draw, bend, straighten, move and recolor every part, down to a single point. |
| 💡 **Glow** | A soft neon light around any crosshair. |
| ⭐ **Your own presets** | Save what you made and find it back in the Explorer. |

<div align="center">
<img src="docs/explorer.png" width="680" alt="The Explorer"><br><br>
<img src="docs/editor.png" width="680" alt="The Editor">
</div>

## What's new in 2.0

| | |
|---|---|
| 🏷️ **New name** | *Crosshair* is now **Pinpoint**, with a new logo. |
| 🧹 **New, simpler window** | Everything in four tabs: Shape, Color, Position, Games. Settings in plain words. |
| 🖼️ **Gallery** | 20 ready-made crosshairs, one click to add. |
| 🔗 **Valorant codes** | Paste a Valorant crosshair code and get the same crosshair. |
| ↩️ **Undo / redo** | `Ctrl + Z` and `Ctrl + Y`. |
| 🎨 **Dot color** | Give the center dot its own color. |
| 💾 **Backups** | Save all crosshairs to one file and load them anywhere. |
| 🖥️ **Shortcuts** | Asks once if you want a desktop and Start menu shortcut, and fixes shortcuts that still open an old copy. |
| 🛡️ **No more Defender false alarm** | The app no longer downloads or replaces itself. [Why this mattered](#windows-warnings). |

Full list in the [changelog](CHANGELOG.md).

### Coming from Crosshair 1.x?

1. Download `Pinpoint.exe` and start it. Your crosshairs and shortcuts are copied over automatically. If the old app is still running, Pinpoint closes it and takes over.
2. Pinpoint asks if you want shortcuts. Old shortcuts to `crosshair.exe` are updated to Pinpoint if you say yes.
3. Used **Start with Windows**? Pinpoint shows a bar *"Start with Windows still starts an older copy"*. Press **Use this one**.
4. Delete the old `crosshair.exe`.

Pressing **Update** inside 1.x also works: it installs version 2 in place of the old exe.

## Features

- 🧭 **10,000 crosshairs in the Explorer.** Every one is different, and every one can be opened in the editor. They are computed when you look at them, so they add almost nothing to the size of the app.
- ✏️ **A real editor.** Pencil, lines, curves, shapes, pixel brush, eraser, fill, symmetry, layers, gradients, dashes and more. See [The editor](#the-editor).
- 🎯 **Build any crosshair by clicking.** Lines, dot, circle, square, corners, arrow, or your own PNG. Click the parts you want, then drag a few sliders. The preview updates live, with smooth zoom up to 4x and background colors you choose yourself.
- 🖼️ **20 ready-made crosshairs.** Press **+ Add** and pick one from the gallery.
- 🔗 **Share codes, and Valorant codes too.** Copy a code and send it to a friend. Paste a Valorant crosshair code (`0;P;...`) and Pinpoint recreates it.
- 🎨 **Colors that stay visible.** One-click colors, any custom color, see-through, an outline, and a separate color for the dot.
- 📐 **Pixel-perfect center.** Odd and even thicknesses are drawn symmetrically.
- 🖱️ **Place it anywhere.** Drag it with the mouse or nudge it with the arrow keys. Works on every screen.
- 🎮 **A crosshair per game.** It switches by itself when you tab into a game, and can hide everywhere else.
- ↩️ **Undo and redo.** Try things out. `Ctrl + Z` brings it back.
- ⌨️ **Shortcuts from anywhere.** Show/hide, next crosshair, move, open. Click a shortcut and press the new keys to change it.
- 💾 **Backups.** Save all your crosshairs to one file and load them on another PC.
- 🛡️ **No injection.** It only draws its own transparent window. See [Is it safe?](#is-it-safe)
- 🪶 **Tiny and light.** About 2 MB of RAM and 0% CPU while you play. The window only uses memory while it is open.

## Screenshots

<div align="center">
<table>
<tr>
<td align="center"><img src="docs/gallery.png" width="380" alt="Gallery"><br><sub><b>Pick a crosshair, or paste a code</b></sub></td>
<td align="center"><img src="docs/color.png" width="380" alt="Colors"><br><sub><b>Colors, outline and preview backgrounds</b></sub></td>
</tr>
<tr>
<td align="center"><img src="docs/welcome.png" width="380" alt="Welcome"><br><sub><b>A short welcome on first start</b></sub></td>
<td align="center"><img src="docs/settings.png" width="380" alt="Settings"><br><sub><b>Settings in plain words</b></sub></td>
</tr>
</table>
</div>

## Download

| File | What it is |
|---|---|
| **[`Pinpoint.exe`](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint.exe)** | The app. This is the one you want. |
| `Pinpoint-windows.zip` | The same app with a short read-me, zipped. |
| `SHA256SUMS.txt` | Checksums, to [check your download](#check-your-download). |
| `crosshair.exe` | The same app under its old name, only so version 1.x can update itself. Ignore it. |

All files are on the [Releases](../../releases/latest) page. Put the exe anywhere you like; it doesn't need to be installed.

**Requirements:** Windows 10 or 11 (64-bit). Your game must run in **Borderless** or **Windowed** mode, because an overlay can't draw over exclusive fullscreen.

> [!NOTE]
> The green **Code → Download ZIP** button only contains the source code, not the app.

## Windows warnings

**"Windows protected your PC" (SmartScreen).** Pinpoint isn't signed with a paid certificate yet, so Windows doesn't know it. Click **More info → Run anyway**. You only need to do this once.

**Windows Defender said version 1.x was a Trojan.** That was a false alarm ([issue #1](../../issues/1)). Nothing was hacked: the release was built by GitHub from this exact source code. The problem was how 1.x behaved:

| What 1.x did | Why Defender didn't like it | Version 2 |
|---|---|---|
| Downloaded a new exe and swapped out its own exe when you pressed Update | That is exactly how a "dropper" trojan installs itself | Never downloads or replaces program files. **Download** just opens the release page in your browser. |
| Re-wrote its "Start with Windows" entry on every launch | Looks like malware making sure it survives a reboot | Only written when *you* flip the switch |
| Had little version information and no Windows manifest | Unknown, anonymous programs score as more suspicious | Full version info and a manifest |

Defender judges new, unsigned programs with machine learning (detections ending in `!ml`), so even a harmless app trips it when it behaves like that. If Defender flags an official 2.x release, please [open an issue](../../issues) with the exact detection name.

### Check your download

You don't have to take our word for it. Every release is built by [GitHub Actions](.github/workflows/build.yml) straight from this source code, and comes with a signed proof of that (a *build attestation*). Two ways to check your file:

- **Checksum.** In PowerShell, run `Get-FileHash Pinpoint.exe` and compare the result with the line for `Pinpoint.exe` in `SHA256SUMS.txt` on the release page. They must be the same.
- **Attestation.** With the [GitHub CLI](https://cli.github.com) installed, run:
  ```
  gh attestation verify Pinpoint.exe -R ONCExDEV/crosshair
  ```
  It says *Verification succeeded* only for files built by this repository's workflow.

## How to use

| | |
|---|---|
| **Open the window** | Double-click the tray icon, start the exe again, or press `Ctrl + Alt + F4`. |
| **Show / hide** | The switch at the top left, a click on the tray icon, or `Ctrl + Alt + F1`. |
| **Next crosshair** | `Ctrl + Alt + F2`. |
| **Move it** | **Position → Move crosshair** or `Ctrl + Alt + F3`. Drag it or use the arrow keys, then `Enter` to save or `Esc` to cancel. |
| **Undo / redo** | `Ctrl + Z` / `Ctrl + Y`, or the buttons at the top. |
| **More options** | Right-click a crosshair in the list, or press **More**: rename, duplicate, copy share code, reorder, delete. |
| **Preview background** | Click a color under the preview. **+** adds one, **Edit color** changes it, right-click removes it. |
| **Close completely** | **Quit Pinpoint** at the bottom left, or right-click the tray icon → **Quit Pinpoint**. Closing the window with ✕ keeps the crosshair running. |

### The editor

Open it with **Editor** on the left, or **Open in editor** on any crosshair.

| | |
|---|---|
| **Draw** | Pencil (`P`). Hold still at the end of a stroke and it becomes perfectly straight, or a perfect circle if you drew a loop. `Shift` keeps lines at neat angles. |
| **Bend and straighten** | Select a line and drag the round knob in its middle, or use the **Bend** slider. **Straighten** undoes it. |
| **Move, size, turn** | Select (`V`), then drag the shape, its corners or the round handle on top. Arrow keys nudge, `Alt` + drag copies. |
| **Tiny details** | Points (`A`), or double-click a shape: move every point, and bend the line with its handles. |
| **Shapes** | Line `L`, pen `B`, rectangle `R`, ellipse `O`, polygon `G`, star `S`, arc `C`, and 40 ready-made figures under **+ Shape**. |
| **Pixels and color** | Pixel brush `X`, eraser `E`, fill `F`, pick a color `I`. |
| **Symmetry** | Everything you draw is copied around the middle while you draw. |
| **Look around** | Scroll to zoom, hold `Space` or use the hand `H` to move. **Pixels** shows exactly what your screen will show. |
| **Save as** | A preset in the Explorer, a share code, or a PNG picture. |

### A crosshair per game

1. Open the crosshair and go to the **Games** tab.
2. Start your game, then pick it under **Pick an open program**, or type its program name (for example `cs2.exe`).
3. Turn on **Only show the crosshair in my games** if you want it gone everywhere else.

### Codes

- **Share:** **More → Copy share code** and send it. Codes start with `XH1:`.
- **Import:** **+ Add → Got a code?** and paste a Pinpoint code or a Valorant crosshair code. Valorant's inner lines, dot, outline, color and opacity carry over. Pinpoint has one set of lines, so the outer lines are only used when the inner ones are off.

## Is it safe?

Pinpoint is built to look like a normal desktop program to any game and anti-cheat:

| It does | It does not |
|---|---|
| Draw one transparent, click-through window on top of your screen | Inject a DLL or hook into any game |
| Read the foreground program's name from the system process list | Open a handle to a game process or read its memory |
| Register shortcuts with the standard `RegisterHotKey` call | Install a keyboard or mouse hook |
| Listen for foreground window changes, only when a feature needs it | Capture your screen or hide itself from capture |
| Ask GitHub if there's a new version (optional, only while the window is open) | Download, install or replace any program file |
| Make a desktop or Start menu shortcut, only when you say yes | Add itself to startup or anywhere else without asking |
| Ship as a plain, unpacked and unobfuscated exe | Use a packer, a driver or administrator rights |

> [!IMPORTANT]
> No overlay can promise zero risk. Some games or tournaments forbid overlays or crosshair tools no matter how they work. Check the rules of each game. You use this app at your own risk.

## Updating

When the window opens, Pinpoint asks GitHub once whether a newer version exists (you can turn this off under **Settings → Updates**). If there is one, a **Download** button appears. It opens the release page in your browser; download the new `Pinpoint.exe` and replace the old one. Your crosshairs are stored separately, so they stay.

Did your browser save the new version under another name, like `Pinpoint (1).exe`? Just start it. If your shortcut or **Start with Windows** still opens the old copy, Pinpoint shows a bar with a button to fix it.

## Settings and uninstalling

Your crosshairs are stored in `%APPDATA%\Pinpoint\config.toml` and saved the moment you change something. Open the folder from **Settings → About → Settings folder**. To remove Pinpoint:

1. In **Settings → Opening Pinpoint**, turn off **Start with Windows** and both shortcuts.
2. Press **Quit Pinpoint** (bottom left of the window).
3. Delete the `.exe` and the `%APPDATA%\Pinpoint` folder (and `%APPDATA%\Crosshair` if you used 1.x).

<details>
<summary><b>How it works</b></summary>

- The crosshair is drawn once into a small bitmap and shown in a layered, click-through, topmost window with per-pixel alpha. There is no render loop, so the app sleeps until something happens.
- It is a single exe. Opening the window starts the same exe again with `--settings` as a separate process, so the UI only uses memory while it is open. It talks to the overlay through the config file and a window message.
- The window is drawn with [egui](https://github.com/emilk/egui). The overlay uses only the Win32 API and a small software renderer ([tiny-skia](https://github.com/RazrFalcon/tiny-skia)). The logo and icons are drawn in code by the same renderer.
- Game detection uses a process snapshot (`CreateToolhelp32Snapshot`) to map the foreground window to a program name. It never opens the game process.

</details>

<details>
<summary><b>Building from source</b></summary>

Install [Rust](https://rustup.rs) and the Visual Studio Build Tools ("Desktop development with C++"), then run:

```
cargo test
cargo build --release
```

The output is `target\release\pinpoint.exe`. `cargo run --example icons` redraws `res/icon.ico` and `docs/logo.png` from the logo code. Pushing a tag such as `v2.0.0` makes GitHub Actions build, attest and publish a release. The release also contains a copy named `crosshair.exe`, so the updater in 1.x can still find version 2.

</details>

## License

[MIT](LICENSE)
