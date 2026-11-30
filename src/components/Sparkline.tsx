import type { HistoryPoint } from '../types';

interface SparklineProps {
  points: HistoryPoint[];
  displayMode: 'remaining' | 'used';
  tone?: 'ok' | 'warn' | 'crit';
  width?: number;
  height?: number;
}

export function Sparkline({
  points,
  displayMode,
  tone = 'ok',
  width = 84,
  height = 18,
}: SparklineProps) {
  if (points.length < 2) return null;

  const values = points.map((p) =>
    displayMode === 'remaining'
      ? Math.max(0, Math.min(100, 100 - p.primary_used))
      : Math.max(0, Math.min(100, p.primary_used)),
  );

  const padX = 4;
  const padY = 4;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;
  const step = innerW / (values.length - 1);

  const coords = values.map((v, idx) => {
    const x = padX + idx * step;
    const y = padY + innerH - (v / 100) * innerH;
    return { x, y };
  });

  const linePath = coords
    .map((pt, i) => `${i === 0 ? 'M' : 'L'}${pt.x.toFixed(1)},${pt.y.toFixed(1)}`)
    .join(' ');

  const last = coords[coords.length - 1];
  const areaPath = `${linePath} L${last.x.toFixed(1)},${(height - padY).toFixed(1)} L${coords[0].x.toFixed(1)},${(height - padY).toFixed(1)} Z`;
  const strokeVar =
    tone === 'crit'
      ? 'var(--crit)'
      : tone === 'warn'
        ? 'var(--warn)'
        : 'var(--ok)';

  return (
    <svg
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      aria-hidden="true"
      style={{ display: 'block', flexShrink: 0 }}
    >
      <path d={areaPath} fill={strokeVar} fillOpacity={0.12} />
      <path
        d={linePath}
        fill="none"
        stroke={strokeVar}
        strokeWidth={1.5}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <circle cx={last.x} cy={last.y} r={2} fill={strokeVar} />
    </svg>
  );
}
