<p align="center">
  <img src="data/img/brand/myshoot-256.png" width="112" alt="MyShoot logo">
</p>

<h1 align="center">MyShoot</h1>

<p align="center">
  A minimal, offline screenshot tool. Select, annotate, and it is on your clipboard.<br>
  <sub>Inspired by and built on <a href="https://github.com/flameshot-org/flameshot">Flameshot</a>.</sub>
</p>

---

## What it does

MyShoot runs quietly in the background (on macOS it lives only in the menu bar, with no Dock icon).
Press the shortcut, drag over the area you want, annotate it, and press Enter. The screenshot is on
your clipboard. Save it as a PNG or pin it on top of your screen with one more key.

- **One shortcut**: <kbd>Cmd</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on macOS, <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> on Windows and Linux.
- **Toolbar**: Move, Rectangle, Filled box, Arrow, Pen, Marker, Text, Number and Pixelate, then the
  colours, Undo, and Pin, Save and Copy.
- **Colours**: red, orange, green, blue, white and black, plus one custom colour. The custom colour
  picker has a colour square, a hue bar, a hex field (`#RRGGBB`), an eyedropper that picks a colour
  from the screen, and your recent colours.
- **Copy, Save, Pin**: every capture is copied to the clipboard. Save also writes a PNG to
  `Pictures/MyShoot` (you can change the folder in Settings; files are never overwritten). Pin keeps the
  image floating above other windows: drag to move, scroll to zoom, double-click or <kbd>Esc</kbd> to close.
- **Fully offline**: no update checks, no uploads, no telemetry.
- **Multi-monitor aware**: with two or more monitors, a picker lets you choose which screen to capture.
- **Full quality**: native resolution PNG (Retina and HiDPI included).
- **Fast and light**: the capture opens in about 0.3 s. On a 5K Mac it uses about 12 MB in the
  background and gives the capture memory back as soon as the capture closes.

## Using it

| Action | How |
| --- | --- |
| Start a capture | <kbd>Cmd</kbd>/<kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd>, click the tray icon, or start MyShoot again |
| Select an area | Drag with the mouse |
| Pick a tool | Click it, or press <kbd>M</kbd> move, <kbd>R</kbd> rectangle, <kbd>F</kbd> filled box, <kbd>A</kbd> arrow, <kbd>P</kbd> pen, <kbd>H</kbd> marker, <kbd>T</kbd> text, <kbd>N</kbd> number, <kbd>B</kbd> pixelate |
| Pick a colour | Click it, or press <kbd>1</kbd> to <kbd>6</kbd> |
| Custom colour | Click the rainbow swatch, press <kbd>7</kbd>, or right-click. Type a hex value and press <kbd>Enter</kbd> |
| Change size | Mouse wheel |
| Undo / Redo | <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> |
| Tool options | <kbd>Space</kbd> |
| **Copy and close** | <kbd>Enter</kbd>, <kbd>Ctrl</kbd>+<kbd>C</kbd>, <kbd>Esc</kbd> or double-click |
| **Save** (and copy) | <kbd>Ctrl</kbd>+<kbd>S</kbd> |
| **Pin** (and copy) | <kbd>Ctrl</kbd>+<kbd>P</kbd> |
| Close without copying | Clear the selection with <kbd>Ctrl</kbd>+<kbd>Backspace</kbd>, then <kbd>Esc</kbd> |

On macOS, <kbd>Ctrl</kbd> in this table means <kbd>Cmd</kbd>.

MyShoot has no command-line options. Running `myshoot` while it is already running starts a capture,
which is how you bind a shortcut on Wayland.

## Download

Get the latest version from the **[Releases page](https://github.com/h4rithd/MyShoot/releases/latest)**.

| System | File | How to install |
| --- | --- | --- |
| **Windows 10/11 (64-bit)** | `MyShoot-windows-x64.exe` | Portable, nothing to install. Put it anywhere (for example your Desktop or Documents) and double-click it. Runs as a normal user, no admin rights needed. |
| **macOS 13+ (Apple Silicon and Intel)** | `MyShoot-macos-universal.dmg` | Open the DMG and drag MyShoot to Applications. See the first-launch notes below. |
| **Linux (x86_64)** | `MyShoot-x86_64.AppImage` | `chmod +x MyShoot-x86_64.AppImage` and run it. |

### macOS first launch

1. The app is not notarized by Apple, so the first time right-click MyShoot in Applications and choose **Open**, then **Open** again.
2. Press <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>X</kbd>. macOS asks for **Screen Recording** permission: allow it in
   System Settings > Privacy & Security > Screen & System Audio Recording, then quit and reopen MyShoot.
3. After **updating** MyShoot, macOS may keep showing black captures because the permission belongs to the old build.
   MyShoot detects this and explains it: remove MyShoot from that list with the minus button, add it again, and reopen it.

### Windows notes

- MyShoot runs from the tray (the arrow next to the clock). Right-click the icon for Settings or Quit.
- To start it automatically when you sign in, open Settings and turn on **Launch at login**. This only
  writes to your own user account (no admin rights).
- Windows SmartScreen may warn the first time because the exe is not code-signed: choose **More info** >
  **Run anyway**.
- If you move the exe later, turn **Launch at login** off and on again so it points to the new place.

### Linux notes

- **X11**: the <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>X</kbd> shortcut is registered automatically.
- **Wayland**: compositors do not allow apps to grab global shortcuts. Add a custom shortcut in your
  desktop settings that runs `/path/to/MyShoot-x86_64.AppImage` on <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>X</kbd>.
  Capturing uses the desktop portal, so your desktop may ask for permission the first time.

## Build from source

You need CMake 3.22+, Ninja (optional but faster), a C++20 compiler and **Qt 6.5 or newer**
(Core, Gui, Widgets, Svg; plus DBus on Linux). Two small libraries, KDSingleApplication and QHotkey,
are downloaded automatically by CMake the first time you configure.

```bash
git clone https://github.com/h4rithd/MyShoot.git
cd MyShoot
```

### macOS

```bash
brew install qt cmake ninja
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build --parallel
cmake --build build --target create_dmg   # build/MyShoot-<version>-macos.dmg
```

The app itself is at `build/src/MyShoot.app`.

### Windows (64-bit)

Install Visual Studio 2022 (C++ workload), [Qt 6](https://www.qt.io/download-qt-installer) for MSVC 2022 64-bit
and CMake. Then, in an "x64 Native Tools Command Prompt for VS 2022":

```bat
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH=C:\Qt\6.8.3\msvc2022_64
cmake --build build --parallel
```

This gives `build\src\MyShoot.exe` with the Qt DLLs copied next to it. The released single-file
`MyShoot-windows-x64.exe` is linked against a static build of Qt instead; the `windows` job in
[`.github/workflows/build.yml`](.github/workflows/build.yml) shows exactly how it is made.

### Linux (Debian/Ubuntu)

```bash
sudo apt install build-essential cmake ninja-build qt6-base-dev qt6-svg-dev libx11-dev libgl1-mesa-dev
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build --parallel
sudo cmake --install build        # installs the myshoot command, desktop entry and icons
```

To produce the AppImage yourself, follow the `linux` job in
[`.github/workflows/build.yml`](.github/workflows/build.yml).

### Automated builds

Every push to `main` builds Windows, macOS and Linux in GitHub Actions (download them from the
workflow run's artifacts). Pushing a tag such as `v3.0.0` also publishes a release with all files attached.

## Author

Developed by **Harith Dilshan** aka **[h4rithd](https://github.com/h4rithd)**.

## Credits

MyShoot is a personal redesign of **[Flameshot](https://github.com/flameshot-org/flameshot)**,
the powerful open source screenshot tool by Alejandro Sirgo Rica, Jeremy Borgman and the Flameshot
contributors. The capture engine, editing tools and almost all of the hard work come from them.
MyShoot trims the feature set, removes networking, and puts a new interface on top.
If you want the full-featured tool, please use and support Flameshot.

Also used: [KDSingleApplication](https://github.com/KDAB/KDSingleApplication) by KDAB,
[QHotkey](https://github.com/Skycoder42/QHotkey) by Skycoder42, and
[Material Design icons](https://github.com/google/material-design-icons) by Google (Apache 2.0).

## License

GPL-3.0-or-later, the same license as Flameshot. See [LICENSE](LICENSE). Source files keep their
original copyright notices.
