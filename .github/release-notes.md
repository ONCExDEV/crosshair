## Crosshair is now Pinpoint 🎯

**Download [`Pinpoint.exe`](https://github.com/ONCExDEV/crosshair/releases/download/v2.0.0/Pinpoint.exe)** and double-click it. Coming from 1.x? Your crosshairs come along automatically.

### Fixed: Windows Defender false alarm ([#1](https://github.com/ONCExDEV/crosshair/issues/1))
Version 1.x downloaded and swapped out its own exe when updating, and re-wrote its startup entry on every launch. Defender's machine-learning checks treat that as trojan behavior. Version 2 does neither: it never downloads or replaces program files. Nothing was ever compromised; every release is built by GitHub Actions from this source.

### New
- A new, simpler window with four tabs: Shape, Color, Position, Games
- A gallery with 20 ready-made crosshairs
- Import Valorant crosshair codes
- Undo and redo
- A separate color for the dot
- Backups, a welcome screen and a new logo

### Which file do I need?
| File | |
|---|---|
| **`Pinpoint.exe`** | The app. This is the one you want. |
| `Pinpoint-windows.zip` | The same app, zipped with a short read-me. |
| `SHA256SUMS.txt` | Checksums to check your download. |
| `crosshair.exe` | Same app under the old name, only for the 1.x updater. Ignore it. |

**Check your download:** `gh attestation verify Pinpoint.exe -R ONCExDEV/crosshair`, or compare `Get-FileHash Pinpoint.exe` with `SHA256SUMS.txt`.

Full list of changes: [CHANGELOG.md](https://github.com/ONCExDEV/crosshair/blob/main/CHANGELOG.md)
