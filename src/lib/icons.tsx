import {Icon, addCollection} from '@iconify/react';
import spinners from '@iconify-json/svg-spinners/icons.json';

/**
 * Animated loading indicators from the `svg-spinners` Iconify set (46 loaders).
 *
 * The set is registered locally rather than fetched from the Iconify API, so the
 * app stays fully offline. App icons are NOT registered here: they come from
 * `lucide-react`, which Vite tree-shakes to only the glyphs actually imported,
 * whereas registering the whole Lucide collection would bundle every icon.
 */
let registered = false;
function ensureRegistered() {
  if (registered) return;
  addCollection(spinners as never);
  registered = true;
}

/** Animated loading indicators, keyed by intent. */
export type SpinnerName = 'ring' | 'dots' | 'pulse' | 'bars' | 'eclipse';

const SPINNER_ICONS: Record<SpinnerName, string> = {
  ring: 'svg-spinners:90-ring-with-bg',
  dots: 'svg-spinners:3-dots-bounce',
  pulse: 'svg-spinners:pulse-rings-2',
  bars: 'svg-spinners:bars-scale-fade',
  eclipse: 'svg-spinners:eclipse',
};

export function Spinner({
  name = 'ring',
  size = 16,
  className,
  label = 'Loading',
}: {
  name?: SpinnerName;
  size?: number;
  className?: string;
  label?: string;
}) {
  ensureRegistered();
  return (
    <Icon
      icon={SPINNER_ICONS[name]}
      width={size}
      height={size}
      className={className}
      aria-label={label}
      role="img"
    />
  );
}
