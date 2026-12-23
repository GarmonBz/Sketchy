# Sketchy

[What changed in 0.5.2](docs/RELEASE_0.5.2.md)

A cross-platform floor-plan sketching program for appraisers: draw walls to scale,
define areas, and get living-area and building-area calculations.

The goal is to provide appraisers free, high-quality, performant cross-platform tools as an
open alternative to legacy closed ecosystems — and to build that together in the open, where
anyone can contribute.

Runs on **Windows**, **macOS** (Apple Silicon), **Android**, and the
**[web](https://garmonbz.github.io/Sketch-Rust)**. Windows is the primary desktop
build. macOS packaging: [docs/MACOS.md](docs/MACOS.md).

![Sketchy with the Fallingwater demo: first floor, terraces, entry loggia and bridge over Bear Run, with the Areas list and its totals on the left](docs/images/sketch-rust.png)

## Getting Started

**Watch: Install Sketchy and Draw Your First Floor Plan (3:26)**


https://github.com/user-attachments/assets/5767feaf-b999-4956-9af4-920c3b21f0ee


[Download Sketchy for Windows](https://github.com/GarmonBz/Sketch-Rust/releases)

## Install

**Downloads:** [GitHub Releases](https://github.com/GarmonBz/Sketch-Rust/releases)
· **[Try the web app](https://garmonbz.github.io/Sketch-Rust)** (no install)

| Platform | Asset (from [Releases](https://github.com/GarmonBz/Sketch-Rust/releases)) | What to do |
|---|---|---|
| **Windows** | `SketchRust-<version>-x64.msi` (or `SketchRust-x64.msi`) | Run the `.msi` installer (64-bit Windows 10/11) |
| **Windows** | `SketchRust-<version>-*-windows-x64.zip` (or `SketchRust-windows-x64.zip`) | Unzip and run `sketch-app.exe` |
| **macOS** | `SketchRust-<version>-macos-arm64.dmg` (or `SketchRust-macos-arm64.dmg`) | Open the `.dmg` and drag **Sketchy** to Applications (Apple Silicon). |
| **Android** | `Mobile-Sketch-<version>-release.apk` | Install the `.apk` on the device |

Release CI publishes preview builds as GitHub prereleases with both versioned filenames and stable aliases (`SketchRust-x64.msi`, `SketchRust-windows-x64.zip`, and `SketchRust-macos-arm64.dmg`). Use the [Releases](https://github.com/GarmonBz/Sketch-Rust/releases) page to grab the newest build; once a release is promoted from prerelease to final, the stable aliases are also served under `/releases/latest/download/<filename>`.

From-source macOS packaging: [docs/MACOS.md](docs/MACOS.md).

The macOS release workflow requires signing and notarization for new uploads. Gatekeeper may block older unsigned macOS downloads, and SmartScreen may warn about Windows downloads. Versioned packages have matching `.sha256` files on the release.

## Using it

Help is built in: **Help > User Guide** covers drawing, areas, symbols, printing and
saving. **Help > Keyboard Shortcuts** (F1) lists the keyboard shortcuts.

Quick start: press `E`, click a start point, type a length, press an arrow key, and
press `Enter` for each wall, press `A` to close the area, then click inside the closed
room (with the Area tool, `A`) to pick what the area is (`F4` opens the Area types editor).

Sketches save as `.sketchy` files in the open Sketchy format, and every save is kept as
a version. `.sketchy.json` files open too.

RapidSketch (`.rs`) and ACI Sketch (`.acisketch`) files import and export from
**File > Import** and **File > Export**. See [docs/RAPIDSKETCH.md](docs/RAPIDSKETCH.md)
for what carries across and how far it has been tested.

### Appraise-It Pro reports

On Windows, open a saved, editable report in Appraise-It Pro. In Sketchy,
choose **Review report** in the top bar (or **Help > Appraise-It Reports**),
then **Check open report**, select the report in SFREP's session picker, and
choose **Preview sketch**. For an eligible UAD 3.6 report, **Include area
totals** starts checked and shows the proposal before you click **Send sketch
and area totals**; clear it to send **Send sketch images** instead. Sketchy
adds each nonblank page to **Additional Sketch(es)** in UAD 3.6 reports or to a
new **Sketch** addendum in legacy reports that support them. Review the result
and save the report in Appraise-It Pro. Enter legacy area totals directly there.

Keep the editable sketch in Sketchy or SKX. Use **File > Export as PNG** or
**File > Export as PDF** for a report attachment where your form supports it,
and enter the area totals in Appraise-It Pro. Legacy AXF sketches open here
as a converted copy (areas, arc walls and labels; see
[docs/AXF_IMPORT.md](docs/AXF_IMPORT.md)); Sketchy does not write AXF, so
use the licensed Apex application for AXF workfiles you need to keep editing
there.

See the [Appraise-It Pro integration guide](docs/APPRAISE_IT_PRO_INTEGRATION.md)
for requirements and guidance for users of older previews.

## Build from source

Requires the Rust toolchain (stable). On Windows, use the MSVC target and the Windows SDK (`rc.exe`).

```
cargo build --release -p sketch-app
cargo test --workspace
```

- **macOS (Apple Silicon)** — see [docs/MACOS.md](docs/MACOS.md) for `cargo run`, `./tools/package-macos.sh`, and `./tools/package-macos-dmg.sh`.
- `tools\package.ps1 -NativePreview` builds the portable zip into `dist\`.
- `tools\installer.ps1` builds the zip and then `dist\SketchRust-<version>-x64.msi`
  (source in `installer\`). Run it once with `-FetchWix` to download WiX (it needs a .NET
  runtime, not the SDK); add `-Test` to install, check and remove the result.

## Layout

| Path | What it is |
|---|---|
| `crates/sketch-core` | Geometry, calculations, file formats, symbol import |
| `crates/sketch-app` | The desktop application (iced UI) |
| `installer/` | The WiX source of the Windows installer |
| `assets/` | Symbol library, icons, cursors |
| `docs/` | Release notes, build validation, the Appraise-It Pro plan and symbol-library notes |
| `tools/` | Packaging and test scripts |

`STATUS.md` is the running change ledger.

## Contributing

Humans and AI agents welcome. Please:

- **Use test-driven development.** Write a failing test first, make it pass, then tidy up.
  Every change ships with tests.
- **Use an agent skills framework.** [Superpowers](https://github.com/obra/superpowers) is
  recommended: it gives agents brainstorming, planning, TDD and code-review workflows. Put
  designs in `docs/superpowers/specs/` and plans in `docs/superpowers/plans/`.
- **Keep changes focused,** and run `cargo test --workspace` and
  `cargo clippy --workspace -- -D warnings` before opening a pull request.
- **Review what your agent wrote** before you submit it. You're responsible for the change.

## License

Sketchy uses the [Sketch Rust Free Use License](LICENSE). Anyone may use,
modify, and share the program for free, including using it for paid appraisals
and charging for the resulting sketches and reports. Selling or otherwise
monetizing the program or modified versions is prohibited.

The [CADdillo residential symbols](docs/SYMBOL_LIBRARY.md) are CC0 1.0.
The [Phosphor icons](assets/icons/LICENSE) are MIT.
