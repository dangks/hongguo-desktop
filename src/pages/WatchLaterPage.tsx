import { useCallback, useEffect, useState, type KeyboardEvent } from "react";
import { useNavigate } from "react-router-dom";
import { Bookmark, Clock3, Loader2, Play, Trash2 } from "lucide-react";
import clsx from "clsx";
import { confirmAction } from "../components/ConfirmDialog";
import { libraryApi, type WatchLaterItem } from "../lib/api";
import {
  LIBRARY_CHANGED_EVENT,
  WATCH_LATER_CHANGED_EVENT,
} from "../lib/events";
import {
  episodeProgressText,
  watchLaterToSeries,
} from "../lib/series";
import { useWatchProgress } from "../lib/useWatchProgress";

function formatAddedTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "";
  return new Date(seconds * 1000).toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

export default function WatchLaterPage() {
  const navigate = useNavigate();
  const watchProgress = useWatchProgress();
  const [items, setItems] = useState<WatchLaterItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  const load = useCallback(async (showLoading = true) => {
    if (showLoading) setLoading(true);
    setError("");
    try {
      const list = await libraryApi.watchLater();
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
    window.addEventListener(WATCH_LATER_CHANGED_EVENT, reload);
    window.addEventListener(LIBRARY_CHANGED_EVENT, reload);
    return () => {
      window.removeEventListener(WATCH_LATER_CHANGED_EVENT, reload);
      window.removeEventListener(LIBRARY_CHANGED_EVENT, reload);
    };
  }, [load]);

  const openItem = (seriesId: string) => navigate(`/play/${seriesId}`);

  const remove = async (item: WatchLaterItem) => {
    const title = item.title || `剧集 ${item.series_id}`;
    const confirmed = await confirmAction({
      title: "移出稍后再看",
      description: `确定将《${title}》移出稍后再看吗？`,
      confirmText: "移出",
    });
    if (!confirmed) return;
    setBusyId(item.series_id);
    setError("");
    try {
      await libraryApi.removeWatchLater(item.series_id);
      setItems((prev) => prev.filter((row) => row.series_id !== item.series_id));
      setSelectedId((prev) => (prev === item.series_id ? null : prev));
      window.dispatchEvent(new Event(WATCH_LATER_CHANGED_EVENT));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusyId(null);
    }
  };

  const clearAll = async () => {
    const confirmed = await confirmAction({
      title: "清空稍后再看",
      description: "确定清空稍后再看列表吗？此操作无法恢复。",
      confirmText: "清空",
    });
    if (!confirmed) return;
    setBusyId("__all__");
    setError("");
    try {
      await libraryApi.clearWatchLater();
      setItems([]);
      setSelectedId(null);
      window.dispatchEvent(new Event(WATCH_LATER_CHANGED_EVENT));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusyId(null);
    }
  };

  return (
    <section className="flex h-full flex-col p-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold">稍后再看</h1>
          <p className="mt-1 text-sm text-hg-muted">
            独立于收藏与历史，保存想看的短剧。单击选中，双击打开；首页、排行榜、搜索和播放页均可加入。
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
            清空列表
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
          正在读取稍后再看…
        </div>
      ) : items.length === 0 ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          <Bookmark size={26} className="opacity-50" />
          暂无稍后再看短剧
          <span className="text-xs text-hg-muted/75">
            在短剧卡片上右键，或进入播放页点击“稍后再看”即可添加
          </span>
        </div>
      ) : (
        <div className="mt-5 flex flex-col gap-2.5">
          {items.map((item) => {
            const series = watchLaterToSeries(item);
            const progress = watchProgress[series.series_id];
            const selected = selectedId === item.series_id;
            const addedTime = formatAddedTime(item.created_at);
            return (
              <div
                key={item.series_id}
                role="button"
                tabIndex={0}
                onClick={() => setSelectedId(item.series_id)}
                onDoubleClick={() => openItem(series.series_id)}
                onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    setSelectedId(item.series_id);
                  }
                }}
                title="单击选中，双击打开"
                className={clsx(
                  "flex cursor-pointer items-center gap-4 rounded-xl border p-3 transition-colors outline-none",
                  selected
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
                    {addedTime && (
                      <span className="inline-flex items-center gap-1">
                        <Clock3 size={11} />
                        加入于 {addedTime}
                      </span>
                    )}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={(event) => {
                    event.stopPropagation();
                    openItem(series.series_id);
                  }}
                  onDoubleClick={(event) => event.stopPropagation()}
                  className="flex shrink-0 items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90"
                >
                  <Play size={13} />
                  打开
                </button>
                <button
                  type="button"
                  disabled={busyId === item.series_id}
                  onClick={(event) => {
                    event.stopPropagation();
                    void remove(item);
                  }}
                  onDoubleClick={(event) => event.stopPropagation()}
                  title="移出稍后再看"
                  aria-label={`将 ${series.title} 移出稍后再看`}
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
