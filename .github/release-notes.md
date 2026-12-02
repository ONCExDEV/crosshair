## Pinpoint 2.0.2 🎯

**Download [`Pinpoint.exe`](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint.exe)** and double-click it.

### Fixed
- **The window didn't open in 2.0.0 and 2.0.1.** You saw a small white "Pinpoint" box in the top left corner instead. Sorry about that! Just start 2.0.2: it closes the stuck version by itself and opens normally. Your crosshairs are kept.

### New
- **Quit Pinpoint** button (bottom left): closes the crosshair and the app completely, not just the window.
- **Your own preview backgrounds:** pick, add (**+**), edit and remove (right-click) background colors under the preview.
- **Sharp zoom:** the preview at 2x, 3x and 4x is drawn smooth instead of blocky.

### Also new since 2.0
- Pinpoint asks once whether you want a shortcut on your desktop and in the Start menu.
- If a shortcut or "Start with Windows" still opens an older copy, Pinpoint offers to update it.
- Crosshair became Pinpoint, with a simpler window, a gallery, Valorant code import, undo/redo, and a fix for the Windows Defender false alarm ([#1](https://github.com/ONCExDEV/crosshair/issues/1)). See the [changelog](https://github.com/ONCExDEV/crosshair/blob/main/CHANGELOG.md).

### Which file do I need?
| File | |
|---|---|
| **`Pinpoint.exe`** | The app. This is the one you want. |
| `Pinpoint-windows.zip` | The same app, zipped with a short read-me. |
| `SHA256SUMS.txt` | Checksums to check your download. |
| `crosshair.exe` | Same app under the old name, only for the 1.x updater. Ignore it. |

**Check your download:** `gh attestation verify Pinpoint.exe -R ONCExDEV/crosshair`, or compare `Get-FileHash Pinpoint.exe` with `SHA256SUMS.txt`.
