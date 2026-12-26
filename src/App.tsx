import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

interface AppEntry {
  id: string;
  name: string;
  subtitle: string;
  launch_target: string;
  entry_type: string;
  icon_base64: string | null;
}

const appWindow = getCurrentWindow();
const WINDOW_WIDTH = 680;
const EMPTY_HEIGHT = 64;
const ROW_STRIDE = 52;
const LIST_PADDING = 12;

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

function getActionHint(entry: AppEntry): string {
  if (
    (entry.entry_type === "command" || entry.entry_type === "web") &&
    !entry.launch_target
  ) {
    return "";
  }
  switch (entry.entry_type) {
    case "calculator":
      return "Copy ↵";
    case "command":
      return "Run ↵";
    case "web":
      return "Search ↵";
    case "action":
      return "Reindex ↵";
    default:
      return "Open ↵";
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

  const inputRef = useRef<HTMLInputElement>(null);
  const openedAtRef = useRef<number>(0);
  const searchSeqRef = useRef<number>(0);
  const lastHeightRef = useRef<number>(0);
  const queryRef = useRef<string>("");

  queryRef.current = query;

  const hideWindow = useCallback(async () => {
    try {
      await appWindow.hide();
    } catch (err) {
      console.error("Failed to hide window:", err);
    }
  }, []);

  const resizeForResults = useCallback(async (count: number) => {
    const targetHeight =
      count === 0 ? EMPTY_HEIGHT : EMPTY_HEIGHT + count * ROW_STRIDE + LIST_PADDING;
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

  const activateEntry = useCallback(
    async (entry: AppEntry | undefined) => {
      if (!entry) return;
      try {
        switch (entry.entry_type) {
          case "calculator":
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
          case "action":
            if (entry.launch_target === "reindex") {
              await invoke("reindex_apps");
              await hideWindow();
            }
            return;
          default:
            await invoke("launch_entry", { target: entry.launch_target });
        }
      } catch (err) {
        console.error("Failed to activate entry:", err);
      }
    },
    [hideWindow]
  );

  useEffect(() => {
    void runSearch(query);
  }, [query, runSearch]);

  useEffect(() => {
    void resizeForResults(results.length);
  }, [results.length, resizeForResults]);

  useEffect(() => {
    const focusInput = () => {
      requestAnimationFrame(() => {
        const input = inputRef.current;
        if (!input) return;
        input.focus();
        input.select();
      });
    };

    const unlistenOpened = listen("cenrust://opened", () => {
      openedAtRef.current = Date.now();
      setSelectedIndex(0);
      void runSearch(queryRef.current);
      focusInput();
    });

    const unlistenIcons = listen("cenrust://icons-updated", () => {
      void runSearch(queryRef.current, true);
    });

    const unlistenBlur = appWindow.listen("tauri://blur", () => {
      // Ignore spurious blur fired while Windows hands focus to the popup.
      if (Date.now() - openedAtRef.current < 150) return;
      void hideWindow();
    });

    focusInput();

    return () => {
      void unlistenOpened.then((fn) => fn());
      void unlistenIcons.then((fn) => fn());
      void unlistenBlur.then((fn) => fn());
    };
  }, [hideWindow, runSearch]);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown" || (e.ctrlKey && e.key.toLowerCase() === "n")) {
      e.preventDefault();
      if (results.length > 0) {
        setSelectedIndex((prev) => (prev + 1) % results.length);
      }
      return;
    }

    if (e.key === "ArrowUp" || (e.ctrlKey && e.key.toLowerCase() === "p")) {
      e.preventDefault();
      if (results.length > 0) {
        setSelectedIndex((prev) => (prev - 1 + results.length) % results.length);
      }
      return;
    }

    if (e.key === "Enter") {
      e.preventDefault();
      void activateEntry(results[selectedIndex]);
      return;
    }

    if (e.key === "Escape") {
      e.preventDefault();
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
      <div className="w-full max-w-[680px] mx-auto bg-[#141416]/95 backdrop-blur-xl border border-white/10 rounded-2xl shadow-[0_24px_64px_rgba(0,0,0,0.65)] overflow-hidden">
        <div
          className={`h-14 px-4 flex items-center gap-3 ${
            results.length > 0 ? "border-b border-white/10" : ""
          }`}
        >
          <svg
            className="w-5 h-5 text-zinc-400 shrink-0"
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
            placeholder="Search apps, commands, or math..."
            autoFocus
            spellCheck={false}
            autoComplete="off"
            className="w-full border-0 text-[17px] text-zinc-100 placeholder-zinc-500 outline-none bg-transparent"
          />

          <kbd className="text-[11px] font-medium text-zinc-400 bg-white/5 border border-white/10 rounded-md px-1.5 py-0.5 shrink-0">
            {query.length > 0 ? "ESC" : "Cenrust"}
          </kbd>
        </div>

        {results.length > 0 && (
          <div className="py-1" role="listbox" aria-label="Search results">
            {results.map((entry, index) => {
              const isSelected = index === selectedIndex;
              const hint = getActionHint(entry);
              return (
                <button
                  key={entry.id}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  onMouseEnter={() => setSelectedIndex(index)}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => void activateEntry(entry)}
                  className={`w-[calc(100%-16px)] h-12 px-3 mx-2 my-1 rounded-xl flex items-center justify-between text-left transition-colors cursor-pointer ${
                    isSelected
                      ? "bg-white/10 border border-white/10"
                      : "border border-transparent hover:bg-white/5"
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <EntryIcon entry={entry} />
                    <div className="min-w-0 flex flex-col">
                      <span
                        className={`text-sm font-medium truncate leading-tight ${
                          entry.entry_type === "calculator"
                            ? "text-emerald-300"
                            : "text-zinc-100"
                        }`}
                      >
                        {entry.name}
                      </span>
                      <span className="text-xs text-zinc-500 truncate leading-tight">
                        {entry.subtitle}
                      </span>
                    </div>
                  </div>

                  {isSelected && hint && (
                    <span className="text-[11px] font-medium text-zinc-400 shrink-0 ml-3">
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
