import {
  Blinds,
  Coffee,
  Fan,
  Lamp,
  Lightbulb,
  Plug,
  Power,
  Tv,
  PanelTop,
} from 'lucide-react';
import type { DeviceKind } from './types';

export const ICON_OPTIONS: Array<{ key: string; label: string; kinds: DeviceKind[] }> = [
  { key: 'lamp', label: 'Lamp', kinds: ['lamp', 'smart_plug'] },
  { key: 'bulb', label: 'Bulb', kinds: ['lamp'] },
  { key: 'plug', label: 'Plug', kinds: ['smart_plug'] },
  { key: 'fan', label: 'Fan', kinds: ['smart_plug'] },
  { key: 'coffee', label: 'Coffee', kinds: ['smart_plug'] },
  { key: 'tv', label: 'TV', kinds: ['smart_plug'] },
  { key: 'power', label: 'Power', kinds: ['smart_plug'] },
  { key: 'blinds', label: 'Blinds', kinds: ['blind'] },
  { key: 'tdbu', label: 'TDBU Window', kinds: ['tdbu_blind'] },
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
    case 'lamp':
    default:
      return <Lamp className={className} />;
  }
}
