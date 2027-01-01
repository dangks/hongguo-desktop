import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
} from "react";
import { createPortal } from "react-dom";
import { useNavigate } from "react-router-dom";
import {
  ArrowDown,
  ArrowUp,
  Check,
  Clock3,
  Eye,
  FolderInput,
  FolderPlus,
  Grid2x2,
  Grid3x3,
  LayoutGrid,
  List,
  Loader2,
  MoreHorizontal,
  Pencil,
  Play,
  PlayCircle,
  Star,
  Trash2,
  X,
} from "lucide-react";
import clsx from "clsx";
import { confirmAction } from "../components/ConfirmDialog";
import {
  libraryApi,
  type FavoriteFolder,
  type FavoriteItem,
  type FavoriteSort,
} from "../lib/api";
import { LIBRARY_CHANGED_EVENT } from "../lib/events";
import {
  episodeProgressText,
  favoriteToSeries,
  type EpisodeProgress,
} from "../lib/series";
import { useWatchProgress } from "../lib/useWatchProgress";

type ViewMode = "small" | "large" | "xlarge" | "list";
type SortField = "time" | "title";

const VIEW_MODES: { value: ViewMode; label: string; icon: typeof LayoutGrid }[] = [
  { value: "small", label: "小图标", icon: Grid2x2 },
  { value: "large", label: "大图标", icon: Grid3x3 },
  { value: "xlarge", label: "超大图标", icon: LayoutGrid },
  { value: "list", label: "列表", icon: List },
];

const VIEW_STORAGE_KEY = "hongguo.library.viewMode";

const GRID_CLASS: Record<Exclude<ViewMode, "list">, string> = {
  small: "grid-cols-4 gap-2.5 sm:grid-cols-6 lg:grid-cols-8 xl:grid-cols-10 2xl:grid-cols-12",
  large: "grid-cols-3 gap-3 sm:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 2xl:grid-cols-7",
  xlarge: "grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5",
};

function readViewMode(): ViewMode {
  try {
    const saved = window.localStorage.getItem(VIEW_STORAGE_KEY);
    if (
      saved === "small" ||
      saved === "large" ||
      saved === "xlarge" ||
      saved === "list"
    ) {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return "xlarge";
}

function padNumber(value: number): string {
  return String(value).padStart(2, "0");
}

function formatFavoriteTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "";
  const date = new Date(seconds * 1000);
  if (Number.isNaN(date.getTime())) return "";
  return `${date.getFullYear()}-${padNumber(date.getMonth() + 1)}-${padNumber(
    date.getDate(),
  )} ${padNumber(date.getHours())}:${padNumber(date.getMinutes())}`;
}

function formatPlayCount(count: number): string {
  if (!Number.isFinite(count) || count <= 0) return "";
  if (count >= 100_000_000) {
    return `${(count / 100_000_000).toFixed(1).replace(/\.0$/, "")} 亿`;
  }
  if (count >= 10_000) {
    return `${(count / 10_000).toFixed(1).replace(/\.0$/, "")} 万`;
  }
  return String(count);
}

function errorText(reason: unknown) {
  return reason instanceof Error ? reason.message : String(reason);
}

interface LibraryContextMenuProps {
  x: number;
  y: number;
  ids: string[];
  items: FavoriteItem[];
  folders: FavoriteFolder[];
  onOpen: (seriesId: string) => void;
  onMove: (ids: string[], folderId: number) => void;
  onRemove: (ids: string[]) => void;
  onClose: () => void;
}

function LibraryContextMenu({
  x,
  y,
  ids,
  items,
  folders,
  onOpen,
  onMove,
  onRemove,
  onClose,
}: LibraryContextMenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);
  const single = ids.length === 1;
  const current = single
    ? items.find((item) => item.series_id === ids[0])
    : undefined;

  useEffect(() => {
    const handlePointer = (event: globalThis.MouseEvent) => {
      if (menuRef.current?.contains(event.target as Node)) return;
      onClose();
    };
    const handleKey = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("mousedown", handlePointer);
    window.addEventListener("keydown", handleKey);
    return () => {
      window.removeEventListener("mousedown", handlePointer);
      window.removeEventListener("keydown", handleKey);
    };
  }, [onClose]);

  useEffect(() => {
    const close = () => onClose();
    window.addEventListener("scroll", close, true);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("resize", close);
    };
  }, [onClose]);

  const left = Math.max(8, Math.min(x, window.innerWidth - 236));
  const top = Math.max(8, Math.min(y, window.innerHeight - 308));

  return createPortal(
    <div
      ref={menuRef}
      role="menu"
      style={{ left, top }}
      className="fixed z-[80] w-56 rounded-xl border border-hg-border bg-hg-panel p-1.5 shadow-2xl shadow-black/50"
      onContextMenu={(event) => event.preventDefault()}
    >
      {single && (
        <>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              onOpen(ids[0]);
              onClose();
            }}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-xs text-hg-text transition-colors hover:bg-white/5 hover:text-hg-accent"
          >
            <PlayCircle size={13} />
            打开详情
          </button>
          <div className="my-1 h-px bg-hg-border" />
        </>
      )}
      <div className="flex items-center gap-1.5 px-2.5 pb-1 pt-0.5 text-[11px] text-hg-muted">
        <FolderInput size={12} />
        {single ? "移动到收藏夹" : `移动 ${ids.length} 部到收藏夹`}
      </div>
      <div className="max-h-48 overflow-y-auto">
        {folders.map((folder) => {
          const disabled = single && current?.folder_id === folder.id;
          return (
            <button
              key={folder.id}
              type="button"
              role="menuitem"
              disabled={disabled}
              onClick={() => {
                onMove(ids, folder.id);
                onClose();
              }}
              className="flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left text-xs text-hg-text transition-colors hover:bg-white/5 hover:text-hg-accent disabled:cursor-default disabled:text-hg-muted disabled:opacity-70"
            >
              <span className="truncate">{folder.name}</span>
              {disabled && <Check size={12} className="shrink-0 text-hg-accent" />}
            </button>
          );
        })}
      </div>
      <div className="my-1 h-px bg-hg-border" />
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onRemove(ids);
          onClose();
        }}
        className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-xs text-red-300 transition-colors hover:bg-red-500/15"
      >
        <Trash2 size={13} />
        {single ? "取消收藏" : `取消收藏 ${ids.length} 部`}
      </button>
    </div>,
    document.body,
  );
}

interface LibraryItemCardProps {
  item: FavoriteItem;
  index: number;
  compact: boolean;
  selected: boolean;
  removing: boolean;
  progress: EpisodeProgress | undefined;
  onClick: (
    event: MouseEvent<HTMLDivElement> | KeyboardEvent<HTMLDivElement>,
    seriesId: string,
    index: number,
  ) => void;
  onOpen: (seriesId: string) => void;
  onContextMenu: (
    event: MouseEvent<HTMLDivElement>,
    item: FavoriteItem,
    index: number,
  ) => void;
  onRemove: (item: FavoriteItem) => void;
}

function LibraryItemCard({
  item,
  index,
  compact,
  selected,
  removing,
  progress,
  onClick,
  onOpen,
  onContextMenu,
  onRemove,
}: LibraryItemCardProps) {
  const series = favoriteToSeries(item);
  return (
    <div
      role="button"
      tabIndex={0}
      onClick={(event) => onClick(event, item.series_id, index)}
      onDoubleClick={() => onOpen(item.series_id)}
      onContextMenu={(event) => onContextMenu(event, item, index)}
      onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onClick(event, item.series_id, index);
        }
      }}
      title="单击选中，双击打开；右键可移动或取消收藏"
      className={clsx(
        "group relative flex cursor-pointer flex-col overflow-hidden border bg-hg-panel/70 outline-none transition-colors",
        compact ? "rounded-lg" : "rounded-xl",
        selected
          ? "border-hg-accent bg-hg-accent/10 ring-1 ring-hg-accent/60"
          : "border-hg-border hover:border-hg-accent/50",
      )}
    >
      <div className="relative aspect-[3/4] w-full overflow-hidden bg-hg-panel-2">
        {series.cover ? (
          <img
            src={series.cover}
            alt={series.title}
            loading="lazy"
            className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
          />
        ) : (
          <div className="flex h-full w-full items-center justify-center text-hg-muted">
            <Play size={compact ? 18 : 26} className="opacity-40" />
          </div>
        )}
        {selected && (
          <span className="absolute left-1.5 top-1.5 flex h-5 w-5 items-center justify-center rounded-full bg-hg-accent text-white shadow-md">
            <Check size={12} />
          </span>
        )}
        {progress && (
          <>
            <span
              className={clsx(
                "absolute bottom-2 left-1.5 rounded bg-black/75 font-medium text-emerald-300",
                compact ? "px-1 py-0.5 text-[9px]" : "px-1.5 py-0.5 text-[10px]",
              )}
            >
              {episodeProgressText(progress, series.episode_cnt)}
            </span>
            {progress.positionRatio > 0 && (
              <span
                className="absolute bottom-0 left-0 h-1 bg-emerald-400"
                style={{
                  width: `${Math.round(progress.positionRatio * 100)}%`,
                }}
              />
            )}
          </>
        )}
        {series.episode_cnt > 0 && (
          <span
            className={clsx(
              "absolute bottom-1.5 right-1.5 rounded bg-black/70 text-white/90",
              compact ? "px-1 py-0.5 text-[9px]" : "px-1.5 py-0.5 text-[10px]",
            )}
          >
            全 {series.episode_cnt} 集
          </span>
        )}
      </div>
      <div className={compact ? "p-1.5" : "p-2.5"}>
        <p
          className={clsx(
            "font-medium text-hg-text",
            compact
              ? "truncate text-xs leading-4"
              : "line-clamp-2 text-sm leading-5",
          )}
        >
          {series.title}
        </p>
        {!compact && series.category.length > 0 && (
          <p className="mt-1 truncate text-[11px] text-hg-muted">
            {series.category.slice(0, 3).join(" · ")}
          </p>
        )}
      </div>
      <button
        type="button"
        disabled={removing}
        onClick={(event) => {
          event.stopPropagation();
          onRemove(item);
        }}
        onDoubleClick={(event) => event.stopPropagation()}
        title="取消收藏"
        aria-label={`取消收藏 ${series.title}`}
        className={clsx(
          "absolute flex items-center justify-center rounded-full bg-black/65 text-white/85 transition-colors hover:bg-red-500 hover:text-white disabled:opacity-50",
          compact ? "right-1 top-1 h-6 w-6" : "right-1.5 top-1.5 h-7 w-7",
        )}
      >
        {removing ? (
          <Loader2 size={compact ? 12 : 14} className="animate-spin" />
        ) : (
          <Trash2 size={compact ? 12 : 14} />
        )}
      </button>
    </div>
  );
}

export default function LibraryPage() {
  const navigate = useNavigate();
  const watchProgress = useWatchProgress();
  const [folders, setFolders] = useState<FavoriteFolder[]>([]);
  const [items, setItems] = useState<FavoriteItem[]>([]);
  const [activeFolderId, setActiveFolderId] = useState<number | null>(null);
  const [sortField, setSortField] = useState<SortField>("time");
  const [sortDesc, setSortDesc] = useState(true);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [removingId, setRemovingId] = useState<string | null>(null);
  const [movingId, setMovingId] = useState<string | null>(null);
  const [batchBusy, setBatchBusy] = useState(false);
  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState("");
  const [editingId, setEditingId] = useState<number | null>(null);
  const [editName, setEditName] = useState("");
  const [folderBusy, setFolderBusy] = useState(false);
  const [folderMenuId, setFolderMenuId] = useState<number | null>(null);
  const [viewMode, setViewMode] = useState<ViewMode>(() => readViewMode());
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    ids: string[];
  } | null>(null);
  const anchorIndexRef = useRef<number | null>(null);

  const sort: FavoriteSort =
    sortField === "time"
      ? sortDesc
        ? "created_desc"
        : "created_asc"
      : sortDesc
        ? "title_desc"
        : "title_asc";
  const busy = batchBusy || removingId !== null || movingId !== null;

  useEffect(() => {
    try {
      window.localStorage.setItem(VIEW_STORAGE_KEY, viewMode);
    } catch {
      // ignore storage errors
    }
  }, [viewMode]);

  useEffect(() => {
    if (folderMenuId === null) return;
    const handlePointer = (event: globalThis.MouseEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("[data-folder-menu-root]")) return;
      setFolderMenuId(null);
    };
    const handleKey = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") setFolderMenuId(null);
    };
    window.addEventListener("mousedown", handlePointer);
    window.addEventListener("keydown", handleKey);
    return () => {
      window.removeEventListener("mousedown", handlePointer);
      window.removeEventListener("keydown", handleKey);
    };
  }, [folderMenuId]);

  useEffect(() => {
    setSelected(new Set());
    anchorIndexRef.current = null;
    setContextMenu(null);
    setFolderMenuId(null);
  }, [activeFolderId, sort]);

  const loadFolders = useCallback(async () => {
    try {
      const list = await libraryApi.folders();
      setFolders(list ?? []);
    } catch (reason) {
      setError(errorText(reason));
    }
  }, []);

  const loadItems = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const list = await libraryApi.favorites(activeFolderId ?? undefined, sort);
      const next = list ?? [];
      setItems(next);
      setSelected((prev) => {
        if (prev.size === 0) return prev;
        const valid = new Set(
          [...prev].filter((id) => next.some((item) => item.series_id === id)),
        );
        return valid.size === prev.size ? prev : valid;
      });
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setLoading(false);
    }
  }, [activeFolderId, sort]);

  useEffect(() => {
    void loadFolders();
  }, [loadFolders]);

  useEffect(() => {
    void loadItems();
  }, [loadItems]);

  useEffect(() => {
    const reload = () => {
      void loadFolders();
      void loadItems();
    };
    window.addEventListener(LIBRARY_CHANGED_EVENT, reload);
    return () => window.removeEventListener(LIBRARY_CHANGED_EVENT, reload);
  }, [loadFolders, loadItems]);

  const totalCount = folders.reduce((sum, folder) => sum + folder.count, 0);
  const activeFolder =
    activeFolderId === null
      ? null
      : folders.find((folder) => folder.id === activeFolderId) ?? null;

  const openItem = (seriesId: string) => navigate(`/play/${seriesId}`);

  const clearSelection = () => {
    setSelected(new Set());
    anchorIndexRef.current = null;
    setContextMenu(null);
  };

  const handleItemClick = (
    event: MouseEvent<HTMLDivElement> | KeyboardEvent<HTMLDivElement>,
    seriesId: string,
    index: number,
  ) => {
    setContextMenu(null);
    if (event.shiftKey && anchorIndexRef.current !== null) {
      const start = Math.min(anchorIndexRef.current, index);
      const end = Math.max(anchorIndexRef.current, index);
      setSelected((prev) => {
        const next = new Set(prev);
        for (let cursor = start; cursor <= end; cursor += 1) {
          next.add(items[cursor].series_id);
        }
        return next;
      });
      return;
    }
    if (event.ctrlKey || event.metaKey) {
      setSelected((prev) => {
        const next = new Set(prev);
        if (next.has(seriesId)) next.delete(seriesId);
        else next.add(seriesId);
        return next;
      });
      anchorIndexRef.current = index;
      return;
    }
    setSelected(new Set([seriesId]));
    anchorIndexRef.current = index;
  };

  const handleContextMenu = (
    event: MouseEvent<HTMLDivElement>,
    item: FavoriteItem,
    index: number,
  ) => {
    event.preventDefault();
    let target = selected;
    if (!selected.has(item.series_id)) {
      target = new Set([item.series_id]);
      setSelected(target);
      anchorIndexRef.current = index;
    }
    setContextMenu({
      x: event.clientX,
      y: event.clientY,
      ids: [...target],
    });
  };

  const createFolder = async () => {
    const name = newName.trim();
    if (!name || folderBusy) return;
    setFolderBusy(true);
    setError("");
    try {
      const folder = await libraryApi.createFolder(name);
      if (!folder) return;
      setNewName("");
      setCreating(false);
      await loadFolders();
      setActiveFolderId(folder.id);
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setFolderBusy(false);
    }
  };

  const submitRename = async (id: number) => {
    const name = editName.trim();
    if (!name || folderBusy) return;
    setFolderBusy(true);
    setError("");
    try {
      await libraryApi.renameFolder(id, name);
      setEditingId(null);
      setEditName("");
      await loadFolders();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setFolderBusy(false);
    }
  };

  const deleteFolder = async (folder: FavoriteFolder) => {
    if (folderBusy) return;
    const confirmed = await confirmAction({
      title: "删除收藏夹",
      description: `确定删除收藏夹「${folder.name}」吗？其中的短剧会移回默认收藏夹。`,
      confirmText: "删除",
    });
    if (!confirmed) return;
    setFolderBusy(true);
    setError("");
    try {
      await libraryApi.removeFolder(folder.id);
      if (activeFolderId === folder.id) setActiveFolderId(null);
      await Promise.all([loadFolders(), loadItems()]);
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setFolderBusy(false);
    }
  };

  const moveMany = async (ids: string[], folderId: number) => {
    if (ids.length === 0 || busy) return;
    setError("");
    if (ids.length === 1) setMovingId(ids[0]);
    else setBatchBusy(true);
    try {
      for (const seriesId of ids) {
        await libraryApi.moveFavorite(seriesId, folderId);
      }
      setSelected(new Set());
      anchorIndexRef.current = null;
      await Promise.all([loadItems(), loadFolders()]);
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setMovingId(null);
      setBatchBusy(false);
    }
  };

  const removeMany = async (ids: string[]) => {
    if (ids.length === 0 || busy) return;
    const single = ids.length === 1 ? items.find((item) => item.series_id === ids[0]) : undefined;
    const message = single
      ? `确定取消收藏《${single.title || single.series_id}》吗？`
      : `确定取消收藏选中的 ${ids.length} 部短剧吗？`;
    const confirmed = await confirmAction({
      title: single ? "取消收藏" : "批量取消收藏",
      description: message,
      confirmText: single ? "取消收藏" : "全部取消",
    });
    if (!confirmed) return;
    setError("");
    if (ids.length === 1) setRemovingId(ids[0]);
    else setBatchBusy(true);
    try {
      for (const seriesId of ids) {
        await libraryApi.removeFavorite(seriesId);
      }
      if (ids.length === 1) {
        setItems((prev) => prev.filter((item) => item.series_id !== ids[0]));
        await loadFolders();
      } else {
        setSelected(new Set());
        anchorIndexRef.current = null;
        await Promise.all([loadItems(), loadFolders()]);
      }
      setSelected((prev) => {
        if (prev.size === 0) return prev;
        const next = new Set(prev);
        for (const id of ids) next.delete(id);
        return next;
      });
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setRemovingId(null);
      setBatchBusy(false);
    }
  };

  return (
    <section className="flex h-full flex-col p-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold">我的收藏</h1>
          <p className="mt-1 text-sm text-hg-muted">
            收藏短剧保存在本地，登录后可同步云端收藏与手机端收藏夹分类。单击选中、双击打开；选中后右键可移动收藏夹，按住 Ctrl / Shift 可多选批量修改。
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          {totalCount > 0 && (
            <span className="text-xs text-hg-muted">共 {totalCount} 部</span>
          )}
          <div
            role="group"
            aria-label="收藏展示方式"
            className="flex items-center gap-1 rounded-lg border border-hg-border bg-hg-panel-2 p-1"
          >
            {VIEW_MODES.map(({ value, label, icon: Icon }) => (
              <button
                key={value}
                type="button"
                onClick={() => setViewMode(value)}
                title={label}
                aria-label={label}
                aria-pressed={viewMode === value}
                className={clsx(
                  "flex h-7 w-7 items-center justify-center rounded-md transition-colors",
                  viewMode === value
                    ? "bg-hg-accent text-white"
                    : "text-hg-muted hover:bg-white/5 hover:text-hg-text",
                )}
              >
                <Icon size={14} />
              </button>
            ))}
          </div>
          <div
            role="group"
            aria-label="收藏排序"
            className="flex items-center overflow-hidden rounded-lg border border-hg-border bg-hg-panel-2 text-xs"
          >
            <button
              type="button"
              title="按收藏时间排序"
              aria-pressed={sortField === "time"}
              onClick={() => setSortField("time")}
              className={clsx(
                "px-2.5 py-1.5 transition-colors",
                sortField === "time"
                  ? "bg-hg-accent font-medium text-white"
                  : "text-hg-muted hover:text-hg-text",
              )}
            >
              时间
            </button>
            <button
              type="button"
              title="按短剧名称排序"
              aria-pressed={sortField === "title"}
              onClick={() => setSortField("title")}
              className={clsx(
                "border-l border-hg-border px-2.5 py-1.5 transition-colors",
                sortField === "title"
                  ? "bg-hg-accent font-medium text-white"
                  : "text-hg-muted hover:text-hg-text",
              )}
            >
              名称
            </button>
            <span className="h-4 w-px bg-hg-border" />
            <button
              type="button"
              title={sortDesc ? "当前降序，点击切换为升序" : "当前升序，点击切换为降序"}
              aria-label={sortDesc ? "切换为升序" : "切换为降序"}
              onClick={() => setSortDesc((prev) => !prev)}
              className="flex items-center gap-1 px-2.5 py-1.5 text-hg-muted transition-colors hover:text-hg-text"
            >
              {sortDesc ? <ArrowDown size={12} /> : <ArrowUp size={12} />}
              {sortDesc ? "降序" : "升序"}
            </button>
          </div>
        </div>
      </header>

      <div className="mt-4 flex flex-wrap items-center gap-2">
        <button
          type="button"
          onClick={() => setActiveFolderId(null)}
          className={clsx(
            "rounded-lg px-3 py-1.5 text-xs font-medium transition-colors",
            activeFolderId === null
              ? "bg-hg-accent text-white"
              : "border border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
          )}
        >
          全部 <span className="opacity-75">{totalCount}</span>
        </button>
        {folders.map((folder) =>
          editingId === folder.id ? (
            <form
              key={folder.id}
              onSubmit={(event) => {
                event.preventDefault();
                void submitRename(folder.id);
              }}
              className="flex items-center gap-1 rounded-lg border border-hg-accent/60 bg-hg-panel-2 px-2 py-1"
            >
              <input
                autoFocus
                value={editName}
                maxLength={30}
                onChange={(event) => setEditName(event.target.value)}
                aria-label="收藏夹名称"
                className="w-28 bg-transparent text-xs text-hg-text outline-none"
              />
              <button
                type="submit"
                disabled={folderBusy || !editName.trim()}
                title="保存名称"
                aria-label="保存名称"
                className="text-hg-accent transition-opacity hover:opacity-80 disabled:opacity-40"
              >
                <Check size={13} />
              </button>
              <button
                type="button"
                onClick={() => {
                  setEditingId(null);
                  setEditName("");
                }}
                title="取消重命名"
                aria-label="取消重命名"
                className="text-hg-muted transition-colors hover:text-hg-text"
              >
                <X size={13} />
              </button>
            </form>
          ) : (
            <div
              key={folder.id}
              className={clsx(
                "flex items-center rounded-lg border text-xs transition-colors",
                activeFolderId === folder.id
                  ? "border-hg-accent bg-hg-accent text-white"
                  : "border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
              )}
            >
              <button
                type="button"
                onClick={() => {
                  setActiveFolderId(folder.id);
                  setFolderMenuId(null);
                }}
                className="py-1.5 pl-3 pr-2 font-medium"
              >
                {folder.name} <span className="opacity-75">{folder.count}</span>
              </button>
              {!folder.is_default && (
                <div className="relative" data-folder-menu-root>
                  <button
                    type="button"
                    onClick={(event) => {
                      event.stopPropagation();
                      setFolderMenuId((prev) =>
                        prev === folder.id ? null : folder.id,
                      );
                    }}
                    title="收藏夹操作"
                    aria-label={`${folder.name} 收藏夹操作`}
                    aria-haspopup="menu"
                    aria-expanded={folderMenuId === folder.id}
                    className="mr-1 flex h-6 w-6 items-center justify-center rounded-md opacity-80 transition-colors hover:bg-black/15 hover:opacity-100"
                  >
                    <MoreHorizontal size={13} />
                  </button>
                  {folderMenuId === folder.id && (
                    <div
                      role="menu"
                      className="absolute right-0 top-full z-30 mt-1 w-32 rounded-lg border border-hg-border bg-hg-panel p-1 text-hg-text shadow-2xl shadow-black/50"
                    >
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setEditingId(folder.id);
                          setEditName(folder.name);
                          setCreating(false);
                          setFolderMenuId(null);
                        }}
                        className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs transition-colors hover:bg-white/5 hover:text-hg-accent"
                      >
                        <Pencil size={12} />
                        重命名
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setFolderMenuId(null);
                          void deleteFolder(folder);
                        }}
                        className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs text-red-300 transition-colors hover:bg-red-500/15"
                      >
                        <Trash2 size={12} />
                        删除
                      </button>
                    </div>
                  )}
                </div>
              )}
            </div>
          ),
        )}
        {creating ? (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void createFolder();
            }}
            className="flex items-center gap-1 rounded-lg border border-hg-accent/60 bg-hg-panel-2 px-2 py-1"
          >
            <input
              autoFocus
              value={newName}
              maxLength={30}
              onChange={(event) => setNewName(event.target.value)}
              placeholder="收藏夹名称"
              aria-label="新收藏夹名称"
              className="w-28 bg-transparent text-xs text-hg-text outline-none placeholder:text-hg-muted"
            />
            <button
              type="submit"
              disabled={folderBusy || !newName.trim()}
              title="创建收藏夹"
              aria-label="创建收藏夹"
              className="text-hg-accent transition-opacity hover:opacity-80 disabled:opacity-40"
            >
              <Check size={13} />
            </button>
            <button
              type="button"
              onClick={() => {
                setCreating(false);
                setNewName("");
              }}
              title="取消新建"
              aria-label="取消新建"
              className="text-hg-muted transition-colors hover:text-hg-text"
            >
              <X size={13} />
            </button>
          </form>
        ) : (
          <button
            type="button"
            onClick={() => {
              setCreating(true);
              setEditingId(null);
            }}
            className="flex items-center gap-1 rounded-lg border border-dashed border-hg-border px-2.5 py-1.5 text-xs text-hg-muted transition-colors hover:border-hg-accent/60 hover:text-hg-text"
          >
            <FolderPlus size={13} />
            新建收藏夹
          </button>
        )}
      </div>

      {selected.size > 0 && (
        <div className="mt-3 flex flex-wrap items-center gap-2 rounded-lg border border-hg-accent/40 bg-hg-accent/10 px-3 py-2 text-xs">
          <span className="font-medium text-hg-text">
            已选 {selected.size} 部
          </span>
          <span className="text-hg-muted">右键可移动到收藏夹</span>
          <select
            value=""
            disabled={busy || folders.length === 0}
            onChange={(event) => {
              const next = Number(event.target.value);
              if (event.target.value && Number.isFinite(next)) {
                void moveMany([...selected], next);
              }
            }}
            aria-label="批量移动到收藏夹"
            className="rounded-md border border-hg-border bg-hg-panel-2 px-2 py-1 text-xs text-hg-text outline-none focus:border-hg-accent/60 disabled:opacity-50"
          >
            <option value="" disabled>
              移动到收藏夹…
            </option>
            {folders.map((folder) => (
              <option key={folder.id} value={folder.id}>
                {folder.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            disabled={busy}
            onClick={() => void removeMany([...selected])}
            className="inline-flex items-center gap-1 rounded-md border border-red-500/40 px-2 py-1 text-red-300 transition-colors hover:bg-red-500/15 disabled:opacity-50"
          >
            {batchBusy ? (
              <Loader2 size={12} className="animate-spin" />
            ) : (
              <Trash2 size={12} />
            )}
            取消收藏
          </button>
          <button
            type="button"
            onClick={clearSelection}
            className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-hg-muted transition-colors hover:bg-white/5 hover:text-hg-text"
          >
            <X size={12} />
            取消选择
          </button>
        </div>
      )}

      {error && (
        <p className="mt-4 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-400">
          {error}
        </p>
      )}

      {loading ? (
        <div className="mt-6 flex flex-1 items-center justify-center gap-2 text-sm text-hg-muted">
          <Loader2 size={16} className="animate-spin" />
          正在读取收藏…
        </div>
      ) : items.length === 0 ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          <Star size={26} className="opacity-50" />
          {activeFolder
            ? `「${activeFolder.name}」里还没有收藏的短剧`
            : "还没有收藏任何短剧"}
        </div>
      ) : viewMode === "list" ? (
        <div className="mt-5 flex flex-col gap-2.5">
          {items.map((item, index) => {
            const series = favoriteToSeries(item);
            const playCount = formatPlayCount(series.play_cnt);
            const favoriteTime = formatFavoriteTime(item.created_at);
            const progress = watchProgress[series.series_id];
            const selectedItem = selected.has(item.series_id);
            return (
              <div
                key={item.series_id}
                role="button"
                tabIndex={0}
                onClick={(event) => handleItemClick(event, item.series_id, index)}
                onDoubleClick={() => openItem(series.series_id)}
                onContextMenu={(event) => handleContextMenu(event, item, index)}
                onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    handleItemClick(event, item.series_id, index);
                  }
                }}
                title="单击选中，双击打开；右键可移动或取消收藏"
                className={clsx(
                  "flex cursor-pointer flex-col gap-3 rounded-xl border p-3 transition-colors outline-none sm:flex-row sm:items-stretch",
                  selectedItem
                    ? "border-hg-accent/70 bg-hg-accent/10 ring-1 ring-hg-accent/50"
                    : "border-hg-border bg-hg-panel/70 hover:border-hg-accent/50",
                )}
              >
                <div className="relative aspect-[3/4] w-16 shrink-0 self-start overflow-hidden rounded-lg bg-hg-panel-2">
                  {series.cover ? (
                    <img
                      src={series.cover}
                      alt={series.title}
                      loading="lazy"
                      className="h-full w-full object-cover"
                    />
                  ) : (
                    <span className="flex h-full w-full items-center justify-center text-hg-muted">
                      <Play size={20} className="opacity-40" />
                    </span>
                  )}
                  {progress && (
                    <>
                      <span className="absolute bottom-1.5 left-1 rounded bg-black/75 px-1 py-0.5 text-[8px] font-medium text-emerald-300">
                        {episodeProgressText(progress, series.episode_cnt)}
                      </span>
                      {progress.positionRatio > 0 && (
                        <span
                          className="absolute bottom-0 left-0 h-1 bg-emerald-400"
                          style={{
                            width: `${Math.round(progress.positionRatio * 100)}%`,
                          }}
                        />
                      )}
                    </>
                  )}
                </div>
                <div className="min-w-0 flex-1">
                  <h3 className="line-clamp-1 text-sm font-medium text-hg-text">
                    {series.title}
                  </h3>
                  <p className="mt-1 line-clamp-2 text-xs leading-5 text-hg-muted">
                    {series.abstract || "暂无简介"}
                  </p>
                  <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[11px] text-hg-muted">
                    {series.episode_cnt > 0 && (
                      <span className="rounded bg-hg-panel-2 px-1.5 py-0.5 text-hg-text/80">
                        全 {series.episode_cnt} 集
                      </span>
                    )}
                    {series.category.slice(0, 3).map((category) => (
                      <span
                        key={`category-${category}`}
                        className="rounded bg-hg-panel-2 px-1.5 py-0.5"
                      >
                        {category}
                      </span>
                    ))}
                    {series.tags.slice(0, 3).map((tag) => (
                      <span
                        key={`tag-${tag}`}
                        className="rounded border border-hg-border px-1.5 py-0.5"
                      >
                        {tag}
                      </span>
                    ))}
                    {playCount && (
                      <span className="inline-flex items-center gap-1">
                        <Eye size={11} />
                        {playCount}
                      </span>
                    )}
                    {series.score && <span>评分 {series.score}</span>}
                    {favoriteTime && (
                      <span className="inline-flex items-center gap-1">
                        <Clock3 size={11} />
                        收藏于 {favoriteTime}
                      </span>
                    )}
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-2 sm:flex-col sm:justify-center">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={(event) => {
                      event.stopPropagation();
                      openItem(series.series_id);
                    }}
                    onDoubleClick={(event) => event.stopPropagation()}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90 disabled:opacity-50"
                  >
                    <Play size={13} />
                    播放
                  </button>
                  <button
                    type="button"
                    disabled={removingId === item.series_id}
                    onClick={(event) => {
                      event.stopPropagation();
                      void removeMany([item.series_id]);
                    }}
                    onDoubleClick={(event) => event.stopPropagation()}
                    title="取消收藏"
                    aria-label={`取消收藏 ${series.title}`}
                    className="inline-flex items-center justify-center gap-1 rounded-lg border border-hg-border px-2.5 py-1.5 text-[11px] text-hg-muted transition-colors hover:border-red-500/50 hover:text-red-400 disabled:opacity-50"
                  >
                    {removingId === item.series_id ? (
                      <Loader2 size={12} className="animate-spin" />
                    ) : (
                      <Trash2 size={12} />
                    )}
                    取消收藏
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        <div className={clsx("mt-5 grid", GRID_CLASS[viewMode])}>
          {items.map((item, index) => (
            <LibraryItemCard
              key={item.series_id}
              item={item}
              index={index}
              compact={viewMode === "small"}
              selected={selected.has(item.series_id)}
              removing={removingId === item.series_id}
              progress={watchProgress[item.series_id]}
              onClick={handleItemClick}
              onOpen={openItem}
              onContextMenu={handleContextMenu}
              onRemove={(target) => void removeMany([target.series_id])}
            />
          ))}
        </div>
      )}

      {contextMenu && (
        <LibraryContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          ids={contextMenu.ids}
          items={items}
          folders={folders}
          onOpen={openItem}
          onMove={(ids, folderId) => void moveMany(ids, folderId)}
          onRemove={(ids) => void removeMany(ids)}
          onClose={() => setContextMenu(null)}
        />
      )}
    </section>
  );
}
