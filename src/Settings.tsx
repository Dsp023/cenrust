import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AppInfo, CenrustSettings, ThemeName } from "./types";

type TabId = "general" | "shortcuts" | "search" | "about";

const THEMES: { id: ThemeName; label: string; desc: string; swatch: string }[] = [
  {
    id: "obsidian",
    label: "Obsidian",
    desc: "Deep matte charcoal",
    swatch: "from-[#141416] via-[#1f1f24] to-[#2e2e36] border-white/15",
  },
  {
    id: "glass",
    label: "Glass",
    desc: "Frosted slate translucency",
    swatch: "from-[#0f172a] via-[#1e293b] to-[#38bdf8]/40 border-sky-300/30",
  },
  {
    id: "rust",
    label: "Rust",
    desc: "Warm copper & ember",
    swatch: "from-[#191311] via-[#2b1d17] to-[#f97316]/50 border-orange-400/35",
  },
];

function formatKeyCombo(e: React.KeyboardEvent<HTMLInputElement>): string | null {
  const key = e.key;
  if (["Control", "Alt", "Shift", "Meta"].includes(key)) {
    return null;
  }

  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");

  if (parts.length === 0) return null;

  let normalized = key;
  if (key === " ") normalized = "Space";
  else if (key.length === 1) normalized = key.toUpperCase();

  parts.push(normalized);
  return parts.join("+");
}

function Toggle({
  checked,
  onChange,
  label,
  description,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  description: string;
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-3 border-b border-white/5 last:border-b-0">
      <div className="min-w-0">
        <div className="text-sm font-medium text-zinc-100">{label}</div>
        <div className="text-xs text-zinc-400 mt-0.5">{description}</div>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer rounded-full border transition-colors ${
          checked
            ? "bg-orange-500 border-orange-400/50"
            : "bg-zinc-800 border-white/15"
        }`}
      >
        <span
          className={`pointer-events-none inline-block h-5 w-5 transform rounded-full bg-white shadow transition-transform mt-[1px] ${
            checked ? "translate-x-[21px]" : "translate-x-[1px]"
          }`}
        />
      </button>
    </div>
  );
}

export default function Settings() {
  const [activeTab, setActiveTab] = useState<TabId>("general");
  const [settings, setSettings] = useState<CenrustSettings | null>(null);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [newExtraDir, setNewExtraDir] = useState("");
  const [newExcludedDir, setNewExcludedDir] = useState("");
  const [recordingField, setRecordingField] = useState<"toggle" | "clipboard" | null>(null);
  const [statusMsg, setStatusMsg] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [saving, setSaving] = useState(false);

  const loadAll = useCallback(async () => {
    try {
      const [cfg, info] = await Promise.all([
        invoke<CenrustSettings>("get_settings"),
        invoke<AppInfo>("get_app_info"),
      ]);
      setSettings(cfg);
      setAppInfo(info);
    } catch (err) {
      setStatusMsg({ kind: "err", text: `Failed to load settings: ${String(err)}` });
    }
  }, []);

  useEffect(() => {
    void loadAll();
    const unlistenOpened = listen("cenrust://settings-opened", () => {
      setStatusMsg(null);
      void loadAll();
    });
    const unlistenChanged = listen<CenrustSettings>("cenrust://settings-changed", (event) => {
      setSettings(event.payload);
    });
    return () => {
      void unlistenOpened.then((fn) => fn());
      void unlistenChanged.then((fn) => fn());
    };
  }, [loadAll]);

  const showStatus = (kind: "ok" | "err", text: string) => {
    setStatusMsg({ kind, text });
    if (kind === "ok") {
      window.setTimeout(() => {
        setStatusMsg((curr) => (curr?.text === text ? null : curr));
      }, 3000);
    }
  };

  const persistSettings = async (next: CenrustSettings, successLabel = "Settings saved.") => {
    setSaving(true);
    setStatusMsg(null);
    try {
      const saved = await invoke<CenrustSettings>("save_settings", { newSettings: next });
      setSettings(saved);
      showStatus("ok", successLabel);
    } catch (err) {
      showStatus("err", String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleReset = async () => {
    setSaving(true);
    try {
      const defaults = await invoke<CenrustSettings>("reset_settings");
      setSettings(defaults);
      showStatus("ok", "Restored default settings.");
    } catch (err) {
      showStatus("err", String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleReindex = async () => {
    try {
      await invoke("reindex_apps");
      showStatus("ok", "Reindexing apps in the background...");
      window.setTimeout(() => void loadAll(), 1500);
    } catch (err) {
      showStatus("err", String(err));
    }
  };

  const handleClearIcons = async () => {
    try {
      const removed = await invoke<number>("clear_icon_cache");
      showStatus("ok", `Cleared ${removed} cached icon${removed === 1 ? "" : "s"} and rebuilding.`);
      window.setTimeout(() => void loadAll(), 1500);
    } catch (err) {
      showStatus("err", String(err));
    }
  };

  const handleClearUsage = async () => {
    try {
      await invoke("clear_usage_stats");
      showStatus("ok", "Usage history cleared.");
    } catch (err) {
      showStatus("err", String(err));
    }
  };

  const handleOpenFolder = async () => {
    try {
      await invoke("open_data_folder");
    } catch (err) {
      showStatus("err", String(err));
    }
  };

  const bgClass =
    settings?.theme === "rust"
      ? "bg-[#15100e]"
      : settings?.theme === "glass"
      ? "bg-[#0e1524]"
      : "bg-[#111113]";

  if (!settings) {
    return (
      <div className={`h-screen w-screen ${bgClass} text-zinc-300 flex items-center justify-center text-sm`}>
        Loading Cenrust Settings...
      </div>
    );
  }

  const tabs: { id: TabId; label: string }[] = [
    { id: "general", label: "General" },
    { id: "shortcuts", label: "Shortcuts" },
    { id: "search", label: "Search & Index" },
    { id: "about", label: "About" },
  ];

  const addExtraDir = () => {
    const trimmed = newExtraDir.trim();
    if (!trimmed) return;
    if (!settings.extra_search_dirs.includes(trimmed)) {
      setSettings({
        ...settings,
        extra_search_dirs: [...settings.extra_search_dirs, trimmed],
      });
    }
    setNewExtraDir("");
  };

  const addExcludedDir = () => {
    const trimmed = newExcludedDir.trim();
    if (!trimmed) return;
    if (!settings.excluded_dirs.includes(trimmed)) {
      setSettings({
        ...settings,
        excluded_dirs: [...settings.excluded_dirs, trimmed],
      });
    }
    setNewExcludedDir("");
  };

  return (
    <div className={`h-screen w-screen ${bgClass} text-zinc-100 flex flex-col overflow-hidden select-none`}>
      <div className="flex flex-1 min-h-0">
        {/* Sidebar */}
        <aside className="w-44 shrink-0 border-r border-white/10 bg-black/20 p-3 flex flex-col gap-1">
          <div className="px-2.5 pt-1 pb-3">
            <div className="text-sm font-semibold tracking-tight text-white">Cenrust</div>
            <div className="text-[11px] text-zinc-500">Preferences</div>
          </div>

          {tabs.map((tab) => {
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => setActiveTab(tab.id)}
                className={`px-2.5 py-2 rounded-lg text-left text-xs font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-white/10 text-white border border-white/10"
                    : "text-zinc-400 hover:text-zinc-200 hover:bg-white/5 border border-transparent"
                }`}
              >
                {tab.label}
              </button>
            );
          })}
        </aside>

        {/* Main Content */}
        <main className="flex-1 overflow-y-auto p-5 space-y-5">
          {activeTab === "general" && (
            <section className="space-y-5">
              <div>
                <h1 className="text-base font-semibold text-white">General</h1>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Customize Cenrust appearance and startup behavior.
                </p>
              </div>

              <div className="space-y-2">
                <div className="text-xs font-medium text-zinc-300">Theme</div>
                <div className="grid grid-cols-3 gap-2.5">
                  {THEMES.map((item) => {
                    const selected = settings.theme === item.id;
                    return (
                      <button
                        key={item.id}
                        type="button"
                        onClick={() => setSettings({ ...settings, theme: item.id })}
                        className={`p-2.5 rounded-xl border text-left transition-all cursor-pointer ${
                          selected
                            ? "border-orange-400/70 bg-white/8"
                            : "border-white/10 bg-white/[0.02] hover:bg-white/[0.05]"
                        }`}
                      >
                        <div className={`h-8 rounded-lg bg-gradient-to-br border mb-2 ${item.swatch}`} />
                        <div className="text-xs font-medium text-zinc-100">{item.label}</div>
                        <div className="text-[10px] text-zinc-400">{item.desc}</div>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="bg-white/[0.03] border border-white/10 rounded-xl px-4">
                <Toggle
                  checked={settings.launch_at_startup}
                  onChange={(val) => setSettings({ ...settings, launch_at_startup: val })}
                  label="Launch at Windows Startup"
                  description="Start Cenrust quietly in the system tray when you sign in."
                />
                <Toggle
                  checked={settings.hide_on_blur}
                  onChange={(val) => setSettings({ ...settings, hide_on_blur: val })}
                  label="Hide on Blur"
                  description="Automatically hide the launcher when clicking outside the window."
                />
              </div>

              <div className="bg-white/[0.03] border border-white/10 rounded-xl p-4 space-y-2">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-sm font-medium text-zinc-100">Maximum Search Results</div>
                    <div className="text-xs text-zinc-400">
                      Number of rows shown in the launcher palette (3–15).
                    </div>
                  </div>
                  <span className="text-sm font-semibold text-orange-300 tabular-nums w-8 text-right">
                    {settings.max_results}
                  </span>
                </div>
                <input
                  type="range"
                  min={3}
                  max={15}
                  value={settings.max_results}
                  onChange={(e) =>
                    setSettings({ ...settings, max_results: Number(e.target.value) })
                  }
                  className="w-full accent-orange-500 cursor-pointer"
                />
              </div>
            </section>
          )}

          {activeTab === "shortcuts" && (
            <section className="space-y-5">
              <div>
                <h1 className="text-base font-semibold text-white">Shortcuts</h1>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Click a field and press your desired key combination, or type it directly.
                </p>
              </div>

              <div className="bg-white/[0.03] border border-white/10 rounded-xl p-4 space-y-4">
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between">
                    <label className="text-sm font-medium text-zinc-100">Toggle Launcher</label>
                    <button
                      type="button"
                      onClick={() => setSettings({ ...settings, toggle_hotkey: "Alt+Space" })}
                      className="text-[11px] text-zinc-400 hover:text-zinc-200 cursor-pointer"
                    >
                      Use Default
                    </button>
                  </div>
                  <input
                    type="text"
                    value={settings.toggle_hotkey}
                    onFocus={() => setRecordingField("toggle")}
                    onBlur={() => setRecordingField(null)}
                    onChange={(e) => setSettings({ ...settings, toggle_hotkey: e.target.value })}
                    onKeyDown={(e) => {
                      const combo = formatKeyCombo(e);
                      if (combo) {
                        e.preventDefault();
                        setSettings({ ...settings, toggle_hotkey: combo });
                      }
                    }}
                    placeholder="Alt+Space"
                    className={`w-full px-3 py-2 rounded-lg text-sm bg-black/30 border outline-none text-zinc-100 ${
                      recordingField === "toggle"
                        ? "border-orange-400/70"
                        : "border-white/10 focus:border-white/25"
                    }`}
                  />
                  <div className="text-[11px] text-zinc-500">
                    Opens or hides Cenrust from anywhere in Windows.
                  </div>
                </div>

                <div className="border-t border-white/5 pt-4 space-y-1.5">
                  <div className="flex items-center justify-between">
                    <label className="text-sm font-medium text-zinc-100">Clipboard History</label>
                    <button
                      type="button"
                      onClick={() => setSettings({ ...settings, clipboard_hotkey: "Alt+V" })}
                      className="text-[11px] text-zinc-400 hover:text-zinc-200 cursor-pointer"
                    >
                      Use Default
                    </button>
                  </div>
                  <input
                    type="text"
                    value={settings.clipboard_hotkey}
                    onFocus={() => setRecordingField("clipboard")}
                    onBlur={() => setRecordingField(null)}
                    onChange={(e) =>
                      setSettings({ ...settings, clipboard_hotkey: e.target.value })
                    }
                    onKeyDown={(e) => {
                      const combo = formatKeyCombo(e);
                      if (combo) {
                        e.preventDefault();
                        setSettings({ ...settings, clipboard_hotkey: combo });
                      }
                    }}
                    placeholder="Alt+V"
                    className={`w-full px-3 py-2 rounded-lg text-sm bg-black/30 border outline-none text-zinc-100 ${
                      recordingField === "clipboard"
                        ? "border-orange-400/70"
                        : "border-white/10 focus:border-white/25"
                    }`}
                  />
                  <div className="text-[11px] text-zinc-500">
                    Jumps straight to recent copied text snippets (also available via <code>cb</code>).
                  </div>
                </div>
              </div>

              <div className="text-[11px] text-zinc-400 bg-white/[0.02] border border-white/5 rounded-lg p-3">
                If a shortcut is already taken by Windows or another app, Cenrust will keep your
                previous working shortcut active and show an error message below.
              </div>
            </section>
          )}

          {activeTab === "search" && (
            <section className="space-y-5">
              <div>
                <h1 className="text-base font-semibold text-white">Search & Index</h1>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Configure folders for quick file search (<code>f &lt;query&gt;</code>) and manage cached data.
                </p>
              </div>

              {/* Extra folders */}
              <div className="bg-white/[0.03] border border-white/10 rounded-xl p-4 space-y-3">
                <div>
                  <div className="text-sm font-medium text-zinc-100">Extra Search Folders</div>
                  <div className="text-xs text-zinc-400">
                    Searched alongside Desktop, Documents, and Downloads.
                  </div>
                </div>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={newExtraDir}
                    onChange={(e) => setNewExtraDir(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        addExtraDir();
                      }
                    }}
                    placeholder="C:\Users\You\Projects"
                    className="flex-1 px-3 py-1.5 rounded-lg text-xs bg-black/30 border border-white/10 outline-none text-zinc-100 focus:border-white/25"
                  />
                  <button
                    type="button"
                    onClick={addExtraDir}
                    className="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/10 hover:bg-white/15 border border-white/10 cursor-pointer"
                  >
                    Add
                  </button>
                </div>
                {settings.extra_search_dirs.length === 0 ? (
                  <div className="text-[11px] text-zinc-500">No extra folders added.</div>
                ) : (
                  <ul className="space-y-1.5">
                    {settings.extra_search_dirs.map((dir) => (
                      <li
                        key={dir}
                        className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-black/25 border border-white/5 text-xs text-zinc-300"
                      >
                        <span className="truncate select-text">{dir}</span>
                        <button
                          type="button"
                          onClick={() =>
                            setSettings({
                              ...settings,
                              extra_search_dirs: settings.extra_search_dirs.filter((d) => d !== dir),
                            })
                          }
                          className="text-zinc-500 hover:text-red-300 px-1 cursor-pointer"
                          aria-label={`Remove ${dir}`}
                        >
                          ×
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              {/* Excluded dirs */}
              <div className="bg-white/[0.03] border border-white/10 rounded-xl p-4 space-y-3">
                <div>
                  <div className="text-sm font-medium text-zinc-100">Excluded Folder Names</div>
                  <div className="text-xs text-zinc-400">
                    Directories skipped during quick file searches.
                  </div>
                </div>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={newExcludedDir}
                    onChange={(e) => setNewExcludedDir(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        addExcludedDir();
                      }
                    }}
                    placeholder="e.g. venv"
                    className="flex-1 px-3 py-1.5 rounded-lg text-xs bg-black/30 border border-white/10 outline-none text-zinc-100 focus:border-white/25"
                  />
                  <button
                    type="button"
                    onClick={addExcludedDir}
                    className="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/10 hover:bg-white/15 border border-white/10 cursor-pointer"
                  >
                    Add
                  </button>
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {settings.excluded_dirs.map((dir) => (
                    <span
                      key={dir}
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-white/8 border border-white/10 text-[11px] text-zinc-300"
                    >
                      {dir}
                      <button
                        type="button"
                        onClick={() =>
                          setSettings({
                            ...settings,
                            excluded_dirs: settings.excluded_dirs.filter((d) => d !== dir),
                          })
                        }
                        className="text-zinc-500 hover:text-red-300 cursor-pointer"
                        aria-label={`Remove ${dir}`}
                      >
                        ×
                      </button>
                    </span>
                  ))}
                </div>
              </div>

              {/* Index & Maintenance */}
              <div className="bg-white/[0.03] border border-white/10 rounded-xl p-4 space-y-2.5">
                <div className="text-sm font-medium text-zinc-100 mb-1">Maintenance</div>
                <div className="grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    onClick={() => void handleReindex()}
                    className="px-3 py-2 rounded-lg text-xs font-medium bg-white/8 hover:bg-white/12 border border-white/10 cursor-pointer"
                  >
                    Rebuild App Index
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleClearIcons()}
                    className="px-3 py-2 rounded-lg text-xs font-medium bg-white/8 hover:bg-white/12 border border-white/10 cursor-pointer"
                  >
                    Clear Icon Cache
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleClearUsage()}
                    className="px-3 py-2 rounded-lg text-xs font-medium bg-white/8 hover:bg-white/12 border border-white/10 cursor-pointer"
                  >
                    Clear Usage Stats
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleReset()}
                    disabled={saving}
                    className="px-3 py-2 rounded-lg text-xs font-medium bg-red-500/15 hover:bg-red-500/25 border border-red-400/25 text-red-200 cursor-pointer disabled:opacity-50"
                  >
                    Reset Defaults
                  </button>
                </div>
              </div>
            </section>
          )}

          {activeTab === "about" && (
            <section className="space-y-5">
              <div className="bg-white/[0.03] border border-white/10 rounded-xl p-5 flex items-start justify-between gap-4">
                <div>
                  <h1 className="text-lg font-semibold text-white">Cenrust</h1>
                  <p className="text-xs text-zinc-400 mt-1">
                    Fast, lightweight Spotlight-style application launcher for Windows 11 built
                    with Rust, Tauri v2, React, TypeScript, and Tailwind CSS.
                  </p>
                </div>
                <span className="px-2 py-0.5 rounded-md bg-orange-500/15 border border-orange-400/30 text-[11px] font-medium text-orange-300 shrink-0">
                  v{appInfo?.version ?? "0.1.0"}
                </span>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div className="bg-white/[0.03] border border-white/10 rounded-xl p-3.5">
                  <div className="text-[11px] text-zinc-400">Indexed Apps</div>
                  <div className="text-xl font-semibold text-white mt-0.5 tabular-nums">
                    {appInfo?.app_count ?? 0}
                  </div>
                </div>
                <div className="bg-white/[0.03] border border-white/10 rounded-xl p-3.5">
                  <div className="text-[11px] text-zinc-400">Cached Icons</div>
                  <div className="text-xl font-semibold text-white mt-0.5 tabular-nums">
                    {appInfo?.icon_cache_count ?? 0}
                  </div>
                </div>
              </div>

              <div className="bg-white/[0.03] border border-white/10 rounded-xl p-4 space-y-3">
                <div className="space-y-1">
                  <div className="text-xs font-medium text-zinc-300">Configuration Folder</div>
                  <div className="flex items-center justify-between gap-2 bg-black/30 border border-white/10 rounded-lg px-3 py-2">
                    <span className="text-[11px] text-zinc-400 truncate select-text">
                      {appInfo?.config_dir ?? "%APPDATA%\\cenrust"}
                    </span>
                    <button
                      type="button"
                      onClick={() => void handleOpenFolder()}
                      className="px-2.5 py-1 rounded-md text-[11px] font-medium bg-white/10 hover:bg-white/15 border border-white/10 text-zinc-100 shrink-0 cursor-pointer"
                    >
                      Open folder
                    </button>
                  </div>
                </div>

                <div className="space-y-1">
                  <div className="text-xs font-medium text-zinc-300">Icon & Usage Cache</div>
                  <div className="bg-black/30 border border-white/10 rounded-lg px-3 py-2 text-[11px] text-zinc-400 truncate select-text">
                    {appInfo?.cache_dir ?? "%LOCALAPPDATA%\\Cenrust"}
                  </div>
                </div>
              </div>
            </section>
          )}
        </main>
      </div>

      {/* Footer Save Bar */}
      <footer className="border-t border-white/10 bg-black/30 px-5 py-3 flex items-center justify-between gap-3">
        <div className="text-xs min-w-0 truncate">
          {statusMsg ? (
            <span className={statusMsg.kind === "err" ? "text-red-300" : "text-emerald-300"}>
              {statusMsg.text}
            </span>
          ) : (
            <span className="text-zinc-500">Changes apply immediately when saved.</span>
          )}
        </div>
        <button
          type="button"
          disabled={saving}
          onClick={() => void persistSettings(settings)}
          className="px-4 py-1.5 rounded-lg text-xs font-medium bg-orange-500 hover:bg-orange-400 text-white transition-colors shrink-0 cursor-pointer disabled:opacity-50"
        >
          {saving ? "Saving..." : "Save Settings"}
        </button>
      </footer>
    </div>
  );
}
