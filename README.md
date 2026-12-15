# MyShoot

A small, fast screenshot tool that lives in the menu bar (macOS) or the system tray (Windows, Linux).

Written in Rust by Harith Dilshan. Version 2 is a complete rewrite: no Flameshot or Qt code.

## Features

- **Capture** an area, a window (click it) or the whole screen, right away or after a delay.
- **Annotate** with rectangle, filled box, arrow, pen, highlighter, text, step numbers and pixelate.
- **Colours**: 6 preset colours in the toolbar (keys 1 to 6) and one custom colour (key 7) with a hex field, colour square, eyedropper and recent colours.
- **Finish** with Enter (copy), Ctrl/⌘+S (save) or Ctrl/⌘+P (pin on top of other windows).
- **Magnifier** shows the pixel colour under the cursor; press C to copy its hex code.
- **Preview** in the corner after each capture, with Save, Pin and Open.
- **Offline**: MyShoot never connects to the internet.

## Download

Get the latest files from the [Releases page](https://github.com/h4rithd/MyShoot/releases):

- **Windows 10/11**: `MyShoot-windows-x64.exe`, a single file. Double-click it to start.
- **macOS 11+**: `MyShoot-macos-universal.dmg` (Apple Silicon and Intel). Menu bar only, no Dock icon.
- **Linux**: `MyShoot-x86_64.AppImage` (X11 and Wayland).

## Keyboard

| While capturing | |
| --- | --- |
| Drag | Select an area |
| Click a window | Select that window |
| Enter or double-click | Copy and close |
| Ctrl/⌘+S, Ctrl/⌘+P | Save, pin |
| Esc | Cancel |
| M R F A P H T N B | Move, rectangle, filled box, arrow, pen, highlighter, text, number, pixelate |
| 1 to 6, 7 | Preset colours, custom colour |
| Mouse wheel | Line width |
| Ctrl/⌘+Z, Ctrl/⌘+Shift+Z | Undo, redo |
| Arrow keys (Shift for 10 px) | Move the selection |

Global shortcuts (change them in Settings): capture area ⇧⌘X / Ctrl+Shift+X, capture window ⌥⇧⌘W / Ctrl+Alt+Shift+W, capture screen ⌥⇧⌘X / Ctrl+Alt+Shift+X.

## Command line

```
myshoot              start MyShoot (or open Settings if it is already running)
myshoot capture      select an area
myshoot window       click a window to capture
myshoot screen       capture the screen under the mouse
myshoot delay        capture after the configured delay
myshoot copy-last    copy the last capture again
myshoot settings     open Settings
myshoot quit         quit MyShoot
```

On Wayland, global shortcuts are set in the desktop settings: bind a key to `myshoot capture`.

## Build from source

```
cargo build --release
```

- macOS app and DMG: `packaging/macos/build_app.sh`
- Linux AppImage: `packaging/linux/build_appimage.sh`
- Windows: `cargo build --release` gives one self-contained `target/release/myshoot.exe`.

`myshoot --selftest` runs a quick check of capture, drawing, saving and every window.

## How it stays small

- No GUI framework: windows are drawn directly with tiny-skia into memory the system shows (an IOSurface on macOS, softbuffer elsewhere).
- Big screen images get memory straight from the system and give it straight back when the capture closes.
- Settings, preview and fonts only exist while they are on screen.

## Privacy

MyShoot works offline. Settings live in a small text file in your user folder; the last capture is kept in your private cache folder only until MyShoot quits, so "Copy last capture again" works.

## Licence

GPL-3.0. See [LICENSE](LICENSE).
