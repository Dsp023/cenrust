import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import type { AppEntry, CenrustSettings, ThemeName } from "./types";

const appWindow = getCurrentWindow();
const WINDOW_WIDTH = 680;
const EMPTY_HEIGHT = 64;
const ROW_STRIDE = 52;
const LIST_PADDING = 12;
const MAX_WINDOW_HEIGHT = 560;

const THEME_STYLES: Record<
  ThemeName,
  {
    shell: string;
    divider: string;
    selectedRow: string;
    hoverRow: string;
    badge: string;
    searchIcon: string;
    accentText: string;
  }
> = {
  obsidian: {
    shell:
      "bg-[#141416]/95 backdrop-blur-xl border border-white/10 shadow-[0_24px_64px_rgba(0,0,0,0.65)]",
    divider: "border-white/10",
    selectedRow: "bg-white/10 border border-white/10",
    hoverRow: "border border-transparent hover:bg-white/5",
    badge: "text-zinc-400 bg-white/5 border border-white/10",
    searchIcon: "text-zinc-400",
    accentText: "text-zinc-100",
  },
  glass: {
    shell:
      "bg-[#111827]/72 backdrop-blur-2xl border border-sky-200/20 shadow-[0_24px_64px_rgba(0,0,0,0.55)]",
    divider: "border-sky-100/15",
    selectedRow: "bg-sky-300/15 border border-sky-200/25",
    hoverRow: "border border-transparent hover:bg-white/8",
    badge: "text-sky-100/80 bg-sky-200/10 border border-sky-200/20",
    searchIcon: "text-sky-200/75",
    accentText: "text-white",
  },
  rust: {
    shell:
      "bg-[#191311]/95 backdrop-blur-xl border border-orange-400/20 shadow-[0_24px_64px_rgba(0,0,0,0.7)]",
    divider: "border-orange-300/15",
    selectedRow: "bg-orange-500/18 border border-orange-400/30",
    hoverRow: "border border-transparent hover:bg-orange-400/8",
    badge: "text-orange-200/85 bg-orange-500/10 border border-orange-400/25",
    searchIcon: "text-orange-300/80",
    accentText: "text-orange-50",
  },
};

const MONOGRAM_GRADIENTS = [
  "from-sky-500/80 to-indigo-600/80",
  "from-emerald-500/80 to-teal-600/80",
  "from-amber-500/80 to-orange-600/80",
  "from-rose-500/80 to-pink-600/80",
  "from-violet-500/80 to-purple-600/80",
  "from-cyan-500/80 to-blue-600/80",
  "from-fuchsia-500/80 to-rose-600/80",
  "from-lime-500/80 to-emerald-600/80",
];

function getMonogramGradient(name: string): string {
  let hash = 0;
  for (let i = 0; i < name.length; i++) {
    hash = (hash * 31 + name.charCodeAt(i)) | 0;
  }
  return MONOGRAM_GRADIENTS[Math.abs(hash) % MONOGRAM_GRADIENTS.length];
}

function getMonogramLetter(name: string): string {
  const trimmed = name.trim();
  return trimmed.length > 0 ? trimmed[0].toUpperCase() : "?";
}

function getActionHint(entry: AppEntry, isConfirming: boolean): string {
  if (isConfirming) return "Confirm ↵";
  if (
    (entry.entry_type === "command" ||
      entry.entry_type === "web" ||
      entry.entry_type === "file" ||
      entry.entry_type === "clipboard") &&
    !entry.launch_target
  ) {
    return "";
  }
  switch (entry.entry_type) {
    case "calculator":
    case "clipboard":
      return "Copy ↵";
    case "command":
      return "Run ↵";
    case "web":
      return "Search ↵";
    case "action":
      return entry.launch_target === "settings" ? "Configure ↵" : "Reindex ↵";
    case "file":
      return "Open ↵ · Reveal ^↵";
    case "system_action":
    case "system_action_confirm":
      return "Run ↵";
    default:
      return "Open ↵";
  }
}

function SystemSvgIcon({ id }: { id: string }) {
  switch (id) {
    case "sys:lock":
      return (
        <div className="w-7 h-7 rounded-md bg-sky-500/20 border border-sky-400/30 text-sky-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <rect x="5" y="11" width="14" height="10" rx="2" />
            <path d="M8 11V7a4 4 0 0 1 8 0v4" strokeLinecap="round" />
          </svg>
        </div>
      );
    case "sys:sleep":
      return (
        <div className="w-7 h-7 rounded-md bg-indigo-500/20 border border-indigo-400/30 text-indigo-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z" strokeLinejoin="round" />
          </svg>
        </div>
      );
    case "sys:restart":
      return (
        <div className="w-7 h-7 rounded-md bg-amber-500/20 border border-amber-400/30 text-amber-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <path d="M3 12a9 9 0 1 0 3-6.7L3 8" strokeLinecap="round" strokeLinejoin="round" />
            <path d="M3 3v5h5" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </div>
      );
    case "sys:shutdown":
      return (
        <div className="w-7 h-7 rounded-md bg-red-500/20 border border-red-400/30 text-red-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <path d="M12 2v10" strokeLinecap="round" />
            <path d="M18.4 6.6a9 9 0 1 1-12.8 0" strokeLinecap="round" />
          </svg>
        </div>
      );
    case "sys:recycle":
      return (
        <div className="w-7 h-7 rounded-md bg-rose-500/20 border border-rose-400/30 text-rose-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <path d="M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </div>
      );
    case "sys:settings":
    case "sys:cenrust-settings":
      return (
        <div
          className={`w-7 h-7 rounded-md flex items-center justify-center shrink-0 ${
            id === "sys:cenrust-settings"
              ? "bg-orange-500/20 border border-orange-400/30 text-orange-300"
              : "bg-zinc-500/25 border border-zinc-400/30 text-zinc-200"
          }`}
        >
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <circle cx="12" cy="12" r="3" />
            <path
              d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"
              strokeLinejoin="round"
            />
          </svg>
        </div>
      );
    case "sys:taskmgr":
      return (
        <div className="w-7 h-7 rounded-md bg-emerald-500/20 border border-emerald-400/30 text-emerald-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <path d="M3 12h4l3-7 4 14 3-7h4" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </div>
      );
    case "sys:control":
      return (
        <div className="w-7 h-7 rounded-md bg-cyan-500/20 border border-cyan-400/30 text-cyan-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6" strokeLinecap="round" />
          </svg>
        </div>
      );
    case "sys:security":
      return (
        <div className="w-7 h-7 rounded-md bg-blue-500/20 border border-blue-400/30 text-blue-300 flex items-center justify-center shrink-0">
          <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
            <path d="M12 2 4 5v6c0 5.25 3.4 9.74 8 11 4.6-1.26 8-5.75 8-11V5l-8-3Z" strokeLinejoin="round" />
            <path d="m9 12 2 2 4-4" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </div>
      );
    default:
      return null;
  }
}

function EntryIcon({ entry }: { entry: AppEntry }) {
  if (entry.icon_base64) {
    return (
      <img
        src={entry.icon_base64}
        alt=""
        draggable={false}
        className="w-7 h-7 rounded-md object-contain shrink-0"
      />
    );
  }

  if (
    entry.entry_type === "system_action" ||
    entry.entry_type === "system_action_confirm" ||
    entry.entry_type === "system_shortcut" ||
    entry.id === "sys:cenrust-settings"
  ) {
    const icon = SystemSvgIcon({ id: entry.id });
    if (icon) return icon;
  }

  if (entry.entry_type === "calculator") {
    return (
      <div
        className="w-7 h-7 rounded-md bg-emerald-500/20 border border-emerald-400/30 text-emerald-300 flex items-center justify-center shrink-0"
        aria-hidden="true"
      >
        <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
          <rect x="4" y="2" width="16" height="20" rx="2" />
          <path d="M8 6h8M8 10h2M14 10h2M8 14h2M14 14h2M8 18h2M14 18h2" strokeLinecap="round" />
        </svg>
      </div>
    );
  }

  if (entry.entry_type === "command") {
    return (
      <div
        className="w-7 h-7 rounded-md bg-amber-500/20 border border-amber-400/30 text-amber-300 flex items-center justify-center shrink-0"
        aria-hidden="true"
      >
        <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
          <path d="m4 17 6-6-6-6M12 19h8" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </div>
    );
  }

  if (entry.entry_type === "web") {
    return (
      <div
        className="w-7 h-7 rounded-md bg-sky-500/20 border border-sky-400/30 text-sky-300 flex items-center justify-center shrink-0"
        aria-hidden="true"
      >
        <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
          <circle cx="12" cy="12" r="9" />
          <path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" />
        </svg>
      </div>
    );
  }

  if (entry.entry_type === "action") {
    return (
      <div
        className="w-7 h-7 rounded-md bg-violet-500/20 border border-violet-400/30 text-violet-300 flex items-center justify-center shrink-0"
        aria-hidden="true"
      >
        <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
          <path d="M21 12a9 9 0 1 1-2.64-6.36L21 8" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M21 3v5h-5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </div>
    );
  }

  if (entry.entry_type === "file") {
    return (
      <div
        className="w-7 h-7 rounded-md bg-teal-500/20 border border-teal-400/30 text-teal-300 flex items-center justify-center shrink-0"
        aria-hidden="true"
      >
        <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z" strokeLinejoin="round" />
          <path d="M14 2v6h6" strokeLinejoin="round" />
        </svg>
      </div>
    );
  }

  if (entry.entry_type === "clipboard") {
    return (
      <div
        className="w-7 h-7 rounded-md bg-fuchsia-500/20 border border-fuchsia-400/30 text-fuchsia-300 flex items-center justify-center shrink-0"
        aria-hidden="true"
      >
        <svg className="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2}>
          <rect x="8" y="2" width="8" height="4" rx="1" />
          <path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" />
        </svg>
      </div>
    );
  }

  return (
    <div
      className={`w-7 h-7 rounded-md bg-gradient-to-br ${getMonogramGradient(
        entry.name
      )} flex items-center justify-center text-xs font-semibold text-white shrink-0 border border-white/15`}
      aria-hidden="true"
    >
      {getMonogramLetter(entry.name)}
    </div>
  );
}

function App() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<AppEntry[]>([]);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [confirmActionId, setConfirmActionId] = useState<string | null>(null);
  const [theme, setTheme] = useState<ThemeName>("obsidian");

  const inputRef = useRef<HTMLInputElement>(null);
  const rowRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const openedAtRef = useRef<number>(0);
  const searchSeqRef = useRef<number>(0);
  const lastHeightRef = useRef<number>(0);
  const queryRef = useRef<string>("");
  const hideOnBlurRef = useRef<boolean>(true);

  queryRef.current = query;

  const palette = THEME_STYLES[theme] ?? THEME_STYLES.obsidian;

  const hideWindow = useCallback(async () => {
    setConfirmActionId(null);
    try {
      await appWindow.hide();
    } catch (err) {
      console.error("Failed to hide window:", err);
    }
  }, []);

  const resizeForResults = useCallback(async (count: number) => {
    const rawHeight =
      count === 0 ? EMPTY_HEIGHT : EMPTY_HEIGHT + count * ROW_STRIDE + LIST_PADDING;
    const targetHeight = Math.min(rawHeight, MAX_WINDOW_HEIGHT);
    if (lastHeightRef.current === targetHeight) return;
    lastHeightRef.current = targetHeight;
    try {
      await appWindow.setSize(new LogicalSize(WINDOW_WIDTH, targetHeight));
    } catch (err) {
      console.error("Failed to resize window:", err);
    }
  }, []);

  const runSearch = useCallback(async (nextQuery: string, preserveSelection = false) => {
    const seq = ++searchSeqRef.current;
    try {
      const entries = await invoke<AppEntry[]>("search_apps", { query: nextQuery });
      if (seq !== searchSeqRef.current) return;
      setResults(entries);
      if (preserveSelection) {
        setSelectedIndex((prev) =>
          entries.length === 0 ? 0 : Math.min(prev, entries.length - 1)
        );
      } else {
        setSelectedIndex(0);
      }
    } catch (err) {
      console.error("Failed to search apps:", err);
      if (seq !== searchSeqRef.current) return;
      setResults([]);
      setSelectedIndex(0);
    }
  }, []);

  const applySettingsSnapshot = useCallback(
    (cfg: CenrustSettings) => {
      hideOnBlurRef.current = cfg.hide_on_blur;
      setTheme(cfg.theme === "glass" || cfg.theme === "rust" ? cfg.theme : "obsidian");
      void runSearch(queryRef.current, true);
    },
    [runSearch]
  );

  const activateEntry = useCallback(
    async (entry: AppEntry | undefined, ctrlPressed = false) => {
      if (!entry) return;
      try {
        switch (entry.entry_type) {
          case "calculator":
          case "clipboard":
            if (!entry.launch_target) return;
            await invoke("copy_to_clipboard", { text: entry.launch_target });
            return;
          case "command":
            if (!entry.launch_target) return;
            await invoke("run_shell_command", { command: entry.launch_target });
            return;
          case "web":
            if (!entry.launch_target) return;
            await invoke("launch_entry", { target: entry.launch_target });
            return;
          case "file":
            if (!entry.launch_target) return;
            if (ctrlPressed) {
              await invoke("reveal_in_explorer", { path: entry.launch_target });
            } else {
              await invoke("launch_entry", { target: entry.launch_target });
            }
            return;
          case "system_action":
            await invoke("run_system_action", { action: entry.launch_target });
            return;
          case "system_action_confirm":
            if (confirmActionId !== entry.id) {
              setConfirmActionId(entry.id);
              return;
            }
            setConfirmActionId(null);
            await invoke("run_system_action", { action: entry.launch_target });
            return;
          case "action":
            if (entry.launch_target === "reindex") {
              await invoke("reindex_apps");
              await hideWindow();
            } else if (entry.launch_target === "settings") {
              await invoke("open_settings_window");
            }
            return;
          default:
            await invoke("launch_entry", { target: entry.launch_target });
        }
      } catch (err) {
        console.error("Failed to activate entry:", err);
      }
    },
    [confirmActionId, hideWindow]
  );

  useEffect(() => {
    setConfirmActionId(null);
    void runSearch(query);
  }, [query, runSearch]);

  useEffect(() => {
    void resizeForResults(results.length);
  }, [results.length, resizeForResults]);

  useEffect(() => {
    rowRefs.current[selectedIndex]?.scrollIntoView({ block: "nearest" });
  }, [selectedIndex]);

  useEffect(() => {
    const focusInput = (selectAll = true) => {
      requestAnimationFrame(() => {
        const input = inputRef.current;
        if (!input) return;
        input.focus();
        if (selectAll) {
          input.select();
        } else {
          const len = input.value.length;
          input.setSelectionRange(len, len);
        }
      });
    };

    void invoke<CenrustSettings>("get_settings")
      .then(applySettingsSnapshot)
      .catch((err) => console.error("Failed to load settings:", err));

    const unlistenOpened = listen("cenrust://opened", () => {
      openedAtRef.current = Date.now();
      setConfirmActionId(null);
      setSelectedIndex(0);
      void runSearch(queryRef.current);
      focusInput(true);
    });

    const unlistenClipboard = listen("cenrust://open-clipboard", () => {
      openedAtRef.current = Date.now();
      setConfirmActionId(null);
      setSelectedIndex(0);
      setQuery("cb ");
      void runSearch("cb ");
      focusInput(false);
    });

    const unlistenIcons = listen("cenrust://icons-updated", () => {
      void runSearch(queryRef.current, true);
    });

    const unlistenSettings = listen<CenrustSettings>("cenrust://settings-changed", (event) => {
      applySettingsSnapshot(event.payload);
    });

    const unlistenBlur = appWindow.listen("tauri://blur", () => {
      if (!hideOnBlurRef.current) return;
      if (Date.now() - openedAtRef.current < 150) return;
      void hideWindow();
    });

    focusInput(true);

    return () => {
      void unlistenOpened.then((fn) => fn());
      void unlistenClipboard.then((fn) => fn());
      void unlistenIcons.then((fn) => fn());
      void unlistenSettings.then((fn) => fn());
      void unlistenBlur.then((fn) => fn());
    };
  }, [applySettingsSnapshot, hideWindow, runSearch]);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown" || (e.ctrlKey && e.key.toLowerCase() === "n")) {
      e.preventDefault();
      setConfirmActionId(null);
      if (results.length > 0) {
        setSelectedIndex((prev) => (prev + 1) % results.length);
      }
      return;
    }

    if (e.key === "ArrowUp" || (e.ctrlKey && e.key.toLowerCase() === "p")) {
      e.preventDefault();
      setConfirmActionId(null);
      if (results.length > 0) {
        setSelectedIndex((prev) => (prev - 1 + results.length) % results.length);
      }
      return;
    }

    if (e.key === "Enter") {
      e.preventDefault();
      void activateEntry(results[selectedIndex], e.ctrlKey);
      return;
    }

    if (e.key === "Escape") {
      e.preventDefault();
      if (confirmActionId) {
        setConfirmActionId(null);
        return;
      }
      if (query.length > 0) {
        setQuery("");
        setSelectedIndex(0);
      } else {
        void hideWindow();
      }
    }
  };

  return (
    <main className="w-screen h-screen bg-transparent overflow-hidden">
      <div
        className={`w-full max-w-[680px] mx-auto rounded-2xl overflow-hidden ${palette.shell}`}
      >
        <div
          className={`h-14 px-4 flex items-center gap-3 ${
            results.length > 0 ? `border-b ${palette.divider}` : ""
          }`}
        >
          <svg
            className={`w-5 h-5 shrink-0 ${palette.searchIcon}`}
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
          >
            <circle cx="11" cy="11" r="8" />
            <path d="m21 21-4.3-4.3" />
          </svg>

          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder="Search apps, files, commands, or math..."
            autoFocus
            spellCheck={false}
            autoComplete="off"
            className={`w-full border-0 text-[17px] placeholder-zinc-500 outline-none bg-transparent ${palette.accentText}`}
          />

          <kbd className={`text-[11px] font-medium rounded-md px-1.5 py-0.5 shrink-0 ${palette.badge}`}>
            {query.length > 0 ? "ESC" : "Cenrust"}
          </kbd>
        </div>

        {results.length > 0 && (
          <div
            className="py-1 max-h-[496px] overflow-y-auto"
            role="listbox"
            aria-label="Search results"
          >
            {results.map((entry, index) => {
              const isSelected = index === selectedIndex;
              const isConfirming = confirmActionId === entry.id;
              const hint = getActionHint(entry, isConfirming);

              const rowStyle = isConfirming
                ? "bg-red-500/20 border border-red-400/40"
                : isSelected
                ? palette.selectedRow
                : palette.hoverRow;

              const titleText = isConfirming ? `Confirm ${entry.name}?` : entry.name;
              const subtitleText = isConfirming
                ? "Press Enter again to execute immediately · Esc to cancel"
                : entry.subtitle;

              return (
                <button
                  key={entry.id}
                  ref={(el) => {
                    rowRefs.current[index] = el;
                  }}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  onMouseEnter={() => {
                    if (index !== selectedIndex) {
                      setConfirmActionId(null);
                      setSelectedIndex(index);
                    }
                  }}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={(e) => void activateEntry(entry, e.ctrlKey)}
                  className={`w-[calc(100%-16px)] h-12 px-3 mx-2 my-1 rounded-xl flex items-center justify-between text-left transition-colors cursor-pointer ${rowStyle}`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <EntryIcon entry={entry} />
                    <div className="min-w-0 flex flex-col">
                      <span
                        className={`text-sm font-medium truncate leading-tight ${
                          isConfirming
                            ? "text-red-200"
                            : entry.entry_type === "calculator"
                            ? "text-emerald-300"
                            : palette.accentText
                        }`}
                      >
                        {titleText}
                      </span>
                      <span
                        className={`text-xs truncate leading-tight ${
                          isConfirming ? "text-red-300/80" : "text-zinc-500"
                        }`}
                      >
                        {subtitleText}
                      </span>
                    </div>
                  </div>

                  {isSelected && hint && (
                    <span
                      className={`text-[11px] font-medium shrink-0 ml-3 ${
                        isConfirming ? "text-red-200" : "text-zinc-400"
                      }`}
                    >
                      {hint}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        )}
      </div>
    </main>
  );
}

export default App;
