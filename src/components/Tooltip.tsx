import type { ReactNode } from 'react';
import { Info } from 'lucide-react';

interface TooltipProps {
  text: string;
  children?: ReactNode;
  iconSize?: number;
}

export function Tooltip({ text, children, iconSize = 13 }: TooltipProps) {
  if (!text) return <>{children}</>;
  return (
    <span className="tip-wrap" tabIndex={0} aria-label={text}>
      {children ?? <Info size={iconSize} style={{ opacity: 0.7 }} />}
      <span className="tip-bubble" role="tooltip">
        {text}
      </span>
    </span>
  );
}
