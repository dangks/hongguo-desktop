import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  Bookmark,
  BookmarkCheck,
  Heart,
  HeartOff,
  Play,
  type LucideIcon,
} from "lucide-react";
import clsx from "clsx";
import { confirmAction } from "./ConfirmDialog";
import { libraryApi, type SeriesItem } from "../lib/api";
import {
  FAVORITES_CHANGED_EVENT,
  LIBRARY_CHANGED_EVENT,
  WATCH_LATER_CHANGED_EVENT,
} from "../lib/events";

interface SeriesContextMenuProps {
  item: SeriesItem;
  x: number;
  y: number;
  onClose: () => void;
  onOpen?: () => void;
}

interface MenuActionProps {
  icon: LucideIcon;
  label: string;
  onClick: () => void;
  disabled?: boolean;
  danger?: boolean;
}

function MenuAction({
  icon: Icon,
  label,
  onClick,
  disabled = false,
  danger = false,
}: MenuActionProps) {
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      onClick={onClick}
      className={clsx(
        "flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-xs transition-colors disabled:cursor-default disabled:opacity-50",
        danger
          ? "text-red-300 hover:bg-red-500/15"
          : "text-hg-text hover:bg-white/5 hover:text-hg-accent",
      )}
    >
      <Icon size={13} />
      {label}
    </button>
  );
}

export default function SeriesContextMenu({
  item,
  x,
  y,
  onClose,
  onOpen,
}: SeriesContextMenuProps) {
  const [favorite, setFavorite] = useState<boolean | null>(null);
  const [watchLater, setWatchLater] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let cancelled = false;
    void Promise.all([libraryApi.favorites(), libraryApi.watchLater()])
      .then(([favorites, later]) => {
        if (cancelled) return;
        setFavorite(
          (favorites ?? []).some((row) => row.series_id === item.series_id),
        );
        setWatchLater(
          (later ?? []).some((row) => row.series_id === item.series_id),
        );
      })
      .catch(() => {
        if (!cancelled) setMessage("读取收藏状态失败");
      });
    return () => {
      cancelled = true;
    };
  }, [item.series_id]);

  useEffect(() => {
    const handlePointer = (event: MouseEvent) => {
      if (menuRef.current?.contains(event.target as Node)) return;
      onClose();
    };
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("mousedown", handlePointer);
    window.addEventListener("keydown", handleKey);
    return () => {
      window.removeEventListener("mousedown", handlePointer);
      window.removeEventListener("keydown", handleKey);
    };
  }, [onClose]);

  const toggleFavorite = async () => {
    if (favorite === null || busy) return;
    if (favorite) {
      const confirmed = await confirmAction({
        title: "取消收藏",
        description: `确定取消收藏《${item.title}》吗？`,
        confirmText: "取消收藏",
      });
      if (!confirmed) return;
    }
    setBusy(true);
    setMessage("");
    try {
      if (favorite) {
        await libraryApi.removeFavorite(item.series_id);
        setFavorite(false);
        setMessage("已取消收藏");
      } else {
        await libraryApi.saveFavorite({
          series_id: item.series_id,
          title: item.title,
          cover: item.cover,
          meta_json: JSON.stringify(item),
        });
        setFavorite(true);
        setMessage("已加入收藏");
      }
      window.dispatchEvent(new Event(FAVORITES_CHANGED_EVENT));
      window.dispatchEvent(new Event(LIBRARY_CHANGED_EVENT));
    } catch (reason) {
      setMessage(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const toggleWatchLater = async () => {
    if (watchLater === null || busy) return;
    if (watchLater) {
      const confirmed = await confirmAction({
        title: "移出稍后再看",
        description: `确定将《${item.title}》移出稍后再看吗？`,
        confirmText: "移出",
      });
      if (!confirmed) return;
    }
    setBusy(true);
    setMessage("");
    try {
      if (watchLater) {
        await libraryApi.removeWatchLater(item.series_id);
        setWatchLater(false);
        setMessage("已移出稍后再看");
      } else {
        await libraryApi.saveWatchLater({
          series_id: item.series_id,
          title: item.title,
          cover: item.cover,
          meta_json: JSON.stringify(item),
        });
        setWatchLater(true);
        setMessage("已加入稍后再看");
      }
      window.dispatchEvent(new Event(WATCH_LATER_CHANGED_EVENT));
    } catch (reason) {
      setMessage(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const left = Math.max(8, Math.min(x, window.innerWidth - 204));
  const top = Math.max(8, Math.min(y, window.innerHeight - 188));

  return createPortal(
    <div
      ref={menuRef}
      role="menu"
      aria-label={`${item.title} 快捷操作`}
      style={{ left, top }}
      className="fixed z-[80] w-48 rounded-xl border border-hg-border bg-hg-panel p-1.5 shadow-2xl shadow-black/50"
      onContextMenu={(event) => event.preventDefault()}
    >
      {onOpen && (
        <>
          <MenuAction icon={Play} label="打开详情" onClick={onOpen} />
          <div className="my-1 h-px bg-hg-border" />
        </>
      )}
      <MenuAction
        icon={favorite ? HeartOff : Heart}
        label={
          favorite === null
            ? "收藏状态读取中…"
            : favorite
              ? "取消收藏"
              : "加入收藏"
        }
        onClick={() => void toggleFavorite()}
        disabled={favorite === null || busy}
        danger={favorite === true}
      />
      <MenuAction
        icon={watchLater ? BookmarkCheck : Bookmark}
        label={
          watchLater === null
            ? "稍后再看状态读取中…"
            : watchLater
              ? "移出稍后再看"
              : "加入稍后再看"
        }
        onClick={() => void toggleWatchLater()}
        disabled={watchLater === null || busy}
        danger={watchLater === true}
      />
      {message && (
        <p className="mt-1 border-t border-hg-border px-2.5 pt-1.5 text-[11px] leading-4 text-hg-muted">
          {message}
        </p>
      )}
    </div>,
    document.body,
  );
}
