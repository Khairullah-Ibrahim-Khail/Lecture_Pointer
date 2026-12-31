# Lecture Pointer

**Developed by [Khairullah Ibrahim Khail](https://github.com/Khairullah-Ibrahim-Khail)**

**Point, highlight and draw on your screen while you teach.**

Lecture Pointer is a free Windows tool for teachers, trainers and online tutors.
It works on top of any program — PowerPoint, PDF readers, browsers, code editors,
Zoom or Teams screen sharing — so your students always see exactly what you mean.

![Shapes, arrows, markers and text drawn on the whiteboard](docs/images/whiteboard.png)

## Features

### Keep attention on the pointer
- **Pointer highlight** — a filled circle, ring, soft glow, pulsing ring, target, dot or rounded square follows the mouse.
- **Click rings** — every click shows a ring (different colours for the left, right and middle button).
- **Spotlight** — dims the whole screen except a circle or rounded square around the mouse.
- **Magnifier** — a live zoom lens (rectangle or round) that follows the mouse; clicks go straight through it.
- **Keystroke display** — shows shortcuts such as `Ctrl + C`, or what you type, in your own keyboard layout. "Shortcuts only" mode never shows normal typing (safe for passwords).
- **Mouse trail** — flame, rising smoke, comet, sparkle, bubbles, confetti, rainbow, neon line or electric, in any colour, size and length. It can keep burning (or sparkling, circling …) while the mouse rests, or fade out — your choice.
- **Crosshair guide lines** across the whole screen.
- **Light on your computer** — the pointer effects are small native windows that only move with the mouse. They use about 1–3 % of one processor core even while the mouse moves, so they stay smooth during video calls and screen sharing. Hidden parts give their memory back to Windows, so the whole app needs about 90 MB (Task Manager's "Memory" column) when you are not drawing.

### Draw on the screen
- **Pen** with adjustable smoothing, and **highlighter**.
- **Line, arrow, double arrow**.
- **Rectangle, ellipse, circle (from the centre), triangle, diamond, star, hexagon, speech bubble**.
- **Sharp or rounded corners**, with an adjustable corner size (S / M / L / XL, or an exact slider in Settings).
- **Fill**: none, light or solid. **Dashed lines**. 8-colour palette plus any colour, 4 line widths.
- **Text**, **stamps** (✓ ✗ ★ ♥ ? !) and **numbered markers** that count by themselves: circle, square, map pin, outline or badge; 1 2 3, A B C, a b c or i ii iii; optionally a new colour for each number.
- **Laser pointer** with a fading trail, and **fading ink** that disappears by itself.
- **Select, move and delete** drawings, **object eraser**, **undo / redo**, **clear**, **hide / show**.
- Hold `Shift` for straight lines, squares and circles; hold `Ctrl` to draw shapes from the centre.

### Boards and presenting
- **Whiteboard** and **blackboard** with several pages and plain, grid, lined or dotted paper.

![The blackboard](docs/images/blackboard.png)

- **Freeze the screen** to draw on a paused video or a moving page.
- **Countdown timer** with a progress bar and an optional beep, a **stopwatch**, and an on-screen **clock**.
- **Save** the screen with your drawings as a PNG picture, or **copy** it to the clipboard.

### Made for real classrooms
- A floating **toolbar** (full or compact) that never takes keyboard focus, so a presentation clicker and the arrow keys keep controlling PowerPoint. Drag it anywhere (it remembers the place), minimize it to the taskbar, or close the app from it.
- Global **shortcuts** you can change, a tray icon, and **start with Windows**.
- Each monitor gets its own drawing layer, and display scaling (125 %, 150 % …) is handled.
- **Command line actions** for clickers, Stream Deck and scripts.

![The toolbar](docs/images/toolbar.png)

## Download and install

Download from the [Releases](https://github.com/Khairullah-Ibrahim-Khail/Lecture_Pointer/releases) page:

| File | Use it when |
|---|---|
| `Lecture Pointer_1.1.2_x64-setup.exe` | Normal install for your own user account. No administrator rights needed. |
| `Lecture Pointer_1.1.2_x64_en-US.msi` | IT departments and Group Policy installs. |
| `Lecture-Pointer-1.1.2-portable.zip` | No installation: unzip and run `Lecture Pointer.exe` (for example from a USB stick). |

Requires Windows 10 or 11 (64-bit) and the Microsoft Edge WebView2 Runtime, which
Windows 11 and updated Windows 10 already include. The setup.exe installs it if it is missing.

## Quick start

1. Start **Lecture Pointer**. The toolbar appears at the bottom of the screen and an icon appears in the tray.
2. Press `Ctrl+Shift+1` (or click a drawing tool) to draw. Press `Esc` to go back to using the mouse normally.
3. Press `Ctrl+Shift+2` for the pointer highlight or `Ctrl+Shift+3` for the spotlight.
4. Open **Settings** from the gear button or the tray icon to change colours, sizes, shortcuts and more.

## Keyboard shortcuts

These work in every program and can be changed in Settings → Shortcuts.

| Keys | Action |
|---|---|
| `Ctrl+Shift+1` | Draw on the screen / back to the mouse |
| `Ctrl+Shift+2` | Pointer highlight on / off |
| `Ctrl+Shift+3` | Spotlight on / off |
| `Ctrl+Shift+4` | Magnifier on / off |
| `Ctrl+Shift+5` | Keystroke display on / off |
| `Ctrl+Shift+6` | Laser pointer |
| `Ctrl+Shift+7` / `Ctrl+Shift+8` | Whiteboard / blackboard |
| `Ctrl+Shift+9` | Freeze the screen |
| `Ctrl+Shift+0` | Clear all drawings |
| `Ctrl+Shift+F12` | Show / hide the toolbar |

While drawing:

| Keys | Action |
|---|---|
| `Esc` | Back to the mouse |
| `Ctrl+Z` / `Ctrl+Y` | Undo / redo |
| `1` – `8` | Pick a palette colour |
| `[` / `]` | Thinner / thicker line |
| `Delete` | Delete the selected drawing |
| `P H L A D R E C G T N S K X V` | Pen, highlighter, line, arrow, double arrow, rectangle, ellipse, circle, triangle, text, numbered marker, stamp, laser, eraser, select |
| `W` / `B` | Whiteboard / blackboard |
| `Page Down` / `Page Up` | Next / previous board page |
| `F` | Freeze the screen |

## Command line

Every action can be started from the command line. If Lecture Pointer is already
running, the running copy carries it out.

```bat
"Lecture Pointer.exe" --action highlight
"Lecture Pointer.exe" --action whiteboard --action tool:rect
```

See the [user guide](docs/USER-GUIDE.md#command-line-clickers-stream-deck-scripts) for the full list.

## Privacy

Lecture Pointer works completely offline. It sends nothing over the network, has
no telemetry or accounts, and never needs administrator rights.

- Settings: `%APPDATA%\app.lecturepointer.desktop\settings.json`
- Troubleshooting log (errors only, never keystrokes): `%LOCALAPPDATA%\app.lecturepointer.desktop\logs`
- Keystrokes are only drawn on the screen while that feature is on, and are never stored.

## Build from source

You need Rust (MSVC toolchain), Visual Studio 2022 Build Tools with
"Desktop development with C++", and Node.js 20 or newer.

```bash
npm install
npm run app:dev      # run with hot reload
npm test             # drawing engine tests
npm run test:rust    # Rust tests
npm run app:build    # release exe, setup.exe and MSI
npm run portable     # portable zip (after app:build)
```

Details are in [docs/BUILDING.md](docs/BUILDING.md).

## Project structure

```
src-tauri/        Rust backend (Tauri 2): windows, settings, shortcuts, tray,
                  mouse/keyboard hooks, pointer effects, magnifier, screen capture
src/overlay/      the transparent drawing layer and its canvas engine
src/toolbar/      the floating toolbar (React)
src/settings/     the settings window (React)
src/shared/       types, icons and helpers shared by the windows
tests/            unit tests for the drawing engine
docs/             user guide, build guide, platform notes
scripts/          portable zip builder
```

## Documentation

- [User guide](docs/USER-GUIDE.md)
- [Building from source](docs/BUILDING.md)
- [Platform support and limitations](docs/PLATFORM-SUPPORT.md)

## License

[MIT](LICENSE)
