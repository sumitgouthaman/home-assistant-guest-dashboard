import { useState, type FormEvent } from 'react';
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  ChevronDown,
  ChevronUp,
  Copy,
  Check,
  Plus,
  Save,
  Shield,
  Trash2,
} from 'lucide-react';
import type {
  Dashboard,
  DeviceConfig,
  DeviceKind,
  PickerEntity,
  SaveDashboardRequest,
  SectionConfig,
} from '../shared/types';
import { DeviceIcon, ICON_OPTIONS } from '../shared/icons';
import { EntityPicker } from './EntityPicker';

interface DashboardEditorProps {
  initial: Dashboard | null;
  entities: PickerEntity[];
  guestPort: number;
  onSave: (payload: SaveDashboardRequest, existingId?: string) => Promise<void>;
  onCancel: () => void;
}

export function DashboardEditor({
  initial,
  entities,
  guestPort,
  onSave,
  onCancel,
}: DashboardEditorProps) {
  const [name, setName] = useState(initial?.name ?? '');
  const [hostnamesText, setHostnamesText] = useState(
    initial?.hostnames.join(', ') ?? 'guest.home.sumitgt.com'
  );
  const [enabled, setEnabled] = useState(initial?.enabled ?? true);
  const [showSecurity, setShowSecurity] = useState(
    Boolean(initial?.has_pin || initial?.proxy_secret)
  );
  const [pinInput, setPinInput] = useState('');
  const [clearPin, setClearPin] = useState(false);
  const [proxySecret, setProxySecret] = useState(initial?.proxy_secret ?? '');
  const [clearSecret, setClearSecret] = useState(false);
  const [copiedSnippet, setCopiedSnippet] = useState(false);

  const [sections, setSections] = useState<SectionConfig[]>(
    initial?.sections.length
      ? initial.sections.map((s) => ({ ...s, devices: [...s.devices] }))
      : [
          {
            name: 'Guest Room',
            show_quick_actions: true,
            devices: [],
          },
        ]
  );

  const [pickerSectionIndex, setPickerSectionIndex] = useState<number | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const alreadySelected = new Set(
    sections.flatMap((s) => s.devices.map((d) => d.entity_id))
  );

  const addSection = () => {
    setSections((prev) => [
      ...prev,
      { name: `Room ${prev.length + 1}`, show_quick_actions: true, devices: [] },
    ]);
  };

  const updateSection = (idx: number, patch: Partial<SectionConfig>) => {
    setSections((prev) => prev.map((s, i) => (i === idx ? { ...s, ...patch } : s)));
  };

  const moveSection = (idx: number, delta: number) => {
    const next = idx + delta;
    if (next < 0 || next >= sections.length) return;
    setSections((prev) => {
      const copy = [...prev];
      const [item] = copy.splice(idx, 1);
      copy.splice(next, 0, item);
      return copy;
    });
  };

  const removeSection = (idx: number) => {
    setSections((prev) => prev.filter((_, i) => i !== idx));
  };

  const addEntityToSection = (sectionIdx: number, entity: PickerEntity, kind: DeviceKind) => {
    const defaultIcon =
      kind === 'lamp'
        ? 'lamp'
        : kind === 'smart_plug'
          ? 'plug'
          : kind === 'tdbu_blind'
            ? 'tdbu'
            : kind === 'automation'
              ? 'play'
              : 'blinds';

    const cleanName = entity.friendly_name
      .replace(/\s+Combined$/i, '')
      .trim();

    const newDevice: DeviceConfig = {
      entity_id: entity.entity_id,
      kind,
      display_name: cleanName || entity.entity_id,
      icon: defaultIcon,
      skip_condition: true,
    };

    setSections((prev) =>
      prev.map((s, i) =>
        i === sectionIdx ? { ...s, devices: [...s.devices, newDevice] } : s
      )
    );
    setPickerSectionIndex(null);
  };

  const updateDevice = (secIdx: number, devIdx: number, patch: Partial<DeviceConfig>) => {
    setSections((prev) =>
      prev.map((s, i) =>
        i === secIdx
          ? {
              ...s,
              devices: s.devices.map((d, j) => (j === devIdx ? { ...d, ...patch } : d)),
            }
          : s
      )
    );
  };

  const moveDevice = (secIdx: number, devIdx: number, delta: number) => {
    const sec = sections[secIdx];
    const next = devIdx + delta;
    if (next < 0 || next >= sec.devices.length) return;
    setSections((prev) =>
      prev.map((s, i) => {
        if (i !== secIdx) return s;
        const copy = [...s.devices];
        const [item] = copy.splice(devIdx, 1);
        copy.splice(next, 0, item);
        return { ...s, devices: copy };
      })
    );
  };

  const removeDevice = (secIdx: number, devIdx: number) => {
    setSections((prev) =>
      prev.map((s, i) =>
        i === secIdx
          ? { ...s, devices: s.devices.filter((_, j) => j !== devIdx) }
          : s
      )
    );
  };

  const generateSecret = () => {
    const bytes = new Uint8Array(20);
    window.crypto.getRandomValues(bytes);
    const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
    setProxySecret(hex);
    setClearSecret(false);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    const hostnames = hostnamesText
      .split(/[\s,]+/)
      .map((h) => h.trim())
      .filter(Boolean);

    if (!name.trim()) {
      setError('Dashboard name is required.');
      return;
    }
    if (hostnames.length === 0) {
      setError('Provide at least one hostname (e.g. guest.home.sumitgt.com).');
      return;
    }

    const payload: SaveDashboardRequest = {
      name: name.trim(),
      hostnames,
      enabled,
      sections: sections.map((s) => ({
        id: s.id,
        name: s.name.trim() || 'Room',
        show_quick_actions: s.show_quick_actions,
        devices: s.devices.map((d) => ({
          id: d.id,
          entity_id: d.entity_id,
          kind: d.kind,
          display_name: d.display_name.trim() || d.entity_id,
          icon: d.icon || null,
          skip_condition: d.skip_condition ?? true,
        })),
      })),
    };

    if (clearPin) {
      payload.pin = '';
    } else if (pinInput.trim()) {
      payload.pin = pinInput.trim();
    }

    if (clearSecret) {
      payload.proxy_secret = '';
    } else if (proxySecret.trim() !== (initial?.proxy_secret ?? '')) {
      payload.proxy_secret = proxySecret.trim();
    }

    setSaving(true);
    try {
      await onSave(payload, initial?.id);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to save dashboard.');
    } finally {
      setSaving(false);
    }
  };

  const secretValue = proxySecret || 'YOUR_SECRET';
  const npmSnippet = `location / {
    proxy_set_header X-Guest-Proxy-Secret "${secretValue}";
    include conf.d/include/proxy.conf;
}

location /api/guest/stream {
    proxy_set_header X-Guest-Proxy-Secret "${secretValue}";
    include conf.d/include/proxy.conf;
    proxy_http_version 1.1;
    proxy_set_header Connection "";
    proxy_buffering off;
    proxy_cache off;
    proxy_read_timeout 3600s;
}`;

  const copySnippet = async () => {
    await navigator.clipboard.writeText(npmSnippet);
    setCopiedSnippet(true);
    setTimeout(() => setCopiedSnippet(false), 1800);
  };

  return (
    <form onSubmit={handleSubmit} className="space-y-6 pb-16">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <button
          type="button"
          onClick={onCancel}
          className="inline-flex items-center gap-1.5 text-sm font-medium text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-100"
        >
          <ArrowLeft className="w-4 h-4" /> Back to Dashboards
        </button>

        <button
          type="submit"
          disabled={saving}
          className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl text-sm font-medium bg-slate-900 text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900 disabled:opacity-50"
        >
          <Save className="w-4 h-4" /> {saving ? 'Saving…' : 'Save Dashboard'}
        </button>
      </div>

      {error && (
        <div className="p-3.5 rounded-xl border border-rose-200 bg-rose-50 text-rose-700 dark:border-rose-500/30 dark:bg-rose-500/10 dark:text-rose-300 text-sm">
          {error}
        </div>
      )}

      {/* Basic settings */}
      <div className="rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5 shadow-soft dark:shadow-soft-dark space-y-4">
        <h2 className="text-base font-semibold">
          {initial ? `Edit "${initial.name}"` : 'New Guest Dashboard'}
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium text-slate-600 dark:text-slate-400 mb-1.5">
              Dashboard Name
            </label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Guest Suite"
              className="w-full px-3.5 py-2.5 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950 text-sm focus:outline-none focus:ring-2 focus:ring-sky-500"
              required
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-600 dark:text-slate-400 mb-1.5">
              Hostname(s) — comma-separated
            </label>
            <input
              type="text"
              value={hostnamesText}
              onChange={(e) => setHostnamesText(e.target.value)}
              placeholder="guest.home.sumitgt.com"
              className="w-full px-3.5 py-2.5 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950 text-sm font-mono focus:outline-none focus:ring-2 focus:ring-sky-500"
              required
            />
          </div>
        </div>

        <label className="inline-flex items-center gap-2.5 text-sm cursor-pointer">
          <input
            type="checkbox"
            checked={enabled}
            onChange={(e) => setEnabled(e.target.checked)}
            className="w-4 h-4 rounded accent-emerald-600"
          />
          <span>Dashboard enabled (uncheck to pause guest access instantly)</span>
        </label>
      </div>

      {/* Collapsible Security settings */}
      <div className="rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 overflow-hidden shadow-soft dark:shadow-soft-dark">
        <button
          type="button"
          onClick={() => setShowSecurity((s) => !s)}
          className="w-full flex items-center justify-between px-5 py-4 text-left hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors"
        >
          <div className="flex items-center gap-2.5">
            <Shield className="w-4 h-4 text-sky-600 dark:text-sky-400" />
            <div>
              <div className="text-sm font-semibold">Optional Security (PIN & Proxy Secret)</div>
              <div className="text-xs text-slate-500 dark:text-slate-400">
                Leave empty for zero-login instant access on your home network.
              </div>
            </div>
          </div>
          {showSecurity ? (
            <ChevronUp className="w-4 h-4 text-slate-400" />
          ) : (
            <ChevronDown className="w-4 h-4 text-slate-400" />
          )}
        </button>

        {showSecurity && (
          <div className="px-5 pb-5 pt-2 border-t border-slate-100 dark:border-slate-800 space-y-5">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-medium text-slate-600 dark:text-slate-400 mb-1.5">
                  Guest PIN {initial?.has_pin && !clearPin && '(currently set)'}
                </label>
                <div className="flex gap-2">
                  <input
                    type="password"
                    inputMode="numeric"
                    value={pinInput}
                    onChange={(e) => {
                      setPinInput(e.target.value);
                      if (e.target.value) setClearPin(false);
                    }}
                    placeholder={initial?.has_pin ? 'Enter new PIN to change' : 'Optional 4-6 digit PIN'}
                    className="flex-1 px-3.5 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950 text-sm"
                  />
                  {initial?.has_pin && (
                    <button
                      type="button"
                      onClick={() => {
                        setClearPin((c) => !c);
                        setPinInput('');
                      }}
                      className={`px-3 py-2 rounded-xl text-xs font-medium border ${
                        clearPin
                          ? 'bg-rose-50 text-rose-700 border-rose-200 dark:bg-rose-500/15 dark:text-rose-300 dark:border-rose-500/30'
                          : 'border-slate-200 dark:border-slate-700 text-slate-600 dark:text-slate-300'
                      }`}
                    >
                      {clearPin ? 'Will clear' : 'Clear'}
                    </button>
                  )}
                </div>
              </div>

              <div>
                <label className="block text-xs font-medium text-slate-600 dark:text-slate-400 mb-1.5">
                  NPM Proxy Secret (<code className="font-mono">X-Guest-Proxy-Secret</code>)
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={clearSecret ? '' : proxySecret}
                    onChange={(e) => {
                      setProxySecret(e.target.value);
                      setClearSecret(false);
                    }}
                    placeholder="Optional shared secret"
                    className="flex-1 px-3.5 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950 text-xs font-mono"
                  />
                  <button
                    type="button"
                    onClick={generateSecret}
                    className="px-3 py-2 rounded-xl text-xs font-medium bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700"
                  >
                    Generate
                  </button>
                  {(proxySecret || initial?.proxy_secret) && (
                    <button
                      type="button"
                      onClick={() => {
                        setProxySecret('');
                        setClearSecret(true);
                      }}
                      className="px-2.5 py-2 rounded-xl text-xs text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10"
                    >
                      Clear
                    </button>
                  )}
                </div>
              </div>
            </div>

            {proxySecret && !clearSecret && (
              <div className="rounded-xl bg-slate-950 text-slate-200 p-3.5 text-xs space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-slate-400 font-medium">
                    Nginx Proxy Manager — Advanced Custom Config
                  </span>
                  <button
                    type="button"
                    onClick={copySnippet}
                    className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-slate-800 hover:bg-slate-700 text-slate-200"
                  >
                    {copiedSnippet ? <Check className="w-3 h-3 text-emerald-400" /> : <Copy className="w-3 h-3" />}
                    {copiedSnippet ? 'Copied' : 'Copy'}
                  </button>
                </div>
                <pre className="overflow-x-auto font-mono text-[11px] leading-relaxed text-sky-300">
                  {npmSnippet}
                </pre>
                <p className="text-slate-400">
                  Only needed when port {guestPort} is published in the app's Network settings
                  (for a proxy on another machine). Paste into the proxy host's Advanced tab.
                </p>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Sections Builder */}
      <div className="space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold">Rooms & Devices</h2>
          <button
            type="button"
            onClick={addSection}
            className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs font-medium bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-700 hover:bg-slate-50 dark:hover:bg-slate-800"
          >
            <Plus className="w-3.5 h-3.5" /> Add Section
          </button>
        </div>

        {sections.map((sec, secIdx) => (
          <div
            key={sec.id ?? `new-${secIdx}`}
            className="rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 shadow-soft dark:shadow-soft-dark overflow-hidden"
          >
            <div className="flex flex-wrap items-center gap-3 px-5 py-3.5 border-b border-slate-100 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/40">
              <input
                type="text"
                value={sec.name}
                onChange={(e) => updateSection(secIdx, { name: e.target.value })}
                placeholder="Room / Section name"
                className="flex-1 min-w-[160px] px-3 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm font-semibold focus:outline-none focus:ring-2 focus:ring-sky-500"
              />
              <label className="inline-flex items-center gap-1.5 text-xs text-slate-600 dark:text-slate-400 cursor-pointer">
                <input
                  type="checkbox"
                  checked={sec.show_quick_actions}
                  onChange={(e) =>
                    updateSection(secIdx, { show_quick_actions: e.target.checked })
                  }
                  className="rounded accent-sky-600"
                />
                Quick actions
              </label>
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={() => moveSection(secIdx, -1)}
                  disabled={secIdx === 0}
                  className="p-1.5 rounded-lg hover:bg-slate-200 dark:hover:bg-slate-800 disabled:opacity-30"
                  aria-label="Move section up"
                >
                  <ArrowUp className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => moveSection(secIdx, 1)}
                  disabled={secIdx === sections.length - 1}
                  className="p-1.5 rounded-lg hover:bg-slate-200 dark:hover:bg-slate-800 disabled:opacity-30"
                  aria-label="Move section down"
                >
                  <ArrowDown className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => removeSection(secIdx)}
                  className="p-1.5 rounded-lg text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10"
                  aria-label="Delete section"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            <div className="p-4 space-y-2.5">
              {sec.devices.length === 0 ? (
                <div className="text-center py-6 text-xs text-slate-400">
                  No devices in this section yet.
                </div>
              ) : (
                sec.devices.map((dev, devIdx) => (
                  <div
                    key={dev.id ?? `${dev.entity_id}-${devIdx}`}
                    className="flex flex-wrap items-center gap-2.5 p-3 rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/50 dark:bg-slate-950/50"
                  >
                    <div className="w-9 h-9 rounded-lg bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 flex items-center justify-center shrink-0 text-slate-600 dark:text-slate-300">
                      <DeviceIcon icon={dev.icon} kind={dev.kind} className="w-4 h-4" />
                    </div>

                    <div className="flex-1 min-w-[220px] sm:min-w-[260px]">
                      <input
                        type="text"
                        value={dev.display_name}
                        onChange={(e) =>
                          updateDevice(secIdx, devIdx, { display_name: e.target.value })
                        }
                        className="w-full px-2.5 py-1 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm font-medium"
                      />
                      <div className="text-[11px] font-mono text-slate-400 mt-0.5 truncate">
                        {dev.entity_id}
                      </div>
                    </div>

                    <select
                      value={dev.kind}
                      onChange={(e) =>
                        updateDevice(secIdx, devIdx, {
                          kind: e.target.value as DeviceKind,
                        })
                      }
                      className="px-2 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs"
                    >
                      {dev.entity_id.startsWith('automation.') || dev.kind === 'automation' ? (
                        <option value="automation">Automation</option>
                      ) : (
                        <>
                          <option value="lamp">Lamp</option>
                          <option value="smart_plug">Smart Plug</option>
                          <option value="blind">Standard Blind</option>
                          <option value="tdbu_blind">TDBU Blind</option>
                        </>
                      )}
                    </select>

                    {dev.kind === 'automation' && (
                      <label
                        title="When checked, triggering bypasses the automation's conditions (skip_condition: true). Uncheck to require conditions to pass (skip_condition: false)."
                        className="inline-flex items-center gap-1.5 px-2 py-1 rounded-lg border border-violet-200 dark:border-violet-500/30 bg-violet-50/70 dark:bg-violet-500/10 text-xs text-violet-700 dark:text-violet-300 cursor-pointer"
                      >
                        <input
                          type="checkbox"
                          checked={dev.skip_condition ?? true}
                          onChange={(e) =>
                            updateDevice(secIdx, devIdx, {
                              skip_condition: e.target.checked,
                            })
                          }
                          className="rounded accent-violet-600"
                        />
                        <span>Skip conditions</span>
                      </label>
                    )}

                    <select
                      value={dev.icon ?? ''}
                      onChange={(e) =>
                        updateDevice(secIdx, devIdx, { icon: e.target.value || null })
                      }
                      className="px-2 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs"
                    >
                      {ICON_OPTIONS.filter((o) => o.kinds.includes(dev.kind)).map((o) => (
                        <option key={o.key} value={o.key}>
                          {o.label}
                        </option>
                      ))}
                    </select>

                    <div className="flex items-center gap-0.5">
                      <button
                        type="button"
                        onClick={() => moveDevice(secIdx, devIdx, -1)}
                        disabled={devIdx === 0}
                        className="p-1.5 rounded-lg hover:bg-slate-200 dark:hover:bg-slate-800 disabled:opacity-30"
                        aria-label="Move device up"
                      >
                        <ArrowUp className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => moveDevice(secIdx, devIdx, 1)}
                        disabled={devIdx === sec.devices.length - 1}
                        className="p-1.5 rounded-lg hover:bg-slate-200 dark:hover:bg-slate-800 disabled:opacity-30"
                        aria-label="Move device down"
                      >
                        <ArrowDown className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => removeDevice(secIdx, devIdx)}
                        className="p-1.5 rounded-lg text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10"
                        aria-label="Remove device"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                ))
              )}

              <button
                type="button"
                onClick={() => setPickerSectionIndex(secIdx)}
                className="w-full py-2.5 rounded-xl border border-dashed border-slate-300 dark:border-slate-700 text-xs font-medium text-slate-600 dark:text-slate-300 hover:border-sky-400 hover:text-sky-600 dark:hover:text-sky-400 transition-colors flex items-center justify-center gap-1.5"
              >
                <Plus className="w-3.5 h-3.5" /> Add Device to {sec.name || 'Section'}
              </button>
            </div>
          </div>
        ))}
      </div>

      {pickerSectionIndex !== null && (
        <EntityPicker
          entities={entities}
          alreadySelected={alreadySelected}
          onAdd={(entity, kind) => addEntityToSection(pickerSectionIndex, entity, kind)}
          onClose={() => setPickerSectionIndex(null)}
        />
      )}
    </form>
  );
}
