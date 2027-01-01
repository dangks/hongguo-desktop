import { Maximize2, Play, X } from "lucide-react";
import { useWindowStore } from "../stores/windowStore";

export default function MiniTitleBar() {
  const setMini = useWindowStore((state) => state.setMini);
  const hide = useWindowStore((state) => state.hide);

  return (
    <header className="flex h-9 shrink-0 items-center border-b border-hg-border bg-hg-panel/95 pl-2.5">
      <div
        data-tauri-drag-region
        className="flex h-full flex-1 items-center gap-2"
      >
        <div className="flex h-5 w-5 items-center justify-center rounded-md bg-gradient-to-br from-hg-accent to-[#c2185b] text-white">
          <Play size={10} fill="currentColor" />
        </div>
        <span className="text-xs font-medium text-hg-text">迷你小窗</span>
        <span className="rounded bg-hg-accent/15 px-1.5 py-0.5 text-[10px] text-hg-accent">
          已置顶
        </span>
      </div>
      <button
        type="button"
        title="返回主界面"
        aria-label="返回主界面"
        onClick={() => void setMini(false)}
        className="flex h-8 w-8 items-center justify-center rounded-md text-hg-muted transition-colors hover:bg-white/10 hover:text-hg-text"
      >
        <Maximize2 size={14} />
      </button>
      <button
        type="button"
        title="隐藏到托盘"
        aria-label="隐藏到托盘"
        onClick={() => void hide()}
        className="mr-1 flex h-8 w-8 items-center justify-center rounded-md text-hg-muted transition-colors hover:bg-red-500 hover:text-white"
      >
        <X size={15} />
      </button>
    </header>
  );
}
