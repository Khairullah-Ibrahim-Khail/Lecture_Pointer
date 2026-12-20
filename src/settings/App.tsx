import { open as openDialog } from '@tauri-apps/plugin-dialog';
import {
  Brush,
  Clock,
  Flashlight,
  FolderOpen,
  Info,
  Keyboard,
  MousePointerClick,
  Presentation,
  RotateCcw,
  SlidersHorizontal,
  ZoomIn,
  type LucideProps,
} from 'lucide-react';
import { useEffect, useRef, useState, type ComponentType } from 'react';
import { api, errorText, on } from '../shared/api';
import { TOOL_INFO } from '../shared/icons';
import type { Patch, Settings, ShortcutAction, Tool } from '../shared/types';
import { useLive, useToasts } from '../shared/useLive';
import { Button, ColorInput, Kbd, Row, Section, Segmented, Slider, Toggle } from './ui';

const DEVELOPER = 'Khairullah Ibrahim Khail';

type Page = 'pointer' | 'spotlight' | 'magnifier' | 'keys' | 'drawing' | 'board' | 'shortcuts' | 'general' | 'about';

const PAGES: { id: Page; label: string; icon: ComponentType<LucideProps> }[] = [
  { id: 'pointer', label: 'Pointer & clicks', icon: MousePointerClick },
  { id: 'spotlight', label: 'Spotlight', icon: Flashlight },
  { id: 'magnifier', label: 'Magnifier', icon: ZoomIn },
  { id: 'keys', label: 'Keystrokes', icon: Keyboard },
  { id: 'drawing', label: 'Drawing', icon: Brush },
  { id: 'board', label: 'Board, timer & clock', icon: Presentation },
  { id: 'shortcuts', label: 'Shortcuts', icon: Clock },
  { id: 'general', label: 'General', icon: SlidersHorizontal },
  { id: 'about', label: 'Help & about', icon: Info },
];

export function App() {
  const { settings: s, runtime: r } = useLive();
  const { toasts } = useToasts();
  const [page, setPage] = useState<Page>('pointer');
  const [error, setError] = useState('');

  const patch = (p: Patch<Settings>) =>
    api.patch(p).then(
      () => setError(''),
      (e) => setError(errorText(e)),
    );
  const action = (name: string) => api.action(name).catch((e) => setError(errorText(e)));
  const reset = (section: string) => api.reset(section).catch((e) => setError(errorText(e)));

  if (!s || !r) return <div className="loading">Loading…</div>;

  const props = { s, patch, action, reset, setError };
  return (
    <div className="app">
      <nav>
        <div className="brand">
          <img src="/icon.svg" alt="" />
          <div>
            <b>Lecture Pointer</b>
            <small>Developed by {DEVELOPER}</small>
          </div>
        </div>
        {PAGES.map((p) => (
          <button key={p.id} className={page === p.id ? 'on' : ''} onClick={() => setPage(p.id)}>
            <p.icon size={17} />
            {p.label}
          </button>
        ))}
        <div className="nav-foot">
          <Button kind="primary" onClick={() => void action('showToolbar')}>
            Show toolbar
          </Button>
        </div>
      </nav>
      <main>
        {error && <div className="banner error">{error}</div>}
        {toasts.map((t) => (
          <div key={t.id} className={`banner ${t.kind}`}>
            {t.text}
            {t.path && (
              <button className="link" onClick={() => void api.openPath(t.path!)}>
                Open
              </button>
            )}
          </div>
        ))}
        {page === 'pointer' && <PointerPage {...props} />}
        {page === 'spotlight' && <SpotlightPage {...props} />}
        {page === 'magnifier' && <MagnifierPage {...props} />}
        {page === 'keys' && <KeysPage {...props} />}
        {page === 'drawing' && <DrawingPage {...props} />}
        {page === 'board' && <BoardPage {...props} />}
        {page === 'shortcuts' && <ShortcutsPage {...props} />}
        {page === 'general' && <GeneralPage {...props} />}
        {page === 'about' && <AboutPage />}
      </main>
    </div>
  );
}

interface PageProps {
  s: Settings;
  patch: (p: Patch<Settings>) => Promise<void>;
  action: (name: string) => Promise<void>;
  reset: (section: string) => Promise<unknown>;
  setError: (e: string) => void;
}

const ResetBtn = ({ onClick }: { onClick: () => void }) => (
  <Button kind="ghost" onClick={onClick} title="Back to the default values">
    <RotateCcw size={14} /> Reset
  </Button>
);

// ------------------------------------------------------------------ pages

const TRAIL_PRESETS: [string, string][] = [
  ['Fire orange', '#ff7a18'],
  ['Gas blue', '#2f8cff'],
  ['Magic green', '#35e06b'],
  ['Purple', '#b44dff'],
  ['Pink', '#ff4fa3'],
  ['Gold', '#ffd60a'],
  ['White', '#f2f2f2'],
  ['Dark grey (smoke)', '#5b5b66'],
];

function PointerPage({ s, patch, reset }: PageProps) {
  const h = s.highlight;
  return (
    <>
      <h1>Pointer & clicks</h1>
      <p className="lead">A coloured circle follows the mouse so everyone can find it. Clicks show as rings.</p>
      <Section title="Highlight the pointer" right={<ResetBtn onClick={() => void reset('highlight')} />}>
        <Row label="Highlight on" hint={`Shortcut: ${s.shortcuts.highlight || 'none'}`}>
          <Toggle value={h.enabled} onChange={(v) => void patch({ highlight: { enabled: v } })} />
        </Row>
        <Row label="Shape">
          <Segmented
            value={h.shape}
            options={[
              { value: 'circle', label: 'Filled circle' },
              { value: 'ring', label: 'Ring' },
              { value: 'glow', label: 'Soft glow' },
              { value: 'pulse', label: 'Pulsing ring' },
              { value: 'target', label: 'Target' },
              { value: 'dot', label: 'Small dot' },
              { value: 'square', label: 'Rounded square' },
            ]}
            onChange={(v) => void patch({ highlight: { shape: v } })}
          />
        </Row>
        <Row label="Size">
          <Slider value={h.size} min={16} max={300} unit=" px" onChange={(v) => void patch({ highlight: { size: v } })} />
        </Row>
        <Row label="Colour">
          <ColorInput value={h.color} onChange={(v) => void patch({ highlight: { color: v } })} />
        </Row>
        <Row label="Opacity">
          <Slider value={h.opacity} min={0.05} max={1} step={0.05} format={(v) => `${Math.round(v * 100)}%`} onChange={(v) => void patch({ highlight: { opacity: v } })} />
        </Row>
        <Row label="Ring thickness">
          <Slider value={h.ringWidth} min={1} max={16} unit=" px" onChange={(v) => void patch({ highlight: { ringWidth: v } })} />
        </Row>
      </Section>
      <Section title="Click rings" desc="Shown while the highlight is on.">
        <Row label="Show clicks">
          <Toggle value={h.clicks} onChange={(v) => void patch({ highlight: { clicks: v } })} />
        </Row>
        <Row label="Left click">
          <ColorInput value={h.leftColor} onChange={(v) => void patch({ highlight: { leftColor: v } })} />
        </Row>
        <Row label="Right click">
          <ColorInput value={h.rightColor} onChange={(v) => void patch({ highlight: { rightColor: v } })} />
        </Row>
        <Row label="Middle click">
          <ColorInput value={h.middleColor} onChange={(v) => void patch({ highlight: { middleColor: v } })} />
        </Row>
      </Section>
      <Section title="Extra pointer effects">
        <Row label="Mouse trail" hint="An effect that follows the pointer.">
          <Toggle value={s.extras.trail} onChange={(v) => void patch({ extras: { trail: v } })} />
        </Row>
        <Row label="Trail style">
          <Segmented
            value={s.extras.trailStyle}
            options={[
              { value: 'flame', label: 'Flame' },
              { value: 'smoke', label: 'Rising smoke' },
              { value: 'comet', label: 'Comet' },
              { value: 'sparkle', label: 'Sparkle' },
              { value: 'bubbles', label: 'Bubbles' },
              { value: 'confetti', label: 'Confetti' },
              { value: 'rainbow', label: 'Rainbow' },
              { value: 'line', label: 'Neon line' },
              { value: 'electric', label: 'Electric' },
            ]}
            onChange={(v) => void patch({ extras: { trailStyle: v, trail: true } })}
          />
        </Row>
        <Row label="Trail colour" hint="Flame: orange is classic fire, blue is a gas flame. Rainbow ignores the colour.">
          <div className="buttons">
            <ColorInput value={s.extras.trailColor} onChange={(v) => void patch({ extras: { trailColor: v } })} />
            {TRAIL_PRESETS.map(([name, c]) => (
              <button key={c} className="preset" title={name} style={{ background: c }} onClick={() => void patch({ extras: { trailColor: c } })} />
            ))}
          </div>
        </Row>
        <Row
          label="Keep it alive when the mouse stops"
          hint="On: the flame keeps burning, smoke keeps rising, sparkles keep twinkling and lines circle the pointer. Off: the effect fades out when the mouse stops."
        >
          <Toggle value={s.extras.trailIdle} onChange={(v) => void patch({ extras: { trailIdle: v } })} />
        </Row>
        <Row label="Trail size">
          <Slider value={s.extras.trailSize} min={0.4} max={3} step={0.1} format={(v) => `${Math.round(v * 100)}%`} onChange={(v) => void patch({ extras: { trailSize: v } })} />
        </Row>
        <Row label="Trail length" hint="How long the trail stays behind the pointer.">
          <Slider value={s.extras.trailLength} min={150} max={2500} step={50} format={(v) => `${(v / 1000).toFixed(2)} s`} onChange={(v) => void patch({ extras: { trailLength: v } })} />
        </Row>
        <Row label="Crosshair guide lines" hint="Thin lines across the whole screen through the pointer.">
          <Toggle value={s.extras.crosshair} onChange={(v) => void patch({ extras: { crosshair: v } })} />
        </Row>
        <Row label="Crosshair colour">
          <ColorInput value={s.extras.crosshairColor} onChange={(v) => void patch({ extras: { crosshairColor: v } })} />
        </Row>
      </Section>
    </>
  );
}

function SpotlightPage({ s, patch, reset }: PageProps) {
  const sp = s.spotlight;
  return (
    <>
      <h1>Spotlight</h1>
      <p className="lead">Darkens the screen except a bright area around the mouse.</p>
      <Section title="Spotlight" right={<ResetBtn onClick={() => void reset('spotlight')} />}>
        <Row label="Spotlight on" hint={`Shortcut: ${s.shortcuts.spotlight || 'none'}`}>
          <Toggle value={sp.enabled} onChange={(v) => void patch({ spotlight: { enabled: v } })} />
        </Row>
        <Row label="Shape">
          <Segmented
            value={sp.shape}
            options={[
              { value: 'circle', label: 'Circle' },
              { value: 'square', label: 'Rounded square' },
            ]}
            onChange={(v) => void patch({ spotlight: { shape: v } })}
          />
        </Row>
        <Row label="Size (radius)">
          <Slider value={sp.radius} min={40} max={900} unit=" px" onChange={(v) => void patch({ spotlight: { radius: v } })} />
        </Row>
        <Row label="Darkness">
          <Slider value={sp.dim} min={0.1} max={1} step={0.05} format={(v) => `${Math.round(v * 100)}%`} onChange={(v) => void patch({ spotlight: { dim: v } })} />
        </Row>
        <Row label="Shade colour">
          <ColorInput value={sp.color} onChange={(v) => void patch({ spotlight: { color: v } })} />
        </Row>
        <Row label="Soft edge">
          <Toggle value={sp.soft} onChange={(v) => void patch({ spotlight: { soft: v } })} />
        </Row>
      </Section>
    </>
  );
}

function MagnifierPage({ s, patch, reset }: PageProps) {
  const m = s.magnifier;
  return (
    <>
      <h1>Magnifier</h1>
      <p className="lead">A live lens that follows the mouse and makes things bigger. Clicks go through it.</p>
      <Section title="Magnifier" right={<ResetBtn onClick={() => void reset('magnifier')} />}>
        <Row label="Magnifier on" hint={`Shortcut: ${s.shortcuts.magnifier || 'none'}`}>
          <Toggle value={m.enabled} onChange={(v) => void patch({ magnifier: { enabled: v } })} />
        </Row>
        <Row label="Zoom">
          <Slider value={m.zoom} min={1.25} max={8} step={0.25} format={(v) => `${v.toFixed(2)}×`} onChange={(v) => void patch({ magnifier: { zoom: v } })} />
        </Row>
        <Row label="Lens width">
          <Slider value={m.width} min={120} max={1600} step={10} unit=" px" onChange={(v) => void patch({ magnifier: { width: v } })} />
        </Row>
        <Row label="Lens height">
          <Slider value={m.height} min={80} max={1200} step={10} unit=" px" onChange={(v) => void patch({ magnifier: { height: v } })} />
        </Row>
        <Row label="Round lens">
          <Toggle value={m.round} onChange={(v) => void patch({ magnifier: { round: v } })} />
        </Row>
        <Row label="Border colour">
          <ColorInput value={m.borderColor} onChange={(v) => void patch({ magnifier: { borderColor: v } })} />
        </Row>
        <Row label="Border width">
          <Slider value={m.borderWidth} min={0} max={12} unit=" px" onChange={(v) => void patch({ magnifier: { borderWidth: v } })} />
        </Row>
      </Section>
    </>
  );
}

function KeysPage({ s, patch, reset }: PageProps) {
  const k = s.keystrokes;
  return (
    <>
      <h1>Keystrokes</h1>
      <p className="lead">
        Shows the keys you press, so students can follow shortcuts. Keys are only drawn on the screen; nothing is saved or sent anywhere.
      </p>
      <Section title="Keystroke display" right={<ResetBtn onClick={() => void reset('keystrokes')} />}>
        <Row label="Show keystrokes" hint={`Shortcut: ${s.shortcuts.keystrokes || 'none'}`}>
          <Toggle value={k.enabled} onChange={(v) => void patch({ keystrokes: { enabled: v } })} />
        </Row>
        <Row label="What to show" hint="“Shortcuts only” never shows typed text, which is safer when you type passwords.">
          <Segmented
            value={k.mode}
            options={[
              { value: 'all', label: 'All keys' },
              { value: 'shortcuts', label: 'Shortcuts only' },
            ]}
            onChange={(v) => void patch({ keystrokes: { mode: v } })}
          />
        </Row>
        <Row label="Position">
          <Segmented
            value={k.position}
            options={[
              { value: 'bottom', label: 'Bottom' },
              { value: 'top', label: 'Top' },
              { value: 'bottom-left', label: 'Bottom left' },
              { value: 'bottom-right', label: 'Bottom right' },
            ]}
            onChange={(v) => void patch({ keystrokes: { position: v } })}
          />
        </Row>
        <Row label="Style">
          <Segmented
            value={k.style}
            options={[
              { value: 'dark', label: 'Dark' },
              { value: 'light', label: 'Light' },
              { value: 'accent', label: 'Colour' },
            ]}
            onChange={(v) => void patch({ keystrokes: { style: v } })}
          />
        </Row>
        <Row label="Text size">
          <Slider value={k.size} min={14} max={80} unit=" px" onChange={(v) => void patch({ keystrokes: { size: v } })} />
        </Row>
        <Row label="Stays on screen for">
          <Slider value={k.durationMs} min={500} max={10000} step={100} format={(v) => `${(v / 1000).toFixed(1)} s`} onChange={(v) => void patch({ keystrokes: { durationMs: v } })} />
        </Row>
      </Section>
    </>
  );
}

function DrawingPage({ s, patch, reset }: PageProps) {
  const p = s.pen;
  const setPalette = (i: number, c: string) => {
    const next = [...p.palette];
    next[i] = c;
    void patch({ pen: { palette: next } });
  };
  return (
    <>
      <h1>Drawing</h1>
      <p className="lead">Pen, shapes, text and markers drawn on top of any program. These values are also changed from the toolbar.</p>
      <Section title="Pen and shapes" right={<ResetBtn onClick={() => void reset('pen')} />}>
        <Row label="Tool">
          <select value={p.tool} onChange={(e) => void patch({ pen: { tool: e.target.value as Tool } })}>
            {(Object.keys(TOOL_INFO) as Tool[]).map((t) => (
              <option key={t} value={t}>
                {TOOL_INFO[t].label}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Colour">
          <ColorInput value={p.color} onChange={(v) => void patch({ pen: { color: v } })} />
        </Row>
        <Row label="Line width">
          <Slider value={p.width} min={1} max={60} unit=" px" onChange={(v) => void patch({ pen: { width: v } })} />
        </Row>
        <Row label="Text, marker and stamp size">
          <Slider value={p.fontSize} min={10} max={160} unit=" px" onChange={(v) => void patch({ pen: { fontSize: v } })} />
        </Row>
        <Row label="Shape fill">
          <Segmented
            value={p.fill}
            options={[
              { value: 'none', label: 'None' },
              { value: 'tint', label: 'Light' },
              { value: 'solid', label: 'Solid' },
            ]}
            onChange={(v) => void patch({ pen: { fill: v } })}
          />
        </Row>
        <Row label="Corners" hint="For rectangles, triangles, diamonds, hexagons, stars and speech bubbles.">
          <Segmented
            value={p.rounded ? 'round' : 'sharp'}
            options={[
              { value: 'sharp', label: 'Sharp' },
              { value: 'round', label: 'Rounded' },
            ]}
            onChange={(v) => void patch({ pen: { rounded: v === 'round' } })}
          />
        </Row>
        {p.rounded && (
          <Row label="Corner size" hint="How round the corners are. Small shapes are limited so they still look right.">
            <Slider value={p.cornerRadius} min={2} max={120} step={1} format={(v) => `${Math.round(v)} px`} onChange={(v) => void patch({ pen: { cornerRadius: v } })} />
          </Row>
        )}
        <Row label="Dashed lines">
          <Toggle value={p.dashed} onChange={(v) => void patch({ pen: { dashed: v } })} />
        </Row>
        <Row label="Pen smoothing" hint="Higher removes hand shake; 0 draws exactly where the pen goes.">
          <Slider value={p.smoothing} min={0} max={1} step={0.05} format={(v) => `${Math.round(v * 100)}%`} onChange={(v) => void patch({ pen: { smoothing: v } })} />
        </Row>
        <Row label="Fading ink" hint="Drawings disappear by themselves after this time. 0 = they stay.">
          <Slider value={p.fadeSeconds} min={0} max={60} step={0.5} format={(v) => (v === 0 ? 'Off' : `${v} s`)} onChange={(v) => void patch({ pen: { fadeSeconds: v } })} />
        </Row>
        <Row label="Laser colour">
          <ColorInput value={p.laserColor} onChange={(v) => void patch({ pen: { laserColor: v } })} />
        </Row>
      </Section>
      <Section title="Numbered markers" desc="Click with the marker tool (key N) to drop 1, 2, 3… Numbering goes on by itself.">
        <Row label="Style">
          <Segmented
            value={p.markerStyle}
            options={[
              { value: 'circle', label: 'Circle' },
              { value: 'square', label: 'Square' },
              { value: 'pin', label: 'Map pin' },
              { value: 'outline', label: 'Outline' },
              { value: 'badge', label: 'Badge' },
            ]}
            onChange={(v) => void patch({ pen: { markerStyle: v } })}
          />
        </Row>
        <Row label="Numbering">
          <Segmented
            value={p.markerFormat}
            options={[
              { value: '123', label: '1 2 3' },
              { value: 'ABC', label: 'A B C' },
              { value: 'abc', label: 'a b c' },
              { value: 'roman', label: 'i ii iii' },
            ]}
            onChange={(v) => void patch({ pen: { markerFormat: v } })}
          />
        </Row>
        <Row label="A new colour for each number" hint="Each marker takes the next colour of the palette below.">
          <Toggle value={p.markerAutoColor} onChange={(v) => void patch({ pen: { markerAutoColor: v } })} />
        </Row>
        <Row label="Start at" hint="The first number on an empty screen or board page.">
          <Slider value={p.markerStart} min={1} max={99} step={1} format={(v) => String(Math.round(v))} onChange={(v) => void patch({ pen: { markerStart: v } })} />
        </Row>
      </Section>
      <Section title="Colour palette" desc="The eight toolbar colours. Keys 1–8 pick them while drawing.">
        <div className="palette">
          {p.palette.map((c, i) => (
            <div key={i} className="palette-item">
              <b>{i + 1}</b>
              <ColorInput value={c} onChange={(v) => setPalette(i, v)} />
            </div>
          ))}
        </div>
      </Section>
      <Section title="Quick tool keys" desc="While drawing, press a letter to switch tool.">
        <div className="keys-grid">
          {(Object.keys(TOOL_INFO) as Tool[])
            .filter((t) => TOOL_INFO[t].key)
            .map((t) => (
              <div key={t}>
                <Kbd>{TOOL_INFO[t].key}</Kbd> {TOOL_INFO[t].label}
              </div>
            ))}
        </div>
      </Section>
    </>
  );
}

function BoardPage({ s, patch, reset, action }: PageProps) {
  const [mins, setMins] = useState(s.timer.minutes);
  useEffect(() => setMins(s.timer.minutes), [s.timer.minutes]);
  return (
    <>
      <h1>Board, timer & clock</h1>
      <Section title="Whiteboard and blackboard" desc="A clean board over the whole screen, with pages." right={<ResetBtn onClick={() => void reset('board')} />}>
        <Row label="Paper">
          <Segmented
            value={s.board.pattern}
            options={[
              { value: 'plain', label: 'Plain' },
              { value: 'grid', label: 'Grid' },
              { value: 'lines', label: 'Lines' },
              { value: 'dots', label: 'Dots' },
            ]}
            onChange={(v) => void patch({ board: { pattern: v } })}
          />
        </Row>
        <Row label="Whiteboard colour">
          <ColorInput value={s.board.whiteColor} onChange={(v) => void patch({ board: { whiteColor: v } })} />
        </Row>
        <Row label="Blackboard colour">
          <ColorInput value={s.board.blackColor} onChange={(v) => void patch({ board: { blackColor: v } })} />
        </Row>
        <Row label="Open now">
          <div className="buttons">
            <Button onClick={() => void action('whiteboard')}>Whiteboard</Button>
            <Button onClick={() => void action('blackboard')}>Blackboard</Button>
          </div>
        </Row>
      </Section>
      <Section title="Timer" desc="Countdown for class activities, or a stopwatch." right={<ResetBtn onClick={() => void reset('timer')} />}>
        <Row label="Default minutes">
          <Slider value={mins} min={1} max={120} unit=" min" onChange={(v) => void patch({ timer: { minutes: v } })} />
        </Row>
        <Row label="Position">
          <Segmented
            value={s.timer.position}
            options={[
              { value: 'top-left', label: 'Top left' },
              { value: 'top-right', label: 'Top right' },
              { value: 'center', label: 'Centre' },
              { value: 'bottom-left', label: 'Bottom left' },
              { value: 'bottom-right', label: 'Bottom right' },
            ]}
            onChange={(v) => void patch({ timer: { position: v } })}
          />
        </Row>
        <Row label="Size">
          <Slider value={s.timer.size} min={20} max={160} unit=" px" onChange={(v) => void patch({ timer: { size: v } })} />
        </Row>
        <Row label="Beep when time is up">
          <Toggle value={s.timer.sound} onChange={(v) => void patch({ timer: { sound: v } })} />
        </Row>
        <Row label="Start now">
          <div className="buttons">
            <Button kind="primary" onClick={() => void api.timerStart('countdown', s.timer.minutes)}>
              Countdown {s.timer.minutes} min
            </Button>
            <Button onClick={() => void api.timerStart('stopwatch', 0)}>Stopwatch</Button>
            <Button onClick={() => void api.timerPause()}>Pause / continue</Button>
            <Button kind="danger" onClick={() => void api.timerStop()}>
              Stop
            </Button>
          </div>
        </Row>
      </Section>
      <Section title="Clock">
        <Row label="Show the time on screen">
          <Toggle value={s.extras.clock} onChange={(v) => void patch({ extras: { clock: v } })} />
        </Row>
        <Row label="Position">
          <Segmented
            value={s.extras.clockPosition}
            options={[
              { value: 'top-left', label: 'Top left' },
              { value: 'top-right', label: 'Top right' },
              { value: 'bottom-left', label: 'Bottom left' },
              { value: 'bottom-right', label: 'Bottom right' },
            ]}
            onChange={(v) => void patch({ extras: { clockPosition: v } })}
          />
        </Row>
      </Section>
    </>
  );
}

const SHORTCUT_LABELS: Record<ShortcutAction, string> = {
  draw: 'Draw on screen / back to mouse',
  highlight: 'Highlight pointer',
  spotlight: 'Spotlight',
  magnifier: 'Magnifier',
  keystrokes: 'Show keystrokes',
  laser: 'Laser pointer',
  whiteboard: 'Whiteboard',
  blackboard: 'Blackboard',
  freeze: 'Freeze the screen',
  clear: 'Clear drawings',
  hide: 'Hide / show drawings',
  toolbar: 'Show / hide toolbar',
  screenshot: 'Save screen as picture',
  timer: 'Start / stop timer',
};

const CODE_NAMES: Record<string, string> = {
  Space: 'Space',
  Enter: 'Enter',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Insert: 'Insert',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  Minus: '-',
  Equal: '=',
  Comma: ',',
  Period: '.',
  Slash: '/',
  Semicolon: ';',
  Quote: "'",
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Backquote: '`',
};

/** Physical key code (layout independent) to a shortcut key name. */
function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  if (/^Numpad[0-9]$/.test(code)) return code;
  return CODE_NAMES[code] ?? null;
}

function ShortcutRecorder(props: { value: string; onChange: (v: string) => void; taken: string[] }) {
  const [rec, setRec] = useState(false);
  const [hint, setHint] = useState('');
  const onChange = useRef(props.onChange);
  onChange.current = props.onChange;
  useEffect(() => {
    if (!rec) return;
    void api.suspendShortcuts(true);
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') {
        setRec(false);
        return;
      }
      const key = keyName(e.code);
      if (!key) {
        setHint('Hold Ctrl, Alt or Shift and press a key');
        return;
      }
      const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win'].filter(Boolean) as string[];
      const isF = /^F\d+$/.test(key);
      if (mods.length === 0 && !isF) {
        setHint('Add Ctrl, Alt or Shift (or use an F-key)');
        return;
      }
      if (mods.length === 1 && mods[0] === 'Shift' && !isF) {
        setHint('Shift + a letter would block typing capitals; add Ctrl or Alt');
        return;
      }
      const combo = [...mods, key].join('+');
      setRec(false);
      setHint('');
      onChange.current(combo);
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      void api.suspendShortcuts(false);
    };
  }, [rec]);
  const dup = props.value && props.taken.includes(props.value);
  return (
    <div className="recorder">
      <button className={`rec ${rec ? 'on' : ''} ${dup ? 'dup' : ''}`} onClick={() => setRec(!rec)}>
        {rec ? 'Press the keys… (Esc cancels)' : props.value ? props.value.split('+').map((k) => <Kbd key={k}>{k}</Kbd>) : <span className="muted">No shortcut</span>}
      </button>
      {props.value && !rec && (
        <button className="link" onClick={() => props.onChange('')}>
          Remove
        </button>
      )}
      {dup && <span className="warn">Used twice</span>}
      {hint && rec && <span className="muted small">{hint}</span>}
    </div>
  );
}

function ShortcutsPage({ s, patch, reset }: PageProps) {
  const [errors, setErrors] = useState<string[]>([]);
  useEffect(() => {
    void api.shortcutErrors().then(setErrors);
    const off = on<string[]>('lp://shortcut-errors', setErrors);
    return () => void off.then((f) => f());
  }, []);
  const entries = Object.entries(s.shortcuts) as [ShortcutAction, string][];
  return (
    <>
      <h1>Shortcuts</h1>
      <p className="lead">These keys work everywhere, even when PowerPoint or a browser is in front.</p>
      {errors.length > 0 && (
        <div className="banner error">
          Some shortcuts could not be turned on:
          <ul>
            {errors.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        </div>
      )}
      <Section title="Global shortcuts" right={<ResetBtn onClick={() => void reset('shortcuts')} />}>
        {entries.map(([action, value]) => (
          <Row key={action} label={SHORTCUT_LABELS[action]}>
            <ShortcutRecorder
              value={value}
              taken={entries.filter(([a]) => a !== action).map(([, v]) => v)}
              onChange={(v) => void patch({ shortcuts: { [action]: v } as Partial<Settings['shortcuts']> })}
            />
          </Row>
        ))}
      </Section>
      <Section title="Keys while drawing">
        <div className="keys-grid">
          <div>
            <Kbd>Esc</Kbd> back to the mouse
          </div>
          <div>
            <Kbd>Ctrl</Kbd>+<Kbd>Z</Kbd> undo, <Kbd>Ctrl</Kbd>+<Kbd>Y</Kbd> redo
          </div>
          <div>
            <Kbd>1</Kbd>–<Kbd>8</Kbd> colours
          </div>
          <div>
            <Kbd>[</Kbd> <Kbd>]</Kbd> thinner / thicker
          </div>
          <div>
            <Kbd>Shift</Kbd> straight lines, squares, circles
          </div>
          <div>
            <Kbd>Ctrl</Kbd> draw shapes from the centre
          </div>
          <div>
            <Kbd>Delete</Kbd> remove the selected drawing
          </div>
          <div>
            <Kbd>W</Kbd> / <Kbd>B</Kbd> whiteboard / blackboard
          </div>
          <div>
            <Kbd>Page Down</Kbd> next board page
          </div>
          <div>
            <Kbd>F</Kbd> freeze the screen
          </div>
          <div>
            Right click: cancel the shape being drawn
          </div>
          <div>
            Double-click text (select tool) to edit it
          </div>
        </div>
      </Section>
    </>
  );
}

function GeneralPage({ s, patch, reset, setError }: PageProps) {
  const [info, setInfo] = useState<Awaited<ReturnType<typeof api.appInfo>> | null>(null);
  useEffect(() => void api.appInfo().then(setInfo), []);
  const g = s.general;
  const chooseFolder = async () => {
    try {
      const dir = await openDialog({ directory: true, multiple: false, title: 'Where should pictures be saved?' });
      if (typeof dir === 'string') await patch({ general: { saveFolder: dir } });
    } catch (e) {
      setError(errorText(e));
    }
  };
  const folder = g.saveFolder || info?.defaultSaveDir || '';
  return (
    <>
      <h1>General</h1>
      <Section title="Start-up" right={<ResetBtn onClick={() => void reset('general')} />}>
        <Row label="Start with Windows" hint="Starts quietly in the tray.">
          <Toggle value={g.autostart} onChange={(v) => void patch({ general: { autostart: v } })} />
        </Row>
        <Row label="Show the toolbar when the app starts">
          <Toggle value={g.showToolbarOnStart} onChange={(v) => void patch({ general: { showToolbarOnStart: v } })} />
        </Row>
        <Row label="Compact toolbar" hint="Fewer, larger-use tools on one row.">
          <Toggle value={g.compactToolbar} onChange={(v) => void patch({ general: { compactToolbar: v } })} />
        </Row>
        <Row label="Clear drawings when I stop drawing">
          <Toggle value={g.clearOnExitDraw} onChange={(v) => void patch({ general: { clearOnExitDraw: v } })} />
        </Row>
      </Section>
      <Section title="Saved pictures">
        <Row label="Folder" hint={folder}>
          <div className="buttons">
            <Button onClick={() => void chooseFolder()}>Choose…</Button>
            <Button onClick={() => void api.openPath(folder).catch((e) => setError(errorText(e)))}>
              <FolderOpen size={14} /> Open
            </Button>
            {g.saveFolder && <Button onClick={() => void patch({ general: { saveFolder: '' } })}>Use default</Button>}
          </div>
        </Row>
        <Row label="Also copy to the clipboard when saving">
          <Toggle value={g.copyAfterSave} onChange={(v) => void patch({ general: { copyAfterSave: v } })} />
        </Row>
      </Section>
      <Section title="Everything">
        <Row label="Reset all settings" hint="Puts every setting back to how it was after installing.">
          <Button kind="danger" onClick={() => void reset('')}>
            Reset everything
          </Button>
        </Row>
        <Row label="Quit Lecture Pointer">
          <Button onClick={() => void api.action('quit')}>Quit</Button>
        </Row>
      </Section>
    </>
  );
}

function AboutPage() {
  const [info, setInfo] = useState<Awaited<ReturnType<typeof api.appInfo>> | null>(null);
  useEffect(() => void api.appInfo().then(setInfo), []);
  return (
    <>
      <h1>Help & about</h1>
      <Section title="How to use it">
        <ol className="steps">
          <li>
            Press <Kbd>Ctrl</Kbd>+<Kbd>Shift</Kbd>+<Kbd>1</Kbd> (or pick a tool on the toolbar) to draw on the screen.
          </li>
          <li>Pick a tool: pen, highlighter, line, arrow, rectangle, circle, ellipse, triangle, more shapes, text, numbered marker, stamp, laser.</li>
          <li>
            Press <Kbd>Esc</Kbd> to use the mouse normally again. Your drawings stay until you clear them.
          </li>
          <li>Turn on the pointer highlight, spotlight, magnifier or keystrokes with their toolbar buttons or shortcuts.</li>
          <li>The toolbar never takes focus, so PowerPoint keeps receiving your arrow keys and clicker.</li>
        </ol>
      </Section>
      <Section title="Privacy">
        <p>
          Lecture Pointer works fully offline. It does not collect usage data and sends nothing over the internet. Settings are a small file on this
          computer. Keystrokes are only drawn on screen while that feature is on, and are never stored.
        </p>
      </Section>
      {info && (
        <Section title="About">
          <Row label="Developer">{DEVELOPER}</Row>
          <Row label="Version">{info.version}</Row>
          <Row label="Monitors">{info.monitors}</Row>
          <Row label="Settings file">
            <div className="buttons">
              <code className="path">{info.settingsPath}</code>
              <Button onClick={() => void api.openPath(info.settingsPath.replace(/[\\/][^\\/]+$/, ''))}>Open folder</Button>
            </div>
          </Row>
          <Row label="Log file">
            <div className="buttons">
              <code className="path">{info.logPath}</code>
              <Button onClick={() => void api.openPath(info.logPath)}>Open</Button>
            </div>
          </Row>
        </Section>
      )}
    </>
  );
}
