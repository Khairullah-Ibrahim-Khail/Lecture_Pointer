import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';
import {
  Camera,
  ChevronLeft,
  ChevronRight,
  Clock,
  Copy,
  Crosshair,
  Eye,
  EyeOff,
  Flashlight,
  FolderOpen,
  GripVertical,
  Keyboard,
  Maximize2,
  Minimize2,
  Minus,
  Power,
  Sparkles,
  Pause,
  Play,
  Redo2,
  Settings as SettingsIcon,
  Snowflake,
  Timer,
  Trash2,
  Undo2,
  X,
  ZoomIn,
  Check,
  Star,
  Heart,
  CircleHelp,
  CircleAlert,
  Hourglass,
  Square,
  type LucideProps,
} from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState, type ComponentType, type ReactNode } from 'react';
import { api, errorText } from '../shared/api';
import {
  BoardIcon,
  COMPACT_TOOLS,
  EXTRA_SHAPES,
  HaloIcon,
  MousePointer2,
  RoundCornerIcon,
  Shapes,
  SharpCornerIcon,
  TOOL_INFO,
  TOOL_ORDER,
  TrailIcon,
} from '../shared/icons';
import type { Fill, HighlightShape, Runtime, Settings, StampKind, Tool, TrailStyle } from '../shared/types';
import { useLive, useToasts } from '../shared/useLive';

type Panel = null | 'stamp' | 'timer' | 'colors' | 'shapes' | 'pointer';

const TRAIL_STYLES: [TrailStyle, string][] = [
  ['flame', 'Flame'],
  ['smoke', 'Smoke'],
  ['comet', 'Comet'],
  ['sparkle', 'Sparkle'],
  ['bubbles', 'Bubbles'],
  ['confetti', 'Confetti'],
  ['rainbow', 'Rainbow'],
  ['line', 'Neon line'],
  ['electric', 'Electric'],
];
const HALO_SHAPES: [HighlightShape, string][] = [
  ['circle', 'Circle'],
  ['ring', 'Ring'],
  ['glow', 'Glow'],
  ['pulse', 'Pulse'],
  ['target', 'Target'],
  ['dot', 'Dot'],
  ['square', 'Square'],
];

const WIDTHS = [2, 4, 8, 14];
const STAMPS: { kind: StampKind; icon: ComponentType<LucideProps>; label: string }[] = [
  { kind: 'check', icon: Check, label: 'Tick' },
  { kind: 'cross', icon: X, label: 'Cross' },
  { kind: 'star', icon: Star, label: 'Star' },
  { kind: 'heart', icon: Heart, label: 'Heart' },
  { kind: 'question', icon: CircleHelp, label: 'Question' },
  { kind: 'exclaim', icon: CircleAlert, label: 'Important' },
];
const CORNER_SIZES: [string, number][] = [
  ['S', 6],
  ['M', 16],
  ['L', 32],
  ['XL', 60],
];

const TIMER_PRESETS = [1, 2, 3, 5, 10, 15, 20, 30];

function Btn(props: {
  icon?: ComponentType<LucideProps>;
  label: string;
  onClick: () => void;
  active?: boolean;
  hint?: string;
  children?: ReactNode;
  className?: string;
  danger?: boolean;
}) {
  const I = props.icon;
  const title = props.hint ? `${props.label}  (${props.hint})` : props.label;
  return (
    <button
      className={`btn ${props.active ? 'on' : ''} ${props.danger ? 'danger' : ''} ${props.className ?? ''}`}
      title={title}
      aria-label={props.label}
      aria-pressed={props.active}
      onClick={props.onClick}
    >
      {I ? <I size={18} strokeWidth={2} /> : props.children}
    </button>
  );
}

const Sep = () => <span className="sep" />;

export function Toolbar() {
  const { settings: s, runtime: r } = useLive();
  const { toasts, dismiss } = useToasts();
  const [panel, setPanel] = useState<Panel>(null);
  const [error, setError] = useState('');
  const [quitArmed, setQuitArmed] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  // Size the window to the bar (the window itself is transparent).
  useLayoutEffect(() => {
    const el = rootRef.current;
    if (!el) return;
    const win = getCurrentWindow();
    let last = '';
    const ro = new ResizeObserver(() => {
      const w = Math.ceil(el.offsetWidth) + 2;
      const h = Math.ceil(el.offsetHeight) + 2;
      const key = `${w}x${h}`;
      if (key !== last) {
        last = key;
        void win.setSize(new LogicalSize(w, h));
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Quit needs a second click within 3 s, so a slip of the mouse never ends a lesson.
  useEffect(() => {
    if (!quitArmed) return;
    const t = window.setTimeout(() => setQuitArmed(false), 3000);
    return () => window.clearTimeout(t);
  }, [quitArmed]);

  useEffect(() => {
    if (!error) return;
    const t = window.setTimeout(() => setError(''), 4000);
    return () => window.clearTimeout(t);
  }, [error]);

  if (!s || !r) return <div ref={rootRef} className="bar loading" />;

  const run = (name: string) => api.action(name).catch((e) => setError(errorText(e)));
  const patch = (p: Parameters<typeof api.patch>[0]) => api.patch(p).catch((e) => setError(errorText(e)));

  const pickTool = (tool: Tool) => {
    if (tool === 'stamp' && s.pen.tool === 'stamp' && r.drawing) {
      setPanel(panel === 'stamp' ? null : 'stamp');
      return;
    }
    void patch({ pen: { tool } });
    if (!r.drawing) void run('drawOn');
  };
  const pickColor = (color: string) => {
    void patch({ pen: { color } });
    if (panel === 'colors') setPanel(null);
  };
  const compact = s.general.compactToolbar;
  const tools = compact ? COMPACT_TOOLS : TOOL_ORDER;
  const sc = s.shortcuts;

  const extraActive = EXTRA_SHAPES.includes(s.pen.tool);
  const toolButtons = tools.map((t) => {
    if (t === 'more') {
      const Cur = extraActive ? TOOL_INFO[s.pen.tool].icon : Shapes;
      return (
        <Btn
          key="more"
          icon={Cur}
          label="More shapes: diamond, star, hexagon, speech bubble"
          active={(r.drawing && extraActive) || panel === 'shapes'}
          onClick={() => setPanel(panel === 'shapes' ? null : 'shapes')}
        />
      );
    }
    const info = TOOL_INFO[t];
    return (
      <Btn
        key={t}
        icon={info.icon}
        label={info.label}
        hint={info.key || undefined}
        active={r.drawing && s.pen.tool === t}
        onClick={() => pickTool(t)}
        className={t === 'laser' ? 'laser' : ''}
      />
    );
  });

  const colorSwatches = (
    <div className="swatches">
      {s.pen.palette.map((c, i) => (
        <button
          key={c + i}
          className={`swatch ${s.pen.color.toLowerCase() === c.toLowerCase() ? 'on' : ''}`}
          style={{ background: c }}
          title={`Colour ${i + 1}  (${i + 1})`}
          aria-label={`Colour ${c}`}
          onClick={() => pickColor(c)}
        />
      ))}
      <label className="swatch custom" title="Pick any colour">
        <input type="color" value={s.pen.color.slice(0, 7)} onChange={(e) => pickColor(e.target.value)} />
      </label>
    </div>
  );

  const widthDots = (
    <div className="widths">
      {WIDTHS.map((w) => (
        <button
          key={w}
          className={`width ${Math.round(s.pen.width) === w ? 'on' : ''}`}
          title={`Line width ${w}  ([ and ] change it)`}
          onClick={() => void patch({ pen: { width: w } })}
        >
          <i style={{ height: Math.min(12, w), background: s.pen.color }} />
        </button>
      ))}
    </div>
  );

  const nextFill: Record<Fill, Fill> = { none: 'tint', tint: 'solid', solid: 'none' };
  const fillLabel = { none: 'No fill', tint: 'Light fill', solid: 'Solid fill' }[s.pen.fill];

  const effects = (
    <div className="grid">
      <Btn icon={HaloIcon} label="Highlight pointer" hint={sc.highlight} active={s.highlight.enabled} onClick={() => void run('highlight')} />
      <Btn icon={Flashlight} label="Spotlight" hint={sc.spotlight} active={s.spotlight.enabled} onClick={() => void run('spotlight')} />
      <Btn icon={ZoomIn} label="Magnifier" hint={sc.magnifier} active={s.magnifier.enabled} onClick={() => void run('magnifier')} />
      <Btn icon={Keyboard} label="Show keystrokes" hint={sc.keystrokes} active={s.keystrokes.enabled} onClick={() => void run('keystrokes')} />
      <Btn icon={Timer} label="Timer" active={r.timer.active || panel === 'timer'} onClick={() => setPanel(panel === 'timer' ? null : 'timer')} />
      {!compact && (
        <>
          <Btn icon={TrailIcon} label="Mouse trail" active={s.extras.trail} onClick={() => void run('trail')} />
          <Btn icon={Crosshair} label="Crosshair guide lines" active={s.extras.crosshair} onClick={() => void run('crosshair')} />
          <Btn icon={Clock} label="Clock" active={s.extras.clock} onClick={() => void run('clock')} />
          <Btn icon={Sparkles} label="Pointer and trail styles" active={panel === 'pointer'} onClick={() => setPanel(panel === 'pointer' ? null : 'pointer')} />
          <Btn icon={SettingsIcon} label="Settings" onClick={() => void run('settings')} />
        </>
      )}
    </div>
  );

  return (
    <div ref={rootRef} className={`bar ${compact ? 'compact' : 'full'}`}>
      <div className="main">
        <div
          className="grip"
          data-tauri-drag-region="deep"
          title="Drag to move the toolbar. Double-click: back to the bottom of the screen"
          onDoubleClick={() => void run('toolbarHome')}
        >
          <GripVertical size={18} />
          <button
            className="mini"
            title={compact ? 'Show all tools' : 'Fewer tools'}
            onClick={() => void patch({ general: { compactToolbar: !compact } })}
          >
            {compact ? <Maximize2 size={13} /> : <Minimize2 size={13} />}
          </button>
        </div>

        <div className="rows">
          <div className="row">
            <Btn
              icon={MousePointer2}
              label={r.drawing ? 'Use the mouse (stop drawing)' : 'Mouse mode'}
              hint={r.drawing ? 'Esc' : sc.draw}
              active={!r.drawing}
              onClick={() => void run(r.drawing ? 'mouse' : 'drawOn')}
              className="mode"
            />
            <Sep />
            {toolButtons}
            <Sep />
            <Btn icon={Undo2} label="Undo" hint="Ctrl+Z" onClick={() => void run('undo')} />
            <Btn icon={Redo2} label="Redo" hint="Ctrl+Y" onClick={() => void run('redo')} />
            <Btn icon={Trash2} label="Clear drawings" hint={sc.clear} onClick={() => void run('clear')} danger />
            {compact && (
              <>
                <Sep />
                <button
                  className="swatch current"
                  style={{ background: s.pen.color }}
                  title="Colour and width"
                  onClick={() => setPanel(panel === 'colors' ? null : 'colors')}
                />
                <Sep />
                {effects}
                <Btn icon={SettingsIcon} label="Settings" onClick={() => void run('settings')} />
              </>
            )}
          </div>

          {!compact && (
            <div className="row">
              {colorSwatches}
              <Sep />
              {widthDots}
              <Sep />
              <Btn label={fillLabel} onClick={() => void patch({ pen: { fill: nextFill[s.pen.fill] } })} active={s.pen.fill !== 'none'}>
                <span className={`fill-icon ${s.pen.fill}`} style={{ ['--c' as string]: s.pen.color }} />
              </Btn>
              <Btn
                icon={s.pen.rounded ? RoundCornerIcon : SharpCornerIcon}
                label={s.pen.rounded ? 'Rounded corners' : 'Sharp corners'}
                active={s.pen.rounded}
                onClick={() => void patch({ pen: { rounded: !s.pen.rounded } })}
              />
              <Btn label={s.pen.dashed ? 'Dashed lines' : 'Solid lines'} active={s.pen.dashed} onClick={() => void patch({ pen: { dashed: !s.pen.dashed } })}>
                <span className="dash-icon" />
              </Btn>
              <Btn
                icon={Hourglass}
                label={s.pen.fadeSeconds > 0 ? `Fading ink: drawings vanish after ${s.pen.fadeSeconds}s` : 'Fading ink is off'}
                active={s.pen.fadeSeconds > 0}
                onClick={() => void patch({ pen: { fadeSeconds: s.pen.fadeSeconds > 0 ? 0 : 4 } })}
              />
              <Sep />
              <Btn label="Whiteboard" hint={sc.whiteboard} active={r.board === 'white'} onClick={() => void run('whiteboard')}>
                <BoardIcon size={18} />
              </Btn>
              <Btn label="Blackboard" hint={sc.blackboard} active={r.board === 'black'} onClick={() => void run('blackboard')}>
                <BoardIcon size={18} dark />
              </Btn>
              {r.board !== 'none' && (
                <span className="pages">
                  <button className="mini" title="Previous page (Page Up)" disabled={r.page === 0} onClick={() => void run('pagePrev')}>
                    <ChevronLeft size={14} />
                  </button>
                  <b>
                    {r.page + 1}/{r.pages}
                  </b>
                  <button className="mini" title="Next or new page (Page Down)" onClick={() => void run('pageNext')}>
                    <ChevronRight size={14} />
                  </button>
                </span>
              )}
              <Btn icon={Snowflake} label="Freeze the screen" hint={sc.freeze} active={r.frozen} onClick={() => void run('freeze')} />
              <Btn icon={r.hidden ? EyeOff : Eye} label={r.hidden ? 'Show drawings' : 'Hide drawings'} active={r.hidden} onClick={() => void run('hide')} />
              <Sep />
              <Btn icon={Camera} label="Save the screen as a picture" hint={sc.screenshot} onClick={() => void run('screenshot')} />
              <Btn icon={Copy} label="Copy the screen to the clipboard" onClick={() => void run('copy')} />
            </div>
          )}
        </div>

        {!compact && (
          <>
            <Sep />
            {effects}
          </>
        )}
        <div className="winctl">
          <button
            className="wbtn"
            title={`Minimize to the taskbar${sc.toolbar ? `  (${sc.toolbar})` : ''}`}
            aria-label="Minimize to the taskbar"
            onClick={() => void run('hideToolbar')}
          >
            <Minus size={16} />
          </button>
          <button
            className={`wbtn close ${quitArmed ? 'armed' : ''}`}
            title={quitArmed ? 'Click again to close Lecture Pointer' : 'Close Lecture Pointer'}
            aria-label="Close Lecture Pointer"
            onClick={() => (quitArmed ? void run('quit') : setQuitArmed(true))}
          >
            {quitArmed ? <Power size={15} /> : <X size={16} />}
          </button>
        </div>
      </div>
      {quitArmed && <div className="quit-hint">Click the red button again to close Lecture Pointer. Your drawings will be lost.</div>}

      {panel && (
        <PanelRow
          panel={panel}
          s={s}
          r={r}
          close={() => setPanel(null)}
          colorSwatches={colorSwatches}
          widthDots={widthDots}
          setError={setError}
          pickTool={pickTool}
        />
      )}

      {(toasts.length > 0 || error) && (
        <div className="toasts">
          {error && <div className="toast error">{error}</div>}
          {toasts.map((t) => (
            <div key={t.id} className={`toast ${t.kind}`}>
              <span>{t.text}</span>
              {t.path && (
                <>
                  <button onClick={() => void api.openPath(t.path!)}>Open</button>
                  <button onClick={() => void api.openPath(t.path!.replace(/[\\/][^\\/]+$/, ''))} title="Open the folder">
                    <FolderOpen size={14} />
                  </button>
                </>
              )}
              <button className="x" onClick={() => dismiss(t.id)} aria-label="Dismiss">
                <X size={13} />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function PanelRow(props: {
  panel: Exclude<Panel, null>;
  s: Settings;
  r: Runtime;
  close: () => void;
  colorSwatches: ReactNode;
  widthDots: ReactNode;
  setError: (e: string) => void;
  pickTool: (t: Tool) => void;
}) {
  const { panel, s, r } = props;
  const [custom, setCustom] = useState(Math.max(1, Math.round(s.timer.minutes)));
  const fail = (e: unknown) => props.setError(errorText(e));

  if (panel === 'pointer') {
    const ex = s.extras;
    return (
      <div className="panel wrap">
        <span className="panel-title">Trail</span>
        {TRAIL_STYLES.map(([v, name]) => (
          <button
            key={v}
            className={`chipbtn${ex.trail && ex.trailStyle === v ? ' on' : ''}`}
            onClick={() => void api.patch({ extras: { trail: !(ex.trail && ex.trailStyle === v), trailStyle: v } }).catch(fail)}
          >
            {name}
          </button>
        ))}
        <button
          className={`chipbtn${ex.trailIdle ? ' on' : ''}`}
          title="Keep the effect alive while the mouse rests"
          onClick={() => void api.patch({ extras: { trailIdle: !ex.trailIdle } }).catch(fail)}
        >
          {ex.trailIdle ? 'Alive when still' : 'Stops when still'}
        </button>
        <label className="swatch custom" title="Trail colour" style={{ background: ex.trailColor }}>
          <input type="color" value={ex.trailColor.slice(0, 7)} onChange={(e) => void api.patch({ extras: { trailColor: e.target.value } }).catch(fail)} />
        </label>
        <Sep />
        <span className="panel-title">Pointer</span>
        {HALO_SHAPES.map(([v, name]) => (
          <button
            key={v}
            className={`chipbtn${s.highlight.enabled && s.highlight.shape === v ? ' on' : ''}`}
            onClick={() =>
              void api.patch({ highlight: { enabled: !(s.highlight.enabled && s.highlight.shape === v), shape: v } }).catch(fail)
            }
          >
            {name}
          </button>
        ))}
        <label className="swatch custom" title="Pointer colour" style={{ background: s.highlight.color }}>
          <input type="color" value={s.highlight.color.slice(0, 7)} onChange={(e) => void api.patch({ highlight: { color: e.target.value } }).catch(fail)} />
        </label>
      </div>
    );
  }

  if (panel === 'shapes') {
    return (
      <div className="panel">
        <span className="panel-title">Shapes</span>
        {EXTRA_SHAPES.map((t) => (
          <Btn
            key={t}
            icon={TOOL_INFO[t].icon}
            label={TOOL_INFO[t].label}
            active={r.drawing && s.pen.tool === t}
            onClick={() => {
              props.pickTool(t);
              props.close();
            }}
          />
        ))}
        <Sep />
        <Btn
          icon={s.pen.rounded ? RoundCornerIcon : SharpCornerIcon}
          label={s.pen.rounded ? 'Rounded corners' : 'Sharp corners'}
          active={s.pen.rounded}
          onClick={() => void api.patch({ pen: { rounded: !s.pen.rounded } }).catch(fail)}
        />
        {CORNER_SIZES.map(([name, px]) => (
          <button
            key={name}
            className={`chipbtn${s.pen.rounded && Math.round(s.pen.cornerRadius) === px ? ' on' : ''}`}
            title={`Rounded corners, ${px} px`}
            onClick={() => void api.patch({ pen: { rounded: true, cornerRadius: px } }).catch(fail)}
          >
            {name}
          </button>
        ))}
      </div>
    );
  }

  if (panel === 'stamp') {
    return (
      <div className="panel">
        <span className="panel-title">Stamp</span>
        {STAMPS.map((st) => (
          <Btn
            key={st.kind}
            icon={st.icon}
            label={st.label}
            active={s.pen.stamp === st.kind}
            onClick={() => {
              void api.patch({ pen: { stamp: st.kind, tool: 'stamp' } }).catch(fail);
              props.close();
            }}
          />
        ))}
      </div>
    );
  }
  if (panel === 'colors') {
    return (
      <div className="panel">
        {props.colorSwatches}
        <Sep />
        {props.widthDots}
      </div>
    );
  }
  // timer
  const t = r.timer;
  return (
    <div className="panel">
      <span className="panel-title">Timer</span>
      {t.active ? (
        <>
          <Btn icon={t.paused ? Play : Pause} label={t.paused ? 'Continue' : 'Pause'} onClick={() => void api.timerPause().catch(fail)} />
          <Btn icon={Square} label="Stop and hide" danger onClick={() => void api.timerStop().catch(fail)} />
          <Sep />
        </>
      ) : null}
      {TIMER_PRESETS.map((m) => (
        <button key={m} className="chipbtn" onClick={() => void api.timerStart('countdown', m).catch(fail)} title={`Count down ${m} minutes`}>
          {m}m
        </button>
      ))}
      <span className="stepper">
        <button className="mini" onClick={() => setCustom((v) => Math.max(1, v - 1))} aria-label="One minute less">
          -
        </button>
        <b>{custom}m</b>
        <button className="mini" onClick={() => setCustom((v) => Math.min(600, v + 1))} aria-label="One minute more">
          +
        </button>
      </span>
      <button className="chipbtn" onClick={() => void api.timerStart('countdown', custom).catch(fail)}>
        Start {custom}m
      </button>
      <button className="chipbtn" onClick={() => void api.timerStart('stopwatch', 0).catch(fail)} title="Count up from zero">
        Stopwatch
      </button>
    </div>
  );
}
