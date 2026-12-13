## Pinpoint 2.2.0 🎯

**Download:** [Windows](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint.exe) · [Linux](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint-linux-x86_64.tar.gz) · [macOS](https://github.com/ONCExDEV/crosshair/releases/latest/download/Pinpoint-macos.zip)

### New
- **Pinpoint for Linux and macOS.** The same Explorer, editor and crosshairs. How to start it: [Linux](https://github.com/ONCExDEV/crosshair#linux), [macOS](https://github.com/ONCExDEV/crosshair#macos).
- **The Update button is back.** One click, and Pinpoint replaces itself with the new version and restarts. Coming from 2.0 or 2.1? Download this one by hand one last time.

### Fixed
- With Windows set to light mode, some buttons turned white and text was hard to read.

`crosshair.exe` is gone. Still on version 1.x? Download Pinpoint by hand; your crosshairs are copied over.

See the [changelog](https://github.com/ONCExDEV/crosshair/blob/main/CHANGELOG.md) for everything.

### Which file do I need?
| File | |
|---|---|
| **`Pinpoint.exe`** | Windows |
| **`Pinpoint-linux-x86_64.tar.gz`** | Linux |
| **`Pinpoint-macos.zip`** | macOS, Apple and Intel |
| `Pinpoint-windows.zip` | The Windows app, zipped with a short read-me. |
| `SHA256SUMS.txt` | Checksums to check your download. |

**Check your download:** `gh attestation verify Pinpoint.exe -R ONCExDEV/crosshair`, or compare `Get-FileHash Pinpoint.exe` with `SHA256SUMS.txt`.
