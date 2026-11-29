"use client";

import { useCallback } from "react";

async function withCurrentWindow(action: "minimize" | "close") {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
    return;
  }
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const win = getCurrentWindow();
  if (action === "minimize") {
    await win.minimize();
  } else {
    await win.close();
  }
}

/**
 * Invisible drag strip + whisper-quiet hover controls for the borderless Tauri v2 window.
 */
export function WindowChrome() {
  const handleMinimize = useCallback(() => {
    void withCurrentWindow("minimize");
  }, []);

  const handleClose = useCallback(() => {
    void withCurrentWindow("close");
  }, []);

  return (
    <div
      data-tauri-drag-region
      className="group fixed inset-x-0 top-0 z-30 flex h-10 items-center justify-end px-4"
    >
      <div className="flex items-center gap-2 opacity-20 transition-opacity duration-300 group-hover:opacity-100">
        <button
          type="button"
          onClick={handleMinimize}
          aria-label="Minimize window"
          className="h-2.5 w-2.5 rounded-full bg-slate-500/70 transition hover:bg-amber-400"
        />
        <button
          type="button"
          onClick={handleClose}
          aria-label="Close window"
          className="h-2.5 w-2.5 rounded-full bg-slate-500/70 transition hover:bg-rose-400"
        />
      </div>
    </div>
  );
}
