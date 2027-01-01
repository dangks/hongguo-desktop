import type { ButtonHTMLAttributes, ReactNode } from "react";
import clsx from "clsx";
import {
  Copy,
  Minus,
  Pin,
  PinOff,
  PictureInPicture2,
  Play,
  Square,
  X,
} from "lucide-react";
import { useWindowStore } from "../stores/windowStore";

interface TitleButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  label: string;
  active?: boolean;
  danger?: boolean;
  children: ReactNode;
}

function TitleButton({
  label,
  active = false,
  danger = false,
  className,
  children,
  ...rest
}: TitleButtonProps) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      className={clsx(
        "flex h-8 w-8 items-center justify-center rounded-md text-hg-muted transition-colors",
        danger
          ? "hover:bg-red-500 hover:text-white"
          : "hover:bg-white/10 hover:text-hg-text",
        active &&
          "bg-hg-accent/15 text-hg-accent hover:bg-hg-accent/20 hover:text-hg-accent",
        className,
      )}
      {...rest}
    >
      {children}
    </button>
  );
}

export default function TitleBar() {
  const alwaysOnTop = useWindowStore((state) => state.alwaysOnTop);
  const maximized = useWindowStore((state) => state.maximized);
  const togglePin = useWindowStore((state) => state.togglePin);
  const toggleMaximize = useWindowStore((state) => state.toggleMaximize);
  const minimize = useWindowStore((state) => state.minimize);
  const close = useWindowStore((state) => state.close);
  const setMini = useWindowStore((state) => state.setMini);

  return (
    <header className="flex h-10 shrink-0 items-center border-b border-hg-border bg-hg-panel/95 pl-3">
      <div className="flex items-center gap-2 pr-3">
        <div className="flex h-6 w-6 items-center justify-center rounded-lg bg-gradient-to-br from-hg-accent to-[#c2185b] text-white shadow-sm">
          <Play size={12} fill="currentColor" />
        </div>
        <span className="text-[13px] font-semibold tracking-wide">红果短剧</span>
        <span className="rounded bg-white/5 px-1.5 py-0.5 text-[10px] text-hg-muted">
          电脑端
        </span>
      </div>

      <div
        data-tauri-drag-region
        className="h-full flex-1"
        onDoubleClick={() => void toggleMaximize()}
      />

      <div className="flex items-center gap-0.5 pr-1.5">
        <TitleButton
          label={alwaysOnTop ? "取消置顶" : "窗口置顶"}
          active={alwaysOnTop}
          onClick={() => void togglePin()}
        >
          {alwaysOnTop ? <PinOff size={15} /> : <Pin size={15} />}
        </TitleButton>
        <TitleButton label="迷你小窗" onClick={() => void setMini(true)}>
          <PictureInPicture2 size={15} />
        </TitleButton>
        <div className="mx-1 h-5 w-px bg-hg-border" />
        <TitleButton label="最小化" onClick={() => void minimize()}>
          <Minus size={16} />
        </TitleButton>
        <TitleButton
          label={maximized ? "还原" : "最大化"}
          onClick={() => void toggleMaximize()}
        >
          {maximized ? <Copy size={14} /> : <Square size={13} />}
        </TitleButton>
        <TitleButton label="关闭到托盘" danger onClick={() => void close()}>
          <X size={16} />
        </TitleButton>
      </div>
    </header>
  );
}
