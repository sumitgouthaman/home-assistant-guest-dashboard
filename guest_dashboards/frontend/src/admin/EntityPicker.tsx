import { useEffect, useMemo, useState } from 'react';
import { ChevronDown, ChevronRight, Check, Search, X } from 'lucide-react';
import type { DeviceKind, PickerEntity } from '../shared/types';
import { DeviceIcon } from '../shared/icons';

type Tab = 'lamp' | 'smart_plug' | 'blind' | 'automation';

interface EntityPickerProps {
  entities: PickerEntity[];
  alreadySelected: Set<string>;
  onAdd: (entity: PickerEntity, kind: DeviceKind) => void;
  onClose: () => void;
}

export function EntityPicker({
  entities,
  alreadySelected,
  onAdd,
  onClose,
}: EntityPickerProps) {
  const [tab, setTab] = useState<Tab>('blind');
  const [query, setQuery] = useState('');
  const [showSubEntities, setShowSubEntities] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return entities.filter((e) => {
      const matchesTab =
        tab === 'blind'
          ? e.suggested_kind === 'blind' || e.suggested_kind === 'tdbu_blind'
          : e.suggested_kind === tab;
      if (!matchesTab) return false;
      if (!q) return true;
      return (
        e.friendly_name.toLowerCase().includes(q) ||
        e.entity_id.toLowerCase().includes(q)
      );
    });
  }, [entities, tab, query]);

  const primaryEntities = filtered.filter((e) => !e.is_tdbu_sub_entity);
  const subEntities = filtered.filter((e) => e.is_tdbu_sub_entity);

  const tabs: Array<{ key: Tab; label: string; count: number }> = [
    {
      key: 'blind',
      label: 'Motionblinds',
      count: entities.filter(
        (e) =>
          (e.suggested_kind === 'blind' || e.suggested_kind === 'tdbu_blind') &&
          !e.is_tdbu_sub_entity
      ).length,
    },
    {
      key: 'lamp',
      label: 'Lamps',
      count: entities.filter((e) => e.suggested_kind === 'lamp').length,
    },
    {
      key: 'smart_plug',
      label: 'Smart Plugs',
      count: entities.filter((e) => e.suggested_kind === 'smart_plug').length,
    },
    {
      key: 'automation',
      label: 'Automations',
      count: entities.filter((e) => e.suggested_kind === 'automation').length,
    },
  ];

  const renderRow = (entity: PickerEntity) => {
    const added = alreadySelected.has(entity.entity_id);
    const isTdbu = entity.suggested_kind === 'tdbu_blind';
    return (
      <div
        key={entity.entity_id}
        className="flex items-center gap-3 p-3 rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 hover:border-slate-300 dark:hover:border-slate-700 transition-colors"
      >
        <div
          className={`w-10 h-10 rounded-xl flex items-center justify-center shrink-0 ${
            isTdbu
              ? 'bg-sky-50 text-sky-600 dark:bg-sky-500/15 dark:text-sky-400'
              : entity.suggested_kind === 'lamp'
                ? 'bg-amber-50 text-amber-600 dark:bg-amber-500/15 dark:text-amber-400'
                : entity.suggested_kind === 'smart_plug'
                  ? 'bg-emerald-50 text-emerald-600 dark:bg-emerald-500/15 dark:text-emerald-400'
                  : entity.suggested_kind === 'automation'
                    ? 'bg-violet-50 text-violet-600 dark:bg-violet-500/15 dark:text-violet-400'
                    : 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300'
          }`}
        >
          <DeviceIcon kind={entity.suggested_kind} />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="font-medium text-sm leading-snug text-slate-900 dark:text-slate-100 break-words">
              {entity.friendly_name}
            </span>
            {isTdbu && (
              <span className="px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide rounded-md bg-sky-100 text-sky-700 dark:bg-sky-500/20 dark:text-sky-300">
                TDBU Combined
              </span>
            )}
            {entity.is_tdbu_sub_entity && (
              <span className="px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide rounded-md bg-amber-100 text-amber-700 dark:bg-amber-500/20 dark:text-amber-300">
                Individual Rail
              </span>
            )}
          </div>
          <div className="flex items-center gap-2 text-xs text-slate-500 dark:text-slate-400 mt-0.5 truncate">
            <span className="font-mono truncate">{entity.entity_id}</span>
            <span>·</span>
            <span className="capitalize">{entity.state}</span>
          </div>
          {entity.tdbu_parent_hint && (
            <p className="text-[11px] text-amber-600 dark:text-amber-400 mt-0.5">
              Prefer using <code className="font-mono">{entity.tdbu_parent_hint}</code> for dual-rail control.
            </p>
          )}
        </div>
        <button
          type="button"
          onClick={() => onAdd(entity, entity.suggested_kind)}
          className={`px-3 py-2 rounded-lg text-xs font-medium transition-colors shrink-0 flex items-center gap-1.5 ${
            added
              ? 'bg-emerald-50 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300 border border-emerald-200 dark:border-emerald-500/30'
              : 'bg-slate-900 text-white hover:bg-slate-800 dark:bg-slate-100 dark:text-slate-900 dark:hover:bg-white'
          }`}
        >
          {added ? (
            <>
              <Check className="w-3.5 h-3.5" /> Add again
            </>
          ) : (
            'Add'
          )}
        </button>
      </div>
    );
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 backdrop-blur-sm p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-2xl max-h-[85vh] flex flex-col rounded-2xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900">
          <div>
            <h3 className="text-base font-semibold">Add Device from Home Assistant</h3>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Select lamps, smart plugs, Motionblinds, or automations.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-2 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-500"
            aria-label="Close picker"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="px-5 pt-4 pb-3 space-y-3 bg-white dark:bg-slate-900 border-b border-slate-200 dark:border-slate-800">
          <div className="relative">
            <Search className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search by friendly name or entity_id..."
              className="w-full pl-9 pr-3 py-2 text-sm rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-950 focus:outline-none focus:ring-2 focus:ring-sky-500"
              autoFocus
            />
          </div>

          <div className="flex flex-wrap gap-1.5">
            {tabs.map((t) => (
              <button
                key={t.key}
                type="button"
                onClick={() => setTab(t.key)}
                className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                  tab === t.key
                    ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900'
                    : 'bg-slate-100 text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700'
                }`}
              >
                {t.label}{' '}
                <span className="opacity-70 ml-1">{t.count}</span>
              </button>
            ))}
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-2.5">
          {primaryEntities.length === 0 && subEntities.length === 0 && (
            <div className="text-center py-10 text-sm text-slate-500 dark:text-slate-400">
              No matching entities found.
            </div>
          )}

          {primaryEntities.map(renderRow)}

          {subEntities.length > 0 && (
            <div className="pt-3">
              <button
                type="button"
                onClick={() => setShowSubEntities((s) => !s)}
                className="flex items-center gap-1.5 text-xs font-medium text-slate-500 hover:text-slate-700 dark:text-slate-400 dark:hover:text-slate-200 mb-2"
              >
                {showSubEntities ? (
                  <ChevronDown className="w-4 h-4" />
                ) : (
                  <ChevronRight className="w-4 h-4" />
                )}
                Individual TDBU rails ({subEntities.length}) — use Combined instead
              </button>
              {showSubEntities && (
                <div className="space-y-2 opacity-85">
                  {subEntities.map(renderRow)}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
