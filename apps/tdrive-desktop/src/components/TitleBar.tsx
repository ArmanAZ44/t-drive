import React, { useEffect, useState } from "react";
import { Minus, Square, Copy, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";

interface TitleBarProps {
  subtitle?: string;
}

const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Custom Windows 11 Fluent 2 merged title bar.
 *
 * Keeps `dir="ltr"` and exact `46×40` logical px caption buttons pinned to the
 * physical right edge so the native Win32 `TDriveSnapMaxOverlay` child HWND
 * lines up pixel-for-pixel over the Maximize button to enable Snap Layouts.
 */
export const TitleBar: React.FC<TitleBarProps> = ({ subtitle }) => {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    const win = getCurrentWindow();
    void win.isMaximized().then(setMaximized).catch(() => {});
    const unlistenPromise = win.onResized(async () => {
      try {
        setMaximized(await win.isMaximized());
      } catch {
        // ignore
      }
    });
    return () => {
      void unlistenPromise.then((u) => u()).catch(() => {});
    };
  }, []);

  const handleMin = () => {
    if (isTauri()) void getCurrentWindow().minimize();
  };
  const handleMax = () => {
    if (isTauri()) void getCurrentWindow().toggleMaximize();
  };
  const handleClose = () => {
    if (isTauri()) void getCurrentWindow().close();
  };

  return (
    <header className="titlebar" dir="ltr" data-tauri-drag-region>
      <div className="titlebar-brand" data-tauri-drag-region>
        <img src="/tdrive-icon.svg" alt="" width={18} height={18} draggable={false} />
        <span className="titlebar-title" data-tauri-drag-region>
          T-Drive
        </span>
        {subtitle && (
          <span className="titlebar-subtitle" data-tauri-drag-region>
            · {subtitle}
          </span>
        )}
      </div>

      <div className="titlebar-controls">
        <button
          type="button"
          className="tb-btn"
          onClick={handleMin}
          aria-label="Minimize window"
          tabIndex={-1}
        >
          <Minus size={13} strokeWidth={1.6} />
        </button>
        <button
          type="button"
          className="tb-btn"
          onClick={handleMax}
          aria-label={maximized ? "Restore window" : "Maximize window"}
          tabIndex={-1}
        >
          {maximized ? <Copy size={11} strokeWidth={1.7} /> : <Square size={11} strokeWidth={1.7} />}
        </button>
        <button
          type="button"
          className="tb-btn tb-close"
          onClick={handleClose}
          aria-label="Close window"
          tabIndex={-1}
        >
          <X size={14} strokeWidth={1.6} />
        </button>
      </div>
    </header>
  );
};
