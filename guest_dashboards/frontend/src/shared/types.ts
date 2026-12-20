export type DeviceKind = 'lamp' | 'smart_plug' | 'blind' | 'tdbu_blind' | 'automation';

export interface AdminStatus {
  ha_connected: boolean;
  mode: 'live' | 'mock' | string;
  default_guest_scheme: 'http' | 'https' | string;
  guest_port: number;
  version: string;
  auth_mode: 'supervisor' | 'token' | 'mock' | 'none' | string;
  internal_hostname: string | null;
}

export interface DashboardSummary {
  id: string;
  name: string;
  hostnames: string[];
  enabled: boolean;
  has_pin: boolean;
  has_proxy_secret: boolean;
  section_count: number;
  device_count: number;
  created_at: string;
  updated_at: string;
}

export interface DeviceConfig {
  id?: string;
  section_id?: string;
  entity_id: string;
  kind: DeviceKind;
  display_name: string;
  icon?: string | null;
  sort_order?: number;
  skip_condition?: boolean;
}

export interface SectionConfig {
  id?: string;
  dashboard_id?: string;
  name: string;
  sort_order?: number;
  show_quick_actions: boolean;
  devices: DeviceConfig[];
}

export interface Dashboard {
  id: string;
  name: string;
  hostnames: string[];
  enabled: boolean;
  has_pin: boolean;
  pin_version: number;
  proxy_secret?: string | null;
  sections: SectionConfig[];
  created_at: string;
  updated_at: string;
}

export interface SaveDashboardRequest {
  name: string;
  hostnames: string[];
  enabled: boolean;
  pin?: string;
  proxy_secret?: string;
  sections: Array<{
    id?: string;
    name: string;
    show_quick_actions: boolean;
    devices: Array<{
      id?: string;
      entity_id: string;
      kind: DeviceKind;
      display_name: string;
      icon?: string | null;
      skip_condition?: boolean;
    }>;
  }>;
}

export interface PickerEntity {
  entity_id: string;
  domain: string;
  friendly_name: string;
  state: string;
  suggested_kind: DeviceKind;
  is_tdbu_sub_entity: boolean;
  tdbu_parent_hint?: string | null;
  supports_brightness: boolean;
  supports_color_temp: boolean;
  supports_color: boolean;
  supports_position: boolean;
  supports_tilt: boolean;
}

export interface ActivityEntry {
  id: number;
  timestamp: string;
  dashboard_id: string;
  dashboard_name: string;
  device_id?: string | null;
  device_name: string;
  entity_id: string;
  action: string;
  details: Record<string, unknown>;
  client_ip?: string | null;
}

export interface GuestDeviceState {
  available: boolean;
  state: string;
  is_on?: boolean;
  is_running?: boolean;
  brightness_pct?: number;
  supports_brightness?: boolean;
  supports_color_temp?: boolean;
  color_temp_kelvin?: number;
  min_color_temp_kelvin?: number;
  max_color_temp_kelvin?: number;
  supports_color?: boolean;
  rgb_color?: [number, number, number];
  position?: number;
  supports_position?: boolean;
  supports_tilt?: boolean;
  tilt_position?: number;
  top_position?: number;
  bottom_position?: number;
  width?: number;
}

export interface GuestDeviceView {
  id: string;
  kind: DeviceKind;
  display_name: string;
  icon?: string | null;
  state: GuestDeviceState;
}

export interface GuestSectionView {
  id: string;
  name: string;
  show_quick_actions: boolean;
  devices: GuestDeviceView[];
}

export interface GuestDashboardView {
  dashboard_name: string;
  sections: GuestSectionView[];
}
