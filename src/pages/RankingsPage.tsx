import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  ChevronLeft,
  ChevronRight,
  Flame,
  Heart,
  Play,
  RefreshCw,
  Star,
  ThumbsUp,
  Trophy,
} from "lucide-react";
import clsx from "clsx";
import SeriesContextMenu from "../components/SeriesContextMenu";
import {
  hongguoApi,
  type RankBoard,
  type RankItem,
  type RankPage,
  type SeriesItem,
} from "../lib/api";
import { episodeProgressText } from "../lib/series";
import { useWatchProgress } from "../lib/useWatchProgress";

const DEFAULT_BOARDS: RankBoard[] = [
  { id: "hot-drama", title: "热播榜", group: "hot", subtitle: "全站观看与互动综合热度排行" },
  { id: "hot-real-drama", title: "真人剧榜", group: "hot", subtitle: "真人实拍短剧热播排行" },
  { id: "hot-comic-drama", title: "漫剧榜", group: "hot", subtitle: "热门动态漫剧精选排行" },
  { id: "hot-ai-drama", title: "AI剧榜", group: "hot", subtitle: "AI 创意短剧热门排行" },
  { id: "new-drama", title: "新剧榜", group: "featured", subtitle: "近期上线高人气新剧" },
  { id: "hot-search-drama", title: "热搜榜", group: "featured", subtitle: "全站实时热搜飙升短剧" },
  { id: "must-watch-drama", title: "必看榜", group: "featured", subtitle: "高口碑高完播必看佳作" },
  { id: "followed-drama", title: "收藏榜", group: "featured", subtitle: "全站追剧收藏人气排行" },
  { id: "prestige-drama", title: "臻果榜", group: "featured", subtitle: "高分精选品质短剧榜单" },
  { id: "subscribe-drama", title: "预约榜", group: "featured", subtitle: "即将上线热门预约新剧" },
];

function rankBadgeClass(rank: number): string {
  if (rank === 1) return "bg-amber-400 text-black";
  if (rank === 2) return "bg-slate-300 text-slate-900";
  if (rank === 3) return "bg-orange-500 text-white";
  return "bg-hg-panel-2 text-hg-muted";
}

function errorText(reason: unknown) {
  return reason instanceof Error ? reason.message : String(reason);
}

export default function RankingsPage() {
  const navigate = useNavigate();
  const watchProgress = useWatchProgress();
  const [menu, setMenu] = useState<{
    item: SeriesItem;
    x: number;
    y: number;
    canOpen: boolean;
  } | null>(null);
  const [boardId, setBoardId] = useState("hot-drama");
  const [pageNum, setPageNum] = useState(1);
  const [data, setData] = useState<RankPage | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const requestId = useRef(0);
  const forceNext = useRef(false);

  const load = useCallback(async () => {
    const id = ++requestId.current;
    const force = forceNext.current;
    forceNext.current = false;
    setLoading(true);
    setError("");
    try {
      const result = await hongguoApi.rankings(boardId, pageNum, force);
      if (id !== requestId.current || !result) return;
      setData(result);
    } catch (reason) {
      if (id !== requestId.current) return;
      setError(errorText(reason));
    } finally {
      if (id === requestId.current) setLoading(false);
    }
  }, [boardId, pageNum]);

  useEffect(() => {
    void load();
  }, [load]);

  const boards = data?.boards?.length ? data.boards : DEFAULT_BOARDS;
  const hotBoards = boards.filter((board) => board.group === "hot");
  const featuredBoards = boards.filter((board) => board.group !== "hot");
  const activeBoard = boards.find((board) => board.id === boardId) ?? boards[0];
  const totalPages = Math.max(1, data?.total_pages ?? 1);
  const pageNumbers = Array.from({ length: totalPages }, (_, index) => index + 1);
  const hasCurrentData =
    data !== null && data.board_id === boardId && data.page_num === pageNum;

  const scrollTop = () => {
    document.querySelector("main")?.scrollTo({ top: 0, behavior: "smooth" });
  };

  const selectBoard = (nextId: string) => {
    if (nextId === boardId && pageNum === 1) return;
    setBoardId(nextId);
    setPageNum(1);
    scrollTop();
  };

  const selectPage = (nextPage: number) => {
    const clamped = Math.max(1, Math.min(totalPages, nextPage));
    if (clamped === pageNum) return;
    setPageNum(clamped);
    scrollTop();
  };

  const refresh = () => {
    forceNext.current = true;
    void load();
  };

  const renderCard = (item: RankItem) => {
    const series = item.series;
    const canOpen = !item.reservation_only;
    const progress = watchProgress[series.series_id];
    const open = () => {
      if (canOpen) navigate(`/play/${series.series_id}`);
    };
    return (
      <article
        key={series.series_id}
        onContextMenu={(event) => {
          event.preventDefault();
          setMenu({
            item: series,
            x: event.clientX,
            y: event.clientY,
            canOpen,
          });
        }}
        className={clsx(
          "flex gap-3 rounded-xl border border-hg-border bg-hg-panel/70 p-3 transition-colors sm:gap-4",
          canOpen ? "hover:border-hg-accent/50" : "opacity-90",
        )}
      >
        <div className="flex w-8 shrink-0 flex-col items-center justify-center">
          <span
            className={clsx(
              "flex h-8 w-8 items-center justify-center rounded-lg text-sm font-semibold",
              rankBadgeClass(item.rank),
            )}
          >
            {item.rank}
          </span>
        </div>
        <button
          type="button"
          onClick={open}
          disabled={!canOpen}
          title={canOpen ? `播放 ${series.title}` : "预约短剧暂未上线"}
          aria-label={canOpen ? `播放 ${series.title}` : `${series.title} 暂未上线`}
          className="relative aspect-[3/4] w-20 shrink-0 overflow-hidden rounded-lg bg-hg-panel-2 disabled:cursor-default sm:w-24"
        >
          {series.cover ? (
            <img
              src={series.cover}
              alt={series.title}
              loading="lazy"
              className="h-full w-full object-cover transition-transform duration-300 hover:scale-[1.03]"
            />
          ) : (
            <span className="flex h-full w-full items-center justify-center text-hg-muted">
              <Play size={22} className="opacity-40" />
            </span>
          )}
          {progress && (
            <>
              <span className="absolute bottom-2 left-1.5 rounded bg-black/75 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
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
            <span className="absolute bottom-1.5 right-1.5 rounded bg-black/70 px-1.5 py-0.5 text-[10px] text-white/90">
              全 {series.episode_cnt} 集
            </span>
          )}
        </button>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-start gap-1.5">
            <button
              type="button"
              onClick={open}
              disabled={!canOpen}
              className="min-w-0 text-left text-sm font-medium text-hg-text transition-colors enabled:hover:text-hg-accent disabled:cursor-default"
            >
              {series.title}
            </button>
            {item.reservation_only && (
              <span className="mt-0.5 rounded bg-hg-accent/15 px-1.5 py-0.5 text-[10px] font-medium text-hg-accent">
                预约
              </span>
            )}
            {item.status_tags.map((tag) => (
              <span
                key={`status-${tag}`}
                className="mt-0.5 rounded bg-hg-accent/15 px-1.5 py-0.5 text-[10px] text-hg-accent"
              >
                {tag}
              </span>
            ))}
          </div>
          <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-hg-muted">
            {item.primary_metric_text && (
              <span className="inline-flex items-center gap-1 font-medium text-hg-accent">
                <Flame size={12} />
                {item.primary_metric_text}
              </span>
            )}
            {item.score_text && (
              <span className="inline-flex items-center gap-1">
                <Star size={12} />
                {item.score_text}
              </span>
            )}
            {item.favorite_text && (
              <span className="inline-flex items-center gap-1">
                <Heart size={12} />
                {item.favorite_text}
              </span>
            )}
            {item.like_text && (
              <span className="inline-flex items-center gap-1">
                <ThumbsUp size={12} />
                {item.like_text}
              </span>
            )}
          </div>
          {item.tags.length > 0 && (
            <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-[11px] text-hg-muted">
              {item.tags.map((tag) => (
                <span
                  key={`tag-${tag}`}
                  className="rounded bg-hg-panel-2 px-1.5 py-0.5"
                >
                  {tag}
                </span>
              ))}
            </div>
          )}
          <p className="mt-1.5 line-clamp-2 text-xs leading-5 text-hg-muted">
            {series.abstract || "暂无简介"}
          </p>
        </div>
      </article>
    );
  };

  return (
    <section className="flex h-full flex-col p-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-semibold">排行榜</h1>
            {activeBoard && (
              <span className="rounded-full bg-hg-accent/15 px-2 py-0.5 text-[11px] font-medium text-hg-accent">
                {activeBoard.title}
              </span>
            )}
          </div>
          <p className="mt-1 text-sm text-hg-muted">
            {data?.updated_text || activeBoard?.subtitle || "实时追踪红果热门短剧榜单"}
          </p>
        </div>
        <button
          type="button"
          onClick={refresh}
          disabled={loading}
          className="inline-flex items-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-50"
        >
          <RefreshCw size={13} className={clsx(loading && "animate-spin")} />
          {loading ? "加载中…" : "刷新榜单"}
        </button>
      </header>

      <div className="mt-4 space-y-2.5 rounded-xl border border-hg-border bg-hg-panel/50 p-3">
        {[
          { label: "热度频道", list: hotBoards },
          { label: "精选专题", list: featuredBoards },
        ].map((group) =>
          group.list.length > 0 ? (
            <div key={group.label} className="flex flex-wrap items-center gap-2">
              <span className="w-14 shrink-0 text-[11px] text-hg-muted">
                {group.label}
              </span>
              <div
                role="tablist"
                aria-label={group.label}
                className="flex flex-wrap gap-1.5"
              >
                {group.list.map((board) => (
                  <button
                    key={board.id}
                    type="button"
                    role="tab"
                    aria-selected={boardId === board.id}
                    title={board.subtitle}
                    onClick={() => selectBoard(board.id)}
                    className={clsx(
                      "rounded-lg px-3 py-1.5 text-xs transition-colors",
                      boardId === board.id
                        ? "bg-hg-accent font-medium text-white"
                        : "border border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
                    )}
                  >
                    {board.title}
                  </button>
                ))}
              </div>
            </div>
          ) : null,
        )}
      </div>

      {error && (
        <div
          role="alert"
          className="mt-4 flex items-center justify-between gap-3 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-400"
        >
          <span>榜单加载失败：{error}</span>
          <button
            type="button"
            onClick={refresh}
            className="shrink-0 rounded-md border border-red-500/30 px-2 py-1 transition-colors hover:bg-red-500/10"
          >
            重试
          </button>
        </div>
      )}

      {loading && !hasCurrentData ? (
        <div className="mt-4 flex flex-col gap-3" aria-busy="true">
          {Array.from({ length: 5 }, (_, index) => (
            <div
              key={index}
              className="flex animate-pulse gap-3 rounded-xl border border-hg-border bg-hg-panel/50 p-3 sm:gap-4"
            >
              <div className="h-8 w-8 shrink-0 rounded-lg bg-hg-panel-2" />
              <div className="aspect-[3/4] w-20 shrink-0 rounded-lg bg-hg-panel-2 sm:w-24" />
              <div className="flex flex-1 flex-col gap-2 py-1">
                <div className="h-4 w-2/3 rounded bg-hg-panel-2" />
                <div className="h-3 w-1/2 rounded bg-hg-panel-2" />
                <div className="h-3 w-full rounded bg-hg-panel-2" />
                <div className="h-3 w-4/5 rounded bg-hg-panel-2" />
              </div>
            </div>
          ))}
        </div>
      ) : hasCurrentData && data && data.items.length > 0 ? (
        <>
          <div
            className={clsx(
              "mt-4 flex flex-col gap-3 transition-opacity",
              loading && "opacity-60",
            )}
          >
            {data.items.map(renderCard)}
          </div>
          <div className="mt-5 flex flex-wrap items-center justify-center gap-1.5 pb-2">
            <button
              type="button"
              onClick={() => selectPage(pageNum - 1)}
              disabled={pageNum <= 1 || loading}
              className="inline-flex items-center gap-1 rounded-lg border border-hg-border bg-hg-panel-2 px-2.5 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-40"
            >
              <ChevronLeft size={14} />
              上一页
            </button>
            {pageNumbers.map((page) => (
              <button
                key={page}
                type="button"
                onClick={() => selectPage(page)}
                disabled={loading}
                aria-current={page === pageNum ? "page" : undefined}
                className={clsx(
                  "h-7 min-w-7 rounded-lg px-2 text-xs transition-colors disabled:opacity-60",
                  page === pageNum
                    ? "bg-hg-accent font-medium text-white"
                    : "border border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
                )}
              >
                {page}
              </button>
            ))}
            <button
              type="button"
              onClick={() => selectPage(pageNum + 1)}
              disabled={pageNum >= totalPages || loading}
              className="inline-flex items-center gap-1 rounded-lg border border-hg-border bg-hg-panel-2 px-2.5 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-40"
            >
              下一页
              <ChevronRight size={14} />
            </button>
          </div>
        </>
      ) : !loading && !error ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          <Trophy size={26} className="opacity-50" />
          该榜单暂无内容
        </div>
      ) : null}
      {menu && (
        <SeriesContextMenu
          item={menu.item}
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          onOpen={
            menu.canOpen
              ? () => {
                  setMenu(null);
                  navigate(`/play/${menu.item.series_id}`);
                }
              : undefined
          }
        />
      )}
    </section>
  );
}
