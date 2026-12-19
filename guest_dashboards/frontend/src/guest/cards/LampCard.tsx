import { useEffect, useState } from 'react';
import { SlidersHorizontal } from 'lucide-react';
import { DeviceIcon } from '../../shared/icons';
import type { GuestDeviceView } from '../../shared/types';

interface LampCardProps {
  device: GuestDeviceView;
  onAction: (action: string, params?: Record<string, unknown>) => void;
}

const RGB_SWATCHES: Array<{ name: string; rgb: [number, number, number]; hex: string }> = [
  { name: 'Candle', rgb: [255, 166, 77], hex: '#ffa64d' },
  { name: 'Warm', rgb: [255, 209, 148], hex: '#ffd194' },
  { name: 'Soft White', rgb: [255, 241, 224], hex: '#fff1e0' },
  { name: 'Coral', rgb: [255, 118, 117], hex: '#ff7675' },
  { name: 'Sky', rgb: [116, 185, 255], hex: '#74b9ff' },
  { name: 'Mint', rgb: [85, 239, 196], hex: '#55efc4' },
  { name: 'Lavender', rgb: [162, 155, 254], hex: '#a29bfe' },
];

export function LampCard({ device, onAction }: LampCardProps) {
  const s = device.state;
  const isOn = Boolean(s.is_on);
  const available = s.available;
  const [expanded, setExpanded] = useState(false);

  const [localBrightness, setLocalBrightness] = useState(s.brightness_pct ?? 100);
  const [localKelvin, setLocalKelvin] = useState(s.color_temp_kelvin ?? 2700);
  const [draggingBrightness, setDraggingBrightness] = useState(false);
  const [draggingKelvin, setDraggingKelvin] = useState(false);

  useEffect(() => {
    if (!draggingBrightness && s.brightness_pct !== undefined) {
      setLocalBrightness(s.brightness_pct);
    }
  }, [s.brightness_pct, draggingBrightness]);

  useEffect(() => {
    if (!draggingKelvin && s.color_temp_kelvin !== undefined) {
      setLocalKelvin(s.color_temp_kelvin);
    }
  }, [s.color_temp_kelvin, draggingKelvin]);

  const hasMoreControls = Boolean(s.supports_color_temp || s.supports_color);
  const minK = s.min_color_temp_kelvin ?? 2200;
  const maxK = s.max_color_temp_kelvin ?? 6500;

  const accentHex = isOn && s.rgb_color
    ? `rgb(${s.rgb_color[0]}, ${s.rgb_color[1]}, ${s.rgb_color[2]})`
    : '#f59e0b';

  return (
    <div
      className={`rounded-3xl p-4 border transition-all ${
        !available
          ? 'opacity-50 bg-white dark:bg-slate-900 border-slate-200 dark:border-slate-800'
          : isOn
            ? 'bg-white dark:bg-slate-900 border-amber-300/80 dark:border-amber-500/40 shadow-soft dark:shadow-glow'
            : 'bg-white/80 dark:bg-slate-900/70 border-slate-200/80 dark:border-slate-800'
      }`}
    >
      <div className="flex items-center justify-between gap-3">
        <button
          type="button"
          disabled={!available}
          onClick={() => onAction('toggle')}
          className="flex items-center gap-3.5 min-w-0 flex-1 text-left active:scale-[0.99]"
        >
          <div
            className={`w-12 h-12 rounded-2xl flex items-center justify-center shrink-0 transition-all ${
              isOn
                ? 'text-white shadow-sm'
                : 'bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400'
            }`}
            style={isOn ? { backgroundColor: accentHex } : undefined}
          >
            <DeviceIcon icon={device.icon} kind={device.kind} className="w-5 h-5" />
          </div>
          <div className="min-w-0">
            <div className="font-semibold text-[15px] text-slate-900 dark:text-slate-100 truncate">
              {device.display_name}
            </div>
            <div className="text-xs font-medium mt-0.5 text-slate-500 dark:text-slate-400">
              {!available
                ? 'Unavailable'
                : isOn
                  ? s.supports_brightness
                    ? `${draggingBrightness ? localBrightness : (s.brightness_pct ?? 100)}%`
                    : 'On'
                  : 'Off'}
            </div>
          </div>
        </button>

        <div className="flex items-center gap-2 shrink-0">
          {hasMoreControls && available && (
            <button
              type="button"
              onClick={() => setExpanded((e) => !e)}
              className={`p-2 rounded-xl transition-colors ${
                expanded
                  ? 'bg-amber-100 text-amber-700 dark:bg-amber-500/20 dark:text-amber-300'
                  : 'bg-slate-100 text-slate-500 hover:text-slate-700 dark:bg-slate-800 dark:text-slate-400'
              }`}
              aria-label="Color & warmth controls"
            >
              <SlidersHorizontal className="w-4 h-4" />
            </button>
          )}
          <button
            type="button"
            disabled={!available}
            onClick={() => onAction('toggle')}
            aria-label={`Toggle ${device.display_name}`}
            className={`w-12 h-7 rounded-full p-0.5 transition-colors ${
              isOn ? 'bg-amber-500' : 'bg-slate-200 dark:bg-slate-700'
            }`}
          >
            <div
              className={`w-6 h-6 rounded-full bg-white shadow transition-transform ${
                isOn ? 'translate-x-5' : 'translate-x-0'
              }`}
            />
          </button>
        </div>
      </div>

      {s.supports_brightness && available && (
        <div className="mt-4">
          <input
            type="range"
            min={0}
            max={100}
            value={isOn ? localBrightness : 0}
            onPointerDown={() => setDraggingBrightness(true)}
            onChange={(e) => setLocalBrightness(Number(e.target.value))}
            onPointerUp={(e) => {
              setDraggingBrightness(false);
              onAction('set_brightness', {
                brightness_pct: Number((e.target as HTMLInputElement).value),
              });
            }}
            onKeyUp={(e) => {
              onAction('set_brightness', {
                brightness_pct: Number((e.target as HTMLInputElement).value),
              });
            }}
            className="w-full studio-slider"
            style={{
              background: `linear-gradient(to right, #f59e0b 0%, #fbbf24 ${
                isOn ? localBrightness : 0
              }%, rgba(148,163,184,0.28) ${isOn ? localBrightness : 0}%)`,
            }}
            aria-label={`${device.display_name} brightness`}
          />
        </div>
      )}

      {expanded && hasMoreControls && available && (
        <div className="mt-4 pt-3.5 border-t border-slate-100 dark:border-slate-800 space-y-3.5">
          {s.supports_color_temp && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-[11px] font-medium text-slate-500 dark:text-slate-400">
                <span>Warmth</span>
                <span className="font-mono">{localKelvin}K</span>
              </div>
              <input
                type="range"
                min={minK}
                max={maxK}
                step={100}
                value={Math.min(maxK, Math.max(minK, localKelvin))}
                onPointerDown={() => setDraggingKelvin(true)}
                onChange={(e) => setLocalKelvin(Number(e.target.value))}
                onPointerUp={(e) => {
                  setDraggingKelvin(false);
                  onAction('set_color_temp', {
                    color_temp_kelvin: Number((e.target as HTMLInputElement).value),
                  });
                }}
                className="w-full studio-slider"
                style={{
                  background:
                    'linear-gradient(to right, #f59e0b 0%, #fef3c7 45%, #f8fafc 70%, #93c5fd 100%)',
                }}
                aria-label={`${device.display_name} color temperature`}
              />
            </div>
          )}

          {s.supports_color && (
            <div className="space-y-1.5">
              <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
                Color
              </div>
              <div className="flex items-center gap-2 flex-wrap">
                {RGB_SWATCHES.map((sw) => (
                  <button
                    key={sw.name}
                    type="button"
                    title={sw.name}
                    onClick={() => onAction('set_color', { rgb_color: sw.rgb })}
                    className="w-8 h-8 rounded-full border-2 border-white dark:border-slate-800 shadow-sm hover:scale-110 transition-transform"
                    style={{ backgroundColor: sw.hex }}
                    aria-label={sw.name}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
