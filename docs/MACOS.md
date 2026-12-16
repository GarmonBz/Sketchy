# Building Sketchy on macOS

Apple Silicon (`aarch64-apple-darwin`) packaging for a `.app` and optional `.dmg`.
macOS release CI signs and notarizes the arm64 disk image before publishing to GitHub Releases.

Design notes: [docs/superpowers/specs/2026-11-20-macos-app-bundle-design.md](superpowers/specs/2026-11-20-macos-app-bundle-design.md).

## Prerequisites

- Apple Silicon Mac
- Rust stable (this repo often pins via asdf; see `.tool-versions` if present)
- Xcode Command Line Tools (`xcode-select --install`)
- Optional: **Icon Composer** (bundled with Xcode) to tune Liquid Glass layers

## Dev run

```bash
cargo run -p sketch-app
```

Release build only:

```bash
cargo build --release -p sketch-app --target aarch64-apple-darwin
```

## Package a `.app`

```bash
./tools/package-macos.sh
```

Produces `dist/macos/Sketchy.app` with the arm64 binary, `AppIcon.icns`, and the default symbol library. Requires [`cargo-bundle`](https://crates.io/crates/cargo-bundle) 0.12 (the script installs it if missing).

The packaged app stores symbol library edits in `~/Library/Application Support/SketchRust/symbols.json`. To carry over custom symbols from an older macOS build that kept edits in the app bundle, export the library before replacing the old app and import it into the new one.

## Package a `.dmg`

```bash
./tools/package-macos-dmg.sh
```

Wraps the `.app` in `dist/SketchRust-<version>-macos-arm64.dmg` (plus a matching `.sha256`).
Pass `--skip-build` if `target/aarch64-apple-darwin/release/sketch-app` is already built.

The local command and manual GitHub Actions runs with **publish** unchecked produce unsigned previews.

Bundle metadata lives in `crates/sketch-app/Cargo.toml` under `[package.metadata.bundle]`.
`[package.metadata.bundle.osx].info_plist_exts` appends
`assets/macos/info_plist_ext.xml` (includes `NSBluetoothAlwaysUsageDescription`
so DISTO / CoreBluetooth prompts instead of terminating the process).

## Signing and publishing releases

The `macOS release` workflow signs the app with Developer ID and the hardened runtime, signs the DMG, and submits it to Apple. It staples and validates the notarization ticket, checks the DMG with Gatekeeper, and calculates SHA-256 on the final file. Only then does it upload the versioned DMG, checksum, and `SketchRust-macos-arm64.dmg` alias to the release.

Set these [GitHub Actions repository secrets](https://github.com/GarmonBz/Sketch-Rust/settings/secrets/actions) using credentials from the same Apple Developer team.

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE_BASE64` | Base64-encoded `.p12` export containing one **Developer ID Application** certificate and its matching private key. |
| `APPLE_CERTIFICATE_PASSWORD` | Password set when exporting the `.p12`. |
| `APPLE_NOTARY_KEY` | Full contents of the App Store Connect **team** API key `.p8` file. |
| `APPLE_NOTARY_KEY_ID` | Key ID shown in App Store Connect. |
| `APPLE_NOTARY_ISSUER_ID` | Issuer ID shown in App Store Connect. |

See Apple's instructions for [Developer ID certificates](https://developer.apple.com/developer-id/) and [App Store Connect team API keys](https://developer.apple.com/documentation/appstoreconnectapi/creating-api-keys-for-app-store-connect-api). Use an API key role with notarization access.

To publish, run [Actions → macOS release](https://github.com/GarmonBz/Sketch-Rust/actions/workflows/macos-release.yml) with **publish** checked, or push a `release/<version>` branch matching `Cargo.toml`. If any credential is missing, the publishing run stops before compiling. Apple notarization failures appear in the workflow log.

## App icon

Source and regenerate steps: [assets/macos/README.md](../assets/macos/README.md).

- Open `assets/macos/SketchRust.icon` in Icon Composer to adjust glass / appearances.
- Rebuild the classic `.icns` used by `cargo-bundle`:

```bash
./tools/build-app-icon.sh assets/macos/layers/master-1024.png
```

## Windows-only features

These stay Windows-only and are not available in the macOS build:

- Appraise-It Pro / SFREP COM integration
- WiX MSI installer (`tools/installer.ps1`, `installer/`)
- Portable zip packaging via `tools/package.ps1`

On macOS, print preview uses PDFKit; File › Print still opens the PDF via Preview when needed.

## Keyboard shortcuts

Chords follow iced’s [`Modifiers::command`](https://docs.rs/iced/latest/iced/keyboard/struct.Modifiers.html)
(⌘ on macOS, Ctrl elsewhere) — same API as iced’s own `text_input` /
`text_editor`. Labels stay stored as `Ctrl+…` and are rewritten for Apple hosts
in `shortcut_host`. A future wasm build can override chords in `detect_web()`
when the browser client OS differs from the compile target.

Physical **Control** is still used for fine wheel zoom / drawing-arrow snaps
(trackpads often synthesize Control for pinch-zoom). Additive multi-select uses
the iced primary (**⌘-click** on Mac).
