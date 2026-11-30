import { useId, useMemo } from 'react';
import antigravitySvg from '@lobehub/icons-static-svg/icons/antigravity-color.svg?raw';
import claudeSvg from '@lobehub/icons-static-svg/icons/claude-color.svg?raw';
import commandCodeSvg from '@lobehub/icons-static-svg/icons/commandcode.svg?raw';
import copilotSvg from '@lobehub/icons-static-svg/icons/githubcopilot.svg?raw';
import cursorSvg from '@lobehub/icons-static-svg/icons/cursor.svg?raw';
import deepseekSvg from '@lobehub/icons-static-svg/icons/deepseek-color.svg?raw';
import geminiCliSvg from '@lobehub/icons-static-svg/icons/geminicli-color.svg?raw';
import kimiSvg from '@lobehub/icons-static-svg/icons/kimi-color.svg?raw';
import minimaxSvg from '@lobehub/icons-static-svg/icons/minimax-color.svg?raw';
import openaiSvg from '@lobehub/icons-static-svg/icons/openai.svg?raw';
import opencodeSvg from '@lobehub/icons-static-svg/icons/opencode.svg?raw';
import openrouterSvg from '@lobehub/icons-static-svg/icons/openrouter.svg?raw';
import qwenSvg from '@lobehub/icons-static-svg/icons/qwen-color.svg?raw';
import zaiSvg from '@lobehub/icons-static-svg/icons/zai.svg?raw';

const LOGOS: Record<string, string> = {
  codex: openaiSvg,
  claude: claudeSvg,
  antigravity: antigravitySvg,
  copilot: copilotSvg,
  cursor: cursorSvg,
  zai: zaiSvg,
  kimi: kimiSvg,
  minimax: minimaxSvg,
  command_code: commandCodeSvg,
  gemini_cli: geminiCliSvg,
  qwen_code: qwenSvg,
  opencode: opencodeSvg,
  openrouter: openrouterSvg,
  deepseek: deepseekSvg,
};

interface ProviderLogoProps {
  id: string;
  name: string;
  size?: number;
  tileSize?: number;
  statusDot?: 'ok' | 'warn' | 'crit' | 'muted' | null;
  statusLabel?: string;
}

function scopeSvgIds(raw: string, prefix: string): string {
  const ids = new Set<string>();
  raw.replace(/\bid="([^"]+)"/g, (_, id: string) => {
    ids.add(id);
    return '';
  });
  if (ids.size === 0) return raw;
  let out = raw;
  for (const id of ids) {
    const scoped = `${prefix}_${id}`;
    out = out
      .replaceAll(`id="${id}"`, `id="${scoped}"`)
      .replaceAll(`url(#${id})`, `url(#${scoped})`)
      .replaceAll(`href="#${id}"`, `href="#${scoped}"`);
  }
  return out;
}

export function ProviderLogo({
  id,
  name,
  size = 20,
  tileSize = 40,
  statusDot = null,
  statusLabel,
}: ProviderLogoProps) {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const raw = LOGOS[id];

  const scopedMarkup = useMemo(() => {
    if (!raw) return null;
    return scopeSvgIds(raw, `qd_${uid}`);
  }, [raw, uid]);

  const initials = name
    .split(/[\s/]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0])
    .join('')
    .toUpperCase();

  return (
    <div
      className="logo-tile"
      style={{ width: tileSize, height: tileSize }}
      aria-hidden={statusLabel ? undefined : true}
    >
      {scopedMarkup ? (
        <span
          className="logo-svg-wrap"
          style={{ fontSize: size, width: size, height: size }}
          dangerouslySetInnerHTML={{ __html: scopedMarkup }}
        />
      ) : (
        <span className="logo-fallback">{initials || 'AI'}</span>
      )}
      {statusDot && (
        <span
          className={`logo-status-dot dot-${statusDot}`}
          title={statusLabel}
          aria-label={statusLabel}
        />
      )}
    </div>
  );
}
