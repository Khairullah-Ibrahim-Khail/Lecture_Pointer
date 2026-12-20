# Lecture Pointer: user guide

## The toolbar

The toolbar floats at the bottom of the screen. Drag it anywhere by the dotted
handle on the left; it opens in the same place next time. Double-click the handle
to send it back to the bottom of the screen. The small arrow under the handle
switches between the **full** toolbar (two rows) and the **compact** one (one row).

On the far right:
- **–** minimizes the toolbar to a button on the Windows taskbar. Click that button
  (or the tray icon, or press `Ctrl+Shift+F12`) to bring it back.
- **×** closes Lecture Pointer. It turns red and asks for a second click, so one
  slip of the mouse never ends your lesson.

The toolbar never takes the keyboard from the program you present. You can click
it while PowerPoint is running and your clicker or arrow keys still change slides.

**Top row:** mouse mode, drawing tools, undo, redo, clear.
**Bottom row:** colours, line width, fill, corners, dashed lines, fading ink,
whiteboard, blackboard (with page arrows), freeze, hide drawings, save picture, copy picture.
**Right block:** highlight pointer, spotlight, magnifier, keystrokes, timer,
mouse trail, crosshair, clock, pointer and trail styles (✨), settings.

## Drawing

Pick any tool, or press `Ctrl+Shift+1`. The screen is now a drawing surface; the
mouse no longer clicks the programs underneath. Press `Esc` (or the mouse button
on the toolbar) to use the mouse normally again. Drawings stay on screen until
you clear them, so you can keep working with them visible.

| Tool | How |
|---|---|
| Pen | Drag. Hold `Shift` for a straight stroke. |
| Highlighter | Like the pen, see-through and wide. |
| Line, arrow, double arrow | Drag from start to end. `Shift` snaps to 45°. |
| Rectangle, ellipse, triangle, diamond, star, hexagon, speech bubble | Drag a box. `Shift` = equal width and height, `Ctrl` = grow from the centre. |
| Circle | Drag from the centre outwards. |
| Text | Click where the text goes, type, `Enter` to finish (`Shift+Enter` = new line, `Esc` = cancel). |
| Numbered marker | Each click places the next number. Settings → Drawing → Numbered markers: style (circle, square, map pin, outline, badge), numbering (1 2 3, A B C, a b c, i ii iii), a new palette colour for each number, and the start number. Clear starts again. |
| Stamp | Click to place ✓. Click the stamp button again to choose ✗ ★ ♥ ? !. |
| Laser | A glowing red dot with a short tail; leaves no drawing. |
| Eraser | Drag over drawings to remove them (whole drawings, not pixels). |
| Select | Click a drawing to select it, drag to move, `Delete` to remove, double-click text to edit. |

**Fill** cycles none → light → solid. **Corners** switches sharp / rounded for
rectangles and the other angled shapes. In the shapes panel (the `…` button) the
**S / M / L / XL** buttons pick how round the corners are; Settings → Drawing has an
exact *Corner size* slider. Small shapes are limited so a corner never gets bigger
than half the shape. **Fading ink** (hourglass) makes drawings
disappear by themselves after a few seconds (set the time in Settings → Drawing).

Right-click while drawing a shape cancels it. Undo and redo work across all screens.

## Boards and freeze

**Whiteboard / blackboard** cover the screen with a clean board. Use the page
arrows (or `Page Down` / `Page Up`) for more pages; each page keeps its own
drawings. Choose plain, grid, lines or dots paper in Settings.

**Freeze** takes a still picture of the screen, so you can draw on a video or a
changing page. Leaving drawing mode unfreezes.

## Pointer effects

- **Highlight**: filled circle, ring, soft glow, pulsing ring, target, small dot or rounded square around the mouse, any colour, size and opacity. Click rings in three colours.
- **Spotlight**: dims everything except an area around the mouse. Set its size and darkness.
- **Magnifier**: a lens that follows the mouse. Zoom 1.25×–8×, any size, rectangle or round.
- **Keystrokes**: shows pressed keys at the bottom (or top / corners). "Shortcuts only" hides normal typing, which is safer when you type passwords.
- **Mouse trail**: flame, rising smoke, comet, sparkle, bubbles, confetti, rainbow, neon line or electric. Pick the colour (orange fire, blue gas flame, any colour), the size and how long it lasts in Settings → Pointer & clicks. **Keep it alive when the mouse stops** (on by default): the flame keeps burning at the pointer, smoke keeps rising, sparkles keep twinkling and the lines circle the pointer; turn it off to let the effect fade out when the mouse rests. The ✨ button on the toolbar switches styles and this option quickly.
- **Trail, crosshair, clock**: in the right block of the toolbar.

All effects work in mouse mode and drawing mode, and only on the screen where the mouse is.

The effects are light on the computer: each one is a small window that only moves with the mouse, and nothing is redrawn while the mouse rests (except a resting flame or pulse, which use very little). They are safe to use during video calls, and when you share your whole screen, the people watching see them too.

## Timer

Click the timer button: pick 1–30 minutes, or set any number with − / +, or start
a stopwatch. While it runs you can pause, continue or stop it. In the last minute
the bar turns orange; at zero the timer turns red and beeps (sound can be turned
off). Position and size are in Settings → Board, timer & clock.

## Saving

The camera button saves the screen under the mouse, with your drawings but without
the toolbar or pointer effects, as a PNG in `Pictures\Lecture Pointer` (change the
folder in Settings → General). The copy button puts the same picture on the clipboard.
A message with **Open** and a folder button appears after saving.

## Settings

Right-click the tray icon → **Settings…**, or use the gear on the toolbar. Every
change is saved and applied immediately. Each section has a **Reset** button, and
General has **Reset everything**.

## Command line (clickers, Stream Deck, scripts)

Every toolbar action can also be started from the command line. If Lecture Pointer
is already running, the running copy does it; otherwise it starts and then does it.

```
"Lecture Pointer.exe" --action highlight
"Lecture Pointer.exe" --action draw --action whiteboard
```

Actions: `draw`, `drawOn`, `mouse`, `highlight`, `spotlight`, `magnifier`,
`keystrokes`, `trail`, `crosshair`, `clock`, `laser`, `whiteboard`, `blackboard`,
`boardOff`, `pageNext`, `pagePrev`, `freeze`, `clear`, `undo`, `redo`, `hide`,
`toolbar`, `showToolbar`, `hideToolbar`, `toolbarHome`, `settings`, `screenshot`, `copy`, `timer`,
`quit`, and `tool:<name>` to pick a drawing tool and start drawing (for example
`tool:rect`, `tool:ellipse`, `tool:arrow`, `tool:pen`). Unknown names are ignored.
