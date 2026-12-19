// Tool icons: lucide where it has a fitting glyph, small custom SVGs otherwise.
import {
  Diamond,
  Hexagon,
  MessageSquare,
  Shapes,
  Star,
  Eraser,
  Highlighter,
  MousePointer2,
  MoveDiagonal,
  MoveUpRight,
  Pen,
  Slash,
  Square,
  SquareDashedMousePointer,
  Stamp,
  Triangle,
  Type,
  type LucideProps,
} from 'lucide-react';
import type { ComponentType } from 'react';
import type { Tool } from './types';

type IconC = ComponentType<LucideProps>;

function svg(children: React.ReactNode): IconC {
  return ({ size = 20, strokeWidth = 2, ...rest }: LucideProps) => (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
      {...(rest as React.SVGProps<SVGSVGElement>)}
    >
      {children}
    </svg>
  );
}

const EllipseIcon = svg(<ellipse cx="12" cy="12" rx="10" ry="6.5" />);
const CircleCenterIcon = svg(
  <>
    <circle cx="12" cy="12" r="9" />
    <circle cx="12" cy="12" r="1.2" fill="currentColor" />
    <path d="M12 12l6.4-6.4" strokeDasharray="2 2" />
  </>,
);
const MarkerIcon = svg(
  <>
    <circle cx="12" cy="12" r="9.5" />
    <path d="M10.2 8.6 12.6 7v10" />
  </>,
);
const LaserIcon = svg(
  <>
    <circle cx="12" cy="12" r="3.2" fill="currentColor" />
    <path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1" />
  </>,
);
export const HaloIcon = svg(
  <>
    <circle cx="12" cy="12" r="9" opacity="0.55" />
    <path d="M10 7.5v8.5l2.2-2 1.6 3.4 1.6-.7-1.6-3.3h3z" fill="currentColor" strokeWidth="1.2" />
  </>,
);
export const TrailIcon = svg(
  <>
    <path d="M3 18c3-1 5-4 8-6s6-2 9-6" opacity="0.5" />
    <circle cx="20" cy="6" r="2" fill="currentColor" />
  </>,
);
export const BoardIcon = ({ dark, ...p }: LucideProps & { dark?: boolean }) => {
  const C = svg(
    <>
      <rect x="2.5" y="4" width="19" height="13" rx="1.8" fill={dark ? 'currentColor' : 'none'} />
      <path d="M8 21l4-4 4 4" />
    </>,
  );
  return <C {...p} />;
};

export const SharpCornerIcon = svg(<path d="M4 20V4h16" />);
export const RoundCornerIcon = svg(<path d="M4 20v-9a7 7 0 0 1 7-7h9" />);

export const TOOL_INFO: Record<Tool, { icon: IconC; label: string; key: string }> = {
  pen: { icon: Pen, label: 'Pen', key: 'P' },
  highlighter: { icon: Highlighter, label: 'Highlighter', key: 'H' },
  line: { icon: Slash, label: 'Line', key: 'L' },
  arrow: { icon: MoveUpRight, label: 'Arrow', key: 'A' },
  'double-arrow': { icon: MoveDiagonal, label: 'Double arrow', key: 'D' },
  rect: { icon: Square, label: 'Rectangle (Shift = square)', key: 'R' },
  ellipse: { icon: EllipseIcon, label: 'Ellipse (Shift = circle)', key: 'E' },
  circle: { icon: CircleCenterIcon, label: 'Circle from centre', key: 'C' },
  triangle: { icon: Triangle, label: 'Triangle', key: 'G' },
  diamond: { icon: Diamond, label: 'Diamond', key: '' },
  star: { icon: Star, label: 'Star shape', key: '' },
  hexagon: { icon: Hexagon, label: 'Hexagon', key: '' },
  callout: { icon: MessageSquare, label: 'Speech bubble', key: '' },
  text: { icon: Type, label: 'Text', key: 'T' },
  marker: { icon: MarkerIcon, label: 'Numbered marker', key: 'N' },
  stamp: { icon: Stamp, label: 'Stamp', key: 'S' },
  laser: { icon: LaserIcon, label: 'Laser pointer', key: 'K' },
  eraser: { icon: Eraser, label: 'Eraser', key: 'X' },
  select: { icon: SquareDashedMousePointer, label: 'Select, move, delete', key: 'V' },
};

/** Shapes that live in the "more shapes" panel. */
export const EXTRA_SHAPES: Tool[] = ['diamond', 'star', 'hexagon', 'callout'];

/** 'more' marks where the more-shapes button goes. */
export const TOOL_ORDER: (Tool | 'more')[] = [
  'pen',
  'highlighter',
  'line',
  'arrow',
  'double-arrow',
  'rect',
  'ellipse',
  'circle',
  'triangle',
  'more',
  'text',
  'marker',
  'stamp',
  'laser',
  'eraser',
  'select',
];

export const COMPACT_TOOLS: (Tool | 'more')[] = ['pen', 'highlighter', 'arrow', 'rect', 'ellipse', 'more', 'text', 'marker', 'laser', 'eraser'];

export { MousePointer2, Shapes };
