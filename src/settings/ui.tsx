import { useEffect, useState, type ReactNode } from 'react';

export function Section(props: { title: string; desc?: string; children: ReactNode; right?: ReactNode }) {
  return (
    <section className="card">
      <header>
        <div>
          <h2>{props.title}</h2>
          {props.desc && <p>{props.desc}</p>}
        </div>
        {props.right}
      </header>
      <div className="card-body">{props.children}</div>
    </section>
  );
}

export function Row(props: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="row">
      <div className="row-label">
        <span>{props.label}</span>
        {props.hint && <small>{props.hint}</small>}
      </div>
      <div className="row-control">{props.children}</div>
    </div>
  );
}

export function Toggle(props: { value: boolean; onChange: (v: boolean) => void; label?: string }) {
  return (
    <button
      role="switch"
      aria-checked={props.value}
      aria-label={props.label}
      className={`toggle ${props.value ? 'on' : ''}`}
      onClick={() => props.onChange(!props.value)}
    >
      <i />
    </button>
  );
}

/** A slider that updates live while dragging but only saves on release. */
export function Slider(props: {
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  format?: (v: number) => string;
  onChange: (v: number) => void;
}) {
  const [v, setV] = useState(props.value);
  useEffect(() => setV(props.value), [props.value]);
  const commit = () => {
    if (v !== props.value) props.onChange(v);
  };
  return (
    <div className="slider">
      <input
        type="range"
        min={props.min}
        max={props.max}
        step={props.step ?? 1}
        value={v}
        onChange={(e) => setV(Number(e.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
      />
      <output>{props.format ? props.format(v) : `${v}${props.unit ?? ''}`}</output>
    </div>
  );
}

export function Segmented<T extends string>(props: { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void }) {
  return (
    <div className="segmented" role="radiogroup">
      {props.options.map((o) => (
        <button key={o.value} role="radio" aria-checked={props.value === o.value} className={props.value === o.value ? 'on' : ''} onClick={() => props.onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function ColorInput(props: { value: string; onChange: (v: string) => void }) {
  const [v, setV] = useState(props.value);
  const [timer, setTimer] = useState(0);
  useEffect(() => setV(props.value), [props.value]);
  const change = (next: string) => {
    setV(next);
    window.clearTimeout(timer);
    // Save shortly after the last change, so dragging in the picker stays smooth.
    setTimer(window.setTimeout(() => props.onChange(next), 180));
  };
  return (
    <label className="color">
      <input type="color" value={v.slice(0, 7)} onChange={(e) => change(e.target.value)} />
      <span style={{ background: v }} />
      <code>{v}</code>
    </label>
  );
}

export function Button(props: { children: ReactNode; onClick: () => void; kind?: 'primary' | 'danger' | 'ghost'; title?: string; disabled?: boolean }) {
  return (
    <button className={`button ${props.kind ?? ''}`} onClick={props.onClick} title={props.title} disabled={props.disabled}>
      {props.children}
    </button>
  );
}

export function Kbd(props: { children: ReactNode }) {
  return <kbd>{props.children}</kbd>;
}
