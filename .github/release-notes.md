## Pinpoint 2.0.1 🎯

**Download [`Pinpoint.exe`](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint.exe)** and double-click it. Coming from Crosshair 1.x? Your crosshairs come along automatically.

### New
- **Quick access:** Pinpoint asks once whether you want a shortcut on your desktop and in the Start menu. Nothing is created unless you say yes.
- If a shortcut or "Start with Windows" still opens an older copy, Pinpoint offers to update it with one click.
- Shortcut switches under **Settings → Opening Pinpoint**.

### Fixed
- Starting Pinpoint while Crosshair 1.x was still running opened the old window. Pinpoint now takes over.

New in 2.0? Crosshair became Pinpoint, with a simpler window, a gallery, Valorant code import, undo/redo, and a fix for the Windows Defender false alarm ([#1](https://github.com/ONCExDEV/crosshair/issues/1)). See the [changelog](https://github.com/ONCExDEV/crosshair/blob/main/CHANGELOG.md).

### Which file do I need?
| File | |
|---|---|
| **`Pinpoint.exe`** | The app. This is the one you want. |
| `Pinpoint-windows.zip` | The same app, zipped with a short read-me. |
| `SHA256SUMS.txt` | Checksums to check your download. |
| `crosshair.exe` | Same app under the old name, only for the 1.x updater. Ignore it. |

**Check your download:** `gh attestation verify Pinpoint.exe -R ONCExDEV/crosshair`, or compare `Get-FileHash Pinpoint.exe` with `SHA256SUMS.txt`.
