# macOS (Apple Silicon) Fork Notes

This fork builds on [kauri-off/th08-rs](https://github.com/kauri-off/th08-rs) (`v0.2.1` / `7eb2352`) with Apple Silicon (Metal) fixes, optional high-resolution assets, standalone `.app` packaging, and extra practice tools. It contains **no copyrighted game files** — bring your own `th08.dat` and `thbgm.dat` (v1.00d).

## What changed vs upstream

- **Fullscreen 30 FPS fix & macOS shortcut** (`crates/th08-render/src/gfx.rs`, `src/app.rs`):
  - Uses `desired_maximum_frame_latency = 2` on macOS (Metal's `lat = 1` sets `maximumDrawableCount = 2`, stalling fullscreen to 30 Hz; `2` uses Metal's default 3 drawables and hits steady 60 FPS).
  - Adds `Cmd+Ctrl+F` fullscreen toggle on macOS alongside `F11` and `Alt+Enter`.
- **4× render resolution & crisp HiDPI text** (`crates/th08-render/src/gfx.rs`, `crates/th08-render/src/text.rs`, `src/settings.rs`, `i18n/`):
  - Raises `MAX_RENDER_SCALE` from `3` to `4` (`2560×1920`).
  - Adds `finish_hd` for `render_scale > 1`: smooth 8-bit antialiased RGBA8 text with a thinner 4-offset Retina outline and premultiplied 2×2 downsampling. `render_scale = 1` remains pixel-exact.
- **Optional HD texture pack layer** (`crates/th08-core/src/content.rs`, `src/packs.rs`, `src/settings.rs`, `crates/th08-render/src/gfx.rs`):
  - Adds the `hd_textures` Player setting (`default: off`, `persist: true`), mounting `packs/hd` (or `packs/hd.zip`) **underneath** any language pack via `Overlay::extend` so English/localized text and UI automatically win.
  - Respects `hermetic` mode and skips `text/`, `images/text/`, `images/data/text/`, and `fonts/`.
  - Uploads HD sheets capped to the active `render_scale`, floors non-integer aspect matches instead of upscaling, avoids unnecessary buffer cloning, and replays `Edit::Write` / `Edit::Copy` in two passes when scaling back up.
- **Standalone `.app` packaging** (`packaging/macos/Info.plist`, `tools/build_macos_app.sh`, `src/launcher.rs`, `src/packs.rs`):
  - Builds an ad-hoc signed `arm64` `Touhou 8.app` with `MACOSX_DEPLOYMENT_TARGET=12.0`, version derived from git tag (falling back to `[package].version` in `Cargo.toml`), and generated `th08.icns`.
  - Looks for bundled data in `Contents/Resources/game/` and bundled packs in `Contents/Resources/packs/` on macOS, in addition to the standard `~/Library/Application Support/th08/` and `<game_dir>/packs/` locations.
- **Practice tools** (`src/platform/practice.rs`, `src/platform/practice_menu.rs`, `src/app.rs`, `src/platform.rs`):
  - `F2` save state, `F4` load state, `F9` instant stage retry (in-memory `World` snapshot, no archive reload).
  - `F10` practice menu: midboss/boss warps (v1.00d ECL timeline frames), boss phase skip, lives/bombs/power/gauge/clock overrides, invulnerability, enemy damage/frame (`0, 10, 35, 70`, matching core's 70 cap), and auto-retry on death.
  - Mutating actions, restores, warps, and successful phase skips disable `score.dat`, `score.txt`, and replay saves for the session (`close_save` skips cloning/logging when disabled). Failed phase skips and interrupted warps roll back state cleanly.
- **Offline asset exporter** (`crates/th08-tools/src/bin/anmexport.rs`):
  - Extracts standalone images and deduplicated ANM THTX sheets from `th08.dat` using `Overlay` keys (`files/` and `images/`), with path-traversal checks and nested directory creation.

## Build & bundle (Apple Silicon)

Requirements: macOS on Apple Silicon, Rust (`1.98.0` / `stable-aarch64-apple-darwin`), Xcode Command Line Tools (`sips`, `iconutil`, `codesign`).

```bash
# Optional: set RUSTUP_TOOLCHAIN if rustup tries to pull cross-targets from rust-toolchain.toml
export RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin

# Build target/dist/Touhou 8.app (defaults to PROFILE=release; set PROFILE=ship for fat LTO)
./tools/build_macos_app.sh

# Verify signature, architecture, and minimum OS
codesign --verify --deep --strict "target/dist/Touhou 8.app"
otool -l "target/dist/Touhou 8.app/Contents/MacOS/th08" | grep -A 4 LC_BUILD_VERSION
otool -L "target/dist/Touhou 8.app/Contents/MacOS/th08"

# Install
ditto "target/dist/Touhou 8.app" "/Applications/Touhou 8.app"
```

Checks run on this fork:

```bash
cargo fmt --all -- --check
cargo clippy --package th08-render --package th08-core --package th08-tools --package th08 --all-targets -- -D warnings
cargo test -p th08-render --release
cargo test --release --lib -- tables_complete empty_holds_table_defaults live_rows_are_wired bundled_lookup_order
```

## Recommended `port.cfg`

Config, saves, replays, and downloaded packs live in `~/Library/Application Support/th08/`.

```ini
game_dir = /path/to/folder-with-th08.dat-and-thbgm.dat
vsync = off
render_scale = 4
integer_scale = on
audio_buffer = 256
font = /System/Library/Fonts/ヒラギノ角ゴシック W4.ttc
# Enable if you built or installed packs/hd/
hd_textures = on
```

To install the **English translation**, open the launcher and go to **Language → Translations**, download English (from Touhou Patch Center / `thpatch.net`), and set **Game text language** to **English**. `packs/hd/` layers underneath automatically so translated text and UI override it.

## Sharing standalone on another Mac

- **Apple Silicon only** (`arm64`) and **macOS 12.0+**. Links only to Apple system frameworks and `/usr/lib`.
- **Gatekeeper** (ad-hoc signed): recipients must allow it in *System Settings → Privacy & Security* or run:
  ```bash
  xattr -dr com.apple.quarantine "Touhou 8.app"
  ```
- **Built-in upscaling vs texture pack**:
  - `render_scale = 4` and `finish_hd` text are compiled into the `.app` and work on any Apple Silicon Mac once enabled in the launcher.
  - The `packs/hd/` textures are **not** bundled by default (they are derived from `th08.dat`). Recipients can place `hd/` in:
    1. `~/Library/Application Support/th08/packs/hd/`
    2. `<game folder>/packs/hd/`
    3. `Touhou 8.app/Contents/Resources/packs/hd/` *(re-sign afterward)*
- If creating a private self-contained copy with game data inside, place `th08.dat` and `thbgm.dat` in `Touhou 8.app/Contents/Resources/game/`, then re-sign:
  ```bash
  codesign --force --deep --sign - "Touhou 8.app"
  ```

## Reproducing the optional `packs/hd/` pack

The `waifu2x` pack is generated offline from your own `th08.dat`:

1. Export raw textures using `anmexport`:
   ```bash
   cargo run --release --bin anmexport -- /path/to/th08.dat /tmp/th08_raw
   ```
2. Upscale PNG/JPG sheets with [`waifu2x-ncnn-vulkan`](https://github.com/nihui/waifu2x-ncnn-vulkan) using `models-cunet` and `-n 1` (preserve directory layout into `~/Library/Application Support/th08/packs/hd/{files,images}/` and add a minimal `pack.toml`).
3. **Prune sheets where AI upscaling looks worse than vanilla** (tiny glyphs, round bullets, radial glows, ground seams, and boss title calligraphy):
   - `etama*` (bullets/items)
   - `ascii*` (HUD numbers/font)
   - `eff00*` (radial glows/effects)
   - `text/` and `images/text/` (dialogue/UI text)
   - `stg1bg*` (Stage 1 forest ground)
   - `images/front/ename.png`
   - All 9 `images/face/st*/face_st*_name.png`
   - *(Optional trade-off: `images/front/front.png` was kept so the 4× `東方永夜抄` moon logo stays sharp; the tiny `Power`/`Graze`/`Point`/`Time`/`HiScore`/`Score`/`Player`/`Spell`/`Imperishable Night` labels have slight wobble.)*
4. Enable `hd_textures = on` in the launcher or `port.cfg` (or remove/disable anytime to revert cleanly to the 2004 artwork).

## Known trade-offs & limitations

- `finish_hd` uses 8-bit AA, float gradients, 2×2 box downsampling, and a thinner `(k * 3) / 2` outline when `render_scale > 1` (intentional HiDPI choice; does not match `1×` if downsampled).
- `stage_warps` hardcodes v1.00d ECL timeline 0 frames rather than parsing the loaded ECL at runtime.
- `ctx.calc()` during a `warp` or failed `skip_boss_phase` probe can still send sound effects immediately to `ctx.audio` (silencing that requires changes in `th08-core`).
- The `F10` practice menu is English-only and outside `portmenu.rs` / `docs/UI_RULES.md`.
- `anmexport` saves ANM sheets losslessly as PNG even when the chunk key ends in `.jpg` (`th08-rs` detects image format by content).
- License: `GPL-3.0-or-later`, same as upstream `kauri-off/th08-rs`.
