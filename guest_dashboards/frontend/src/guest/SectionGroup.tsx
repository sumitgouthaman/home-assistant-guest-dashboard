import type { GuestSectionView } from '../shared/types';
import { AutomationCard } from './cards/AutomationCard';
import { LampCard } from './cards/LampCard';
import { SmartPlugCard } from './cards/SmartPlugCard';
import { StandardBlindCard } from './cards/StandardBlindCard';
import { TdbuBlindCard } from './cards/TdbuBlindCard';

interface SectionGroupProps {
  section: GuestSectionView;
  onDeviceAction: (
    deviceId: string,
    action: string,
    params?: Record<string, unknown>
  ) => Promise<boolean> | void;
  onSectionAction: (sectionId: string, action: string) => void;
}

export function SectionGroup({
  section,
  onDeviceAction,
  onSectionAction,
}: SectionGroupProps) {
  const hasLamps = section.devices.some((d) => d.kind === 'lamp');
  const hasBlinds = section.devices.some(
    (d) => d.kind === 'blind' || d.kind === 'tdbu_blind'
  );
  const hasTdbu = section.devices.some((d) => d.kind === 'tdbu_blind');

  const blinds = section.devices.filter(
    (d) => d.kind === 'blind' || d.kind === 'tdbu_blind'
  );
  const lightsAndPlugs = section.devices.filter(
    (d) => d.kind === 'lamp' || d.kind === 'smart_plug'
  );
  const automations = section.devices.filter((d) => d.kind === 'automation');

  return (
    <section className="space-y-3.5">
      <div className="flex flex-wrap items-center justify-between gap-2 px-1">
        <h2 className="text-lg font-semibold tracking-tight text-slate-900 dark:text-slate-100">
          {section.name}
        </h2>

        {section.show_quick_actions && (hasLamps || hasBlinds) && (
          <div className="flex items-center gap-1.5 flex-wrap">
            {hasLamps && (
              <button
                type="button"
                onClick={() => onSectionAction(section.id, 'lights_off')}
                className="px-2.5 py-1.5 rounded-full text-[11px] font-medium bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800"
              >
                Lights Off
              </button>
            )}
            {hasBlinds && (
              <>
                <button
                  type="button"
                  onClick={() => onSectionAction(section.id, 'blinds_open')}
                  className="px-2.5 py-1.5 rounded-full text-[11px] font-medium bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800"
                >
                  Open
                </button>
                {hasTdbu && (
                  <button
                    type="button"
                    onClick={() => onSectionAction(section.id, 'blinds_privacy')}
                    className="px-2.5 py-1.5 rounded-full text-[11px] font-medium bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800"
                  >
                    Privacy
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => onSectionAction(section.id, 'blinds_close')}
                  className="px-2.5 py-1.5 rounded-full text-[11px] font-medium bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800"
                >
                  Close
                </button>
              </>
            )}
          </div>
        )}
      </div>

      {blinds.length > 0 && (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
          {blinds.map((dev) =>
            dev.kind === 'tdbu_blind' ? (
              <TdbuBlindCard
                key={dev.id}
                device={dev}
                onAction={(action, params) => onDeviceAction(dev.id, action, params)}
              />
            ) : (
              <StandardBlindCard
                key={dev.id}
                device={dev}
                onAction={(action, params) => onDeviceAction(dev.id, action, params)}
              />
            )
          )}
        </div>
      )}

      {lightsAndPlugs.length > 0 && (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
          {lightsAndPlugs.map((dev) =>
            dev.kind === 'lamp' ? (
              <LampCard
                key={dev.id}
                device={dev}
                onAction={(action, params) => onDeviceAction(dev.id, action, params)}
              />
            ) : (
              <SmartPlugCard
                key={dev.id}
                device={dev}
                onAction={(action, params) => onDeviceAction(dev.id, action, params)}
              />
            )
          )}
        </div>
      )}

      {automations.length > 0 && (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
          {automations.map((dev) => (
            <AutomationCard
              key={dev.id}
              device={dev}
              onAction={(action, params) => onDeviceAction(dev.id, action, params)}
            />
          ))}
        </div>
      )}
    </section>
  );
}
