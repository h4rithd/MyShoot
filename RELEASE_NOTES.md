MyShoot 2 is a full rewrite in Rust. It is a new app, written from scratch: no Flameshot and no Qt code is left.

## Downloads

| System | File | How to start |
| --- | --- | --- |
| Windows 10 / 11 | `MyShoot-windows-x64.exe` | One file. Double-click it; MyShoot appears in the system tray. |
| macOS 11 or newer (Apple Silicon and Intel) | `MyShoot-macos-universal.dmg` | Drag MyShoot to Applications. It lives in the menu bar only, with no Dock icon. |
| Linux (X11 and Wayland) | `MyShoot-x86_64.AppImage` | `chmod +x` and run. |

`SHA256SUMS.txt` lists the checksum of every file.

## What is new

- One toolbar under the selection: move, rectangle, filled box, arrow, pen, highlighter, text, step numbers, pixelate, 6 colours plus a custom colour (hex code, colour square, eyedropper), undo, pin, save, copy.
- Click a window to capture exactly that window.
- Magnifier with the pixel colour under the cursor (press C to copy its hex code).
- Preview in the corner after each capture, with Save, Pin and Open.
- Pin a capture on top of other windows.
- A new Settings window with five short pages, including shortcuts you can record.
- Much smaller: 1.8 MB for Windows, 2.1 MB for the macOS DMG and 2.7 MB for the AppImage (1.x was 20 to 30 MB). On macOS it uses about 14 MB of memory while idle (1.x: 19 MB), and memory goes straight back down after each capture.

## Shortcuts (change them in Settings)

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| Capture area | ⇧⌘X | Ctrl+Shift+X |
| Capture window | ⌥⇧⌘W | Ctrl+Alt+Shift+W |
| Capture screen | ⌥⇧⌘X | Ctrl+Alt+Shift+X |

On Wayland, add a shortcut in your desktop settings that runs `myshoot capture`.

## Notes

- macOS asks for Screen Recording permission the first time. Allow it, then reopen MyShoot.
- The apps are not signed with a paid certificate. Windows SmartScreen may ask once ("More info", then "Run anyway"); on macOS, right-click the app and choose Open the first time.
- The old 1.x version (C++ and Qt) stays available on the `legacy-qt-1.x` branch and in the earlier releases.
