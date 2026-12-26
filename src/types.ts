export type ThemeName = "obsidian" | "glass" | "rust";

export interface AppEntry {
  id: string;
  name: string;
  subtitle: string;
  launch_target: string;
  entry_type: string;
  icon_base64: string | null;
}

export interface CenrustSettings {
  toggle_hotkey: string;
  clipboard_hotkey: string;
  launch_at_startup: boolean;
  hide_on_blur: boolean;
  max_results: number;
  theme: ThemeName;
  extra_search_dirs: string[];
  excluded_dirs: string[];
}

export interface AppInfo {
  version: string;
  config_dir: string;
  config_path: string;
  cache_dir: string;
  app_count: number;
  icon_cache_count: number;
}
