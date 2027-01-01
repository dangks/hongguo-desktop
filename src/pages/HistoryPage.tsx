import { useCallback, useEffect, useState, type KeyboardEvent } from "react";
import { useNavigate } from "react-router-dom";
import { History, Loader2, Play, Trash2 } from "lucide-react";
import clsx from "clsx";
import { confirmAction } from "../components/ConfirmDialog";
import { libraryApi, type HistoryItem } from "../lib/api";
import {
  HISTORY_CHANGED_EVENT,
  LIBRARY_CHANGED_EVENT,
} from "../lib/events";
import { episodeProgressText, formatDuration } from "../lib/series";

function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "";
  return new Date(seconds * 1000).toLocaleString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export default function HistoryPage() {
  const navigate = useNavigate();
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);

  const load = useCallback(async (showLoading = true) => {
    if (showLoading) setLoading(true);
    setError("");
    try {
      const list = await libraryApi.history(200);
      const next = list ?? [];
      setItems(next);
      setSelectedId((prev) =>
        prev && next.some((item) => item.series_id === prev) ? prev : null,
      );
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    const reload = () => void load(false);
    window.addEventListener(LIBRARY_CHANGED_EVENT, reload);
    window.addEventListener(HISTORY_CHANGED_EVENT, reload);
    return () => {
      window.removeEventListener(LIBRARY_CHANGED_EVENT, reload);
      window.removeEventListener(HISTORY_CHANGED_EVENT, reload);
    };
  }, [load]);

  const openItem = (item: HistoryItem) => {
    navigate(`/play/${item.series_id}`);
  };

  const remove = async (item: HistoryItem) => {
    const title = item.title || `剧集 ${item.series_id}`;
    const confirmed = await confirmAction({
      title: "删除观看记录",
      description: `确定删除《${title}》的观看记录吗？`,
      confirmText: "删除",
    });
    if (!confirmed) return;
    setBusyId(item.series_id);
    setError("");
    try {
      await libraryApi.removeHistory(item.series_id);
      setItems((prev) => prev.filter((row) => row.series_id !== item.series_id));
      setSelectedId((prev) => (prev === item.series_id ? null : prev));
      window.dispatchEvent(new Event(HISTORY_CHANGED_EVENT));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusyId(null);
    }
  };

  const clearAll = async () => {
    const confirmed = await confirmAction({
      title: "清空观看历史",
      description: "确定清空全部观看历史吗？此操作无法恢复。",
      confirmText: "清空",
    });
    if (!confirmed) return;
    setBusyId("__all__");
    setError("");
    try {
      await libraryApi.clearHistory();
      setItems([]);
      setSelectedId(null);
      window.dispatchEvent(new Event(HISTORY_CHANGED_EVENT));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusyId(null);
    }
  };

  return (
    <section className="flex h-full flex-col p-6">
      <header className="flex items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold">观看历史</h1>
          <p className="mt-1 text-sm text-hg-muted">
            记录每部剧看到第几集、第几秒，支持断点续播。单击选中，双击继续播放。
          </p>
        </div>
        {items.length > 0 && (
          <button
            type="button"
            disabled={busyId === "__all__"}
            onClick={() => void clearAll()}
            className="flex items-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs text-hg-muted transition-colors hover:border-red-500/50 hover:text-red-400 disabled:opacity-50"
          >
            {busyId === "__all__" ? (
              <Loader2 size={13} className="animate-spin" />
            ) : (
              <Trash2 size={13} />
            )}
            清空历史
          </button>
        )}
      </header>

      {error && (
        <p className="mt-4 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-400">
          {error}
        </p>
      )}

      {loading ? (
        <div className="mt-6 flex flex-1 items-center justify-center gap-2 text-sm text-hg-muted">
          <Loader2 size={16} className="animate-spin" />
          正在读取观看记录…
        </div>
      ) : items.length === 0 ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          <History size={26} className="opacity-50" />
          暂无观看记录
        </div>
      ) : (
        <div className="mt-5 flex flex-col gap-2.5">
          {items.map((item) => {
            const progressPercent =
              item.duration_ms > 0
                ? Math.min(
                    100,
                    Math.round((item.position_ms / item.duration_ms) * 100),
                  )
                : 0;
            const selected = selectedId === item.series_id;
            return (
              <div
                key={item.series_id}
                role="button"
                tabIndex={0}
                onClick={() => setSelectedId(item.series_id)}
                onDoubleClick={() => openItem(item)}
                onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    setSelectedId(item.series_id);
                  }
                }}
                title="单击选中，双击继续播放"
                className={clsx(
                  "flex cursor-pointer items-center gap-4 rounded-xl border p-3 transition-colors outline-none",
                  selected
                    ? "border-hg-accent/70 bg-hg-accent/10 shadow-[0_0_0_1px_rgba(255,255,255,0.02)]"
                    : "border-hg-border bg-hg-panel/70 hover:border-hg-accent/50",
                )}
              >
                <div className="relative h-[84px] w-[63px] shrink-0 overflow-hidden rounded-lg bg-hg-panel-2">
                  {item.cover ? (
                    <img
                      src={item.cover}
                      alt={item.title}
                      loading="lazy"
                      className="h-full w-full object-cover"
                    />
                  ) : (
                    <span className="flex h-full w-full items-center justify-center text-hg-muted">
                      <Play size={20} className="opacity-50" />
                    </span>
                  )}
                  <span className="absolute bottom-2 left-1 rounded bg-black/75 px-1 py-0.5 text-[9px] font-medium text-emerald-300">
                    {episodeProgressText(
                      {
                        episodeIndex: item.episode_index,
                        episodeCnt: item.episode_cnt,
                      },
                      item.episode_cnt,
                    )}
                  </span>
                  {progressPercent > 0 && (
                    <span
                      className="absolute bottom-0 left-0 h-1 bg-emerald-400"
                      style={{ width: `${progressPercent}%` }}
                    />
                  )}
                </div>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-medium text-hg-text">
                    {item.title || `剧集 ${item.series_id}`}
                  </p>
                  <p className="mt-1 text-xs text-hg-muted">
                    第 {item.episode_index + 1} 集
                    {item.episode_cnt > 0 ? ` / 共 ${item.episode_cnt} 集` : ""}
                    {item.position_ms > 0
                      ? ` · 看到 ${formatDuration(item.position_ms / 1000)}${
                          item.duration_ms > 0
                            ? ` / ${formatDuration(item.duration_ms / 1000)}`
                            : ""
                        }`
                      : ""}
                  </p>
                  <p className="mt-1 line-clamp-2 text-xs leading-5 text-hg-muted/85">
                    {item.abstract || "暂无简介"}
                  </p>
                  {item.updated_at > 0 && (
                    <p className="mt-1 text-[11px] text-hg-muted/70">
                      {formatTime(item.updated_at)}
                    </p>
                  )}
                </div>
                <button
                  type="button"
                  onClick={(event) => {
                    event.stopPropagation();
                    openItem(item);
                  }}
                  onDoubleClick={(event) => event.stopPropagation()}
                  className="flex shrink-0 items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90"
                >
                  <Play size={13} />
                  继续播放
                </button>
                <button
                  type="button"
                  disabled={busyId === item.series_id}
                  onClick={(event) => {
                    event.stopPropagation();
                    void remove(item);
                  }}
                  onDoubleClick={(event) => event.stopPropagation()}
                  title="删除观看记录"
                  aria-label={`删除 ${item.title || item.series_id} 的观看记录`}
                  className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-hg-muted transition-colors hover:bg-red-500/15 hover:text-red-400 disabled:opacity-50"
                >
                  {busyId === item.series_id ? (
                    <Loader2 size={14} className="animate-spin" />
                  ) : (
                    <Trash2 size={14} />
                  )}
                </button>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
