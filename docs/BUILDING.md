# Building Lecture Pointer

## Requirements (Windows)

- Rust (stable, MSVC toolchain): <https://rustup.rs>
- Visual Studio 2022 Build Tools with "Desktop development with C++" and a Windows 10/11 SDK
- Node.js 20 or newer
- Microsoft Edge WebView2 Runtime (already on Windows 11)

## Commands

```bash
npm install            # once
npm run app:dev        # run with hot reload (Vite on port 1430)
npm test               # TypeScript unit tests (drawing engine)
npm run test:rust      # Rust unit tests (settings, keys, shortcuts, colours)
npm run typecheck      # TypeScript type check
npm run app:build      # release exe + installers
npm run portable       # portable zip (after app:build)
```

`npm run app:build` produces:

- `src-tauri/target/release/lecture-pointer.exe`
- `src-tauri/target/release/bundle/nsis/Lecture Pointer_1.1.1_x64-setup.exe` (per-user install, no admin)
- `src-tauri/target/release/bundle/msi/Lecture Pointer_1.1.1_x64_en-US.msi`

The first bundle step downloads the WiX and NSIS tools that Tauri uses
(from GitHub); later builds use the cached copies.

`npm run portable` writes `release/Lecture-Pointer-1.1.1-portable.zip`.

## Project layout

```
src-tauri/src/
  lib.rs          app state, windows, actions, commands, tray, shortcuts
  settings.rs     settings model, defaults, validation, JSON load/save
  keys.rs         keystroke labels (combos / keys / typed text)
  platform.rs     OS facade (Windows implementation, safe stubs elsewhere)
  effects/        pointer effects: settings, shapes (highlight, click rings,
                  spotlight) and the mouse trail, drawn into pixel buffers
  win/fx.rs       the effect windows: small native layered windows + their thread
  win/hooks.rs    low-level mouse + keyboard hooks (only while needed)
  win/magnifier.rs live magnifier lens (Windows Magnification API)
  win/capture.rs  screen capture, PNG, clipboard
src/
  overlay/        per-monitor drawing surface, keystrokes, clock and timer
  toolbar/        floating toolbar (React)
  settings/       settings window (React)
  shared/         types, API wrapper, icons
tests/            Vitest tests for the drawing engine
public/icon.svg   app icon (source for the icon files)
```

## App icon

`public/icon.svg` is the only icon source. After changing it, regenerate the
Windows icon files and keep only the ones `tauri.conf.json` lists
(`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.ico`):

```bash
npx tauri icon public/icon.svg
```

## How it works

- One transparent, always-on-top **overlay window per monitor** for drawings,
  keystrokes, the clock and the timer. In mouse mode it is click-through and
  cannot take focus; in drawing mode it takes the mouse and keyboard. It is
  hidden whenever nothing needs to be shown.
- The **pointer effects** (highlight, click rings, spotlight, crosshair, trail)
  are not drawn by the web overlay. Each is a small native layered window that
  ignores the mouse: the highlight is drawn once and then only moved; the
  spotlight is a clear middle plus four plain dim rectangles; the crosshair is
  two one-colour lines; the trail window is resized each frame to just fit the
  trail. One thread (`win/fx.rs`) owns them. The mouse hook wakes it; it updates
  everything once per screen refresh (all moves in one `DeferWindowPos` batch)
  and sleeps when nothing changes. A full-screen web overlay had to repaint the
  whole screen on every mouse move, which used most of a CPU core and slowed
  video calls.
- All windows share the WebView2 option `--disable-direct-composition`: with it a
  frame of a full-screen see-through window costs about 2.5 times less CPU, and
  the overlay stays properly see-through.
- The **toolbar** is a non-focusable window, so clicking it never takes focus from
  the presentation program.
- The low-level mouse hook is installed only while a pointer effect or the
  keystroke display is on. It only wakes the effects thread; no mouse position
  is sent to the web windows on every move.
- The **keyboard hook** is installed only while the keystroke display is on.
  Characters are produced with `ToUnicodeEx` in the foreground window's layout,
  using the flag that leaves dead-key state untouched.
- The **magnifier** is a native layered window with the Windows magnifier control,
  excluded from its own source, updated at about 60 fps only while it is on.
- **Freeze / save / copy** hide our own visuals for one frame, capture with GDI,
  then restore them.
- Rust owns settings and run-time state and broadcasts both to every window;
  undo/redo order across monitors is kept in Rust.
- Settings changes are applied one at a time (read, change, save under one lock),
  so a toolbar click and a shortcut pressed together never undo each other.
- Activating an overlay lifts the toolbar back above it, so the toolbar is never
  hidden behind the drawing surface.
