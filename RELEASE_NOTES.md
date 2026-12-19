## MyShoot 3.0.0

MyShoot is back on its fast C++ (Qt) engine, now with the full 2.0 toolbar. The Rust rewrite (2.0.0)
stays available on the `rust-2.x` branch and its release page.

### New compared to 1.0.1

- **Toolbar**: Move, Rectangle, Filled box, Arrow, Pen, Marker, Text, Number, Pixelate, then the
  colours, Undo, and Pin, Save and Copy.
- **Colours**: red, orange, green, blue, white, black and one custom colour (keys 1 to 7).
- **Custom colour picker**: colour square, hue bar, hex field, eyedropper and recent colours.
- **Save**: Ctrl+S (Cmd+S on macOS) writes a PNG to `Pictures/MyShoot`. The folder can be changed in
  Settings and files are never overwritten. The tray menu has "Open Screenshots Folder".
- **Pin**: Ctrl+P (Cmd+P) keeps the capture on top of your screen. Drag to move, scroll to zoom,
  double-click or Esc to close.
- **Fixed**: MyShoot no longer crashes when it quits.

### Removed

- The Invert tool.
- Command-line options (`gui`, `config`, `--delay`) and the Linux D-Bus service. Starting MyShoot
  again while it runs takes a screenshot instead.

### Downloads

| System | File |
| --- | --- |
| Windows 10/11 (64-bit) | `MyShoot-windows-x64.exe`: one portable file, double-click to start |
| macOS 13+ (Apple Silicon and Intel) | `MyShoot-macos-universal.dmg` |
| Linux x86_64 | `MyShoot-x86_64.AppImage` |

`SHA256SUMS.txt` lists the checksums of all files.

The apps are not code-signed, so Windows SmartScreen and macOS show a warning the first time.
On macOS, allow Screen Recording when asked, then quit and reopen MyShoot.
