import {
  Blinds,
  Coffee,
  Fan,
  Lamp,
  Lightbulb,
  Moon,
  PanelTop,
  Play,
  Plug,
  Power,
  Sparkles,
  Sun,
  Tv,
  Zap,
} from 'lucide-react';
import type { DeviceKind } from './types';

export const ICON_OPTIONS: Array<{ key: string; label: string; kinds: DeviceKind[] }> = [
  { key: 'lamp', label: 'Lamp', kinds: ['lamp', 'smart_plug', 'automation'] },
  { key: 'bulb', label: 'Bulb', kinds: ['lamp'] },
  { key: 'plug', label: 'Plug', kinds: ['smart_plug'] },
  { key: 'fan', label: 'Fan', kinds: ['smart_plug', 'automation'] },
  { key: 'coffee', label: 'Coffee', kinds: ['smart_plug', 'automation'] },
  { key: 'tv', label: 'TV', kinds: ['smart_plug', 'automation'] },
  { key: 'power', label: 'Power', kinds: ['smart_plug', 'automation'] },
  { key: 'blinds', label: 'Blinds', kinds: ['blind'] },
  { key: 'tdbu', label: 'TDBU Window', kinds: ['tdbu_blind'] },
  { key: 'play', label: 'Play', kinds: ['automation'] },
  { key: 'sparkles', label: 'Sparkles', kinds: ['automation'] },
  { key: 'zap', label: 'Zap', kinds: ['automation'] },
  { key: 'sun', label: 'Sun', kinds: ['automation'] },
  { key: 'moon', label: 'Moon', kinds: ['automation'] },
];

export function DeviceIcon({
  icon,
  kind,
  className = 'w-5 h-5',
}: {
  icon?: string | null;
  kind: DeviceKind;
  className?: string;
}) {
  const key =
    icon ||
    (kind === 'lamp'
      ? 'lamp'
      : kind === 'smart_plug'
        ? 'plug'
        : kind === 'tdbu_blind'
          ? 'tdbu'
          : kind === 'automation'
            ? 'play'
            : 'blinds');

  switch (key) {
    case 'bulb':
      return <Lightbulb className={className} />;
    case 'fan':
      return <Fan className={className} />;
    case 'coffee':
      return <Coffee className={className} />;
    case 'tv':
      return <Tv className={className} />;
    case 'power':
      return <Power className={className} />;
    case 'plug':
      return <Plug className={className} />;
    case 'blinds':
      return <Blinds className={className} />;
    case 'tdbu':
      return <PanelTop className={className} />;
    case 'play':
      return <Play className={className} />;
    case 'sparkles':
      return <Sparkles className={className} />;
    case 'zap':
      return <Zap className={className} />;
    case 'sun':
      return <Sun className={className} />;
    case 'moon':
      return <Moon className={className} />;
    case 'lamp':
    default:
      return <Lamp className={className} />;
  }
}
