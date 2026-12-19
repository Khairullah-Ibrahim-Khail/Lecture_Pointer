# Platform support and known limitations

## Windows 10 / 11 (supported, tested on Windows 11 at 125% scaling)

Everything in the README works on Windows. Limitations:

- **Elevated (administrator) windows**: Windows' security boundary (UIPI) limits
  what a normal program sees of input going to an elevated window, so the pointer
  highlight and keystroke display may pause over such windows (for example Task
  Manager or an installer). Run Lecture Pointer normally; it never asks for admin
  rights. Drawing still works because the overlay takes the input itself.
- **Exclusive full-screen games / some video players** can draw above every
  normal topmost window; the overlay may be hidden behind them. PowerPoint
  slide shows, browsers in full screen (F11) and normal programs work.
- **Secure desktop** (UAC prompt, Ctrl+Alt+Del, lock screen): nothing can draw there.
- **Keystrokes typed into password fields** are shown when the mode is "All keys".
  Use "Shortcuts only" when you will type passwords in front of students.
- **AltGr**: on keyboard layouts that use AltGr (= Ctrl+Alt), AltGr characters are
  shown as `Ctrl + Alt + …` combinations.
- **Global shortcuts** already taken by another program cannot be registered;
  Settings → Shortcuts lists which ones failed so you can pick others.
- **Magnifier** shows the screen but not other magnifiers' output; it needs the
  desktop compositor (always on in Windows 10/11).
- **Screen capture** (save/copy/freeze) covers the monitor under the mouse
  (freeze captures every monitor). Protected content (DRM video) may appear black,
  as in every screenshot tool.
- The portable zip still stores settings in `%APPDATA%`.
- Monitors added or rearranged while drawing are picked up the next time drawing,
  a board, freeze or the clock is turned on.

## macOS and Linux (not supported in this version)

The code compiles a safe fallback for other systems (`platform.rs`), but the
pointer effects, keystroke display, magnifier and screen capture are Windows-only
implementations. On macOS and Linux the toolbar, drawing, boards, timer and clock
would run, but nothing in this version has been built or tested there, and no
installers are produced for them. Porting would need:

- macOS: `CGEventTap` for mouse/keys (Accessibility permission),
  `CGWindowListCreateImage`/ScreenCaptureKit for capture (Screen Recording
  permission), an `NSPanel` non-activating toolbar, and a custom lens.
- Linux X11: XInput2 for global input, XShm/XGetImage for capture; Wayland does
  not allow global input hooks or overlays over other apps without
  compositor-specific protocols.
