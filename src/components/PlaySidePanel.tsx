import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import clsx from "clsx";
import {
  ChevronDown,
  ChevronUp,
  Loader2,
  RefreshCw,
  Star,
} from "lucide-react";
import {
  hongguoApi,
  type Episode,
  type SeasonItem,
  type SeriesItem,
  type SeriesMeta,
} from "../lib/api";
import CoverImage from "./CoverImage";
import SeriesReviews from "./SeriesReviews";

interface PlaySidePanelProps {
  seriesId: string;
  meta: SeriesMeta | null;
  episodes: Episode[];
  episodeIndex: number;
  pendingIndex: number | null;
  preparing: boolean;
  watched: Set<number>;
  onSelectEpisode: (index: number) => void;
}

type SideTab = "video" | "reviews" | "recommend";

const SIDE_TABS: Array<{ id: SideTab; label: string }> = [
  { id: "video", label: "视频" },
  { id: "reviews", label: "评论" },
  { id: "recommend", label: "推荐" },
];

function errorText(reason: unknown): string {
  const raw = reason instanceof Error ? reason.message : String(reason ?? "");
  return raw || "操作失败，请稍后重试";
}

function formatCount(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "";
  if (value >= 100_000_000) {
    return `${(value / 100_000_000).toFixed(1).replace(/\.0$/, "")} 亿`;
  }
  if (value >= 10_000) {
    return `${(value / 10_000).toFixed(1).replace(/\.0$/, "")} 万`;
  }
  return String(Math.round(value));
}

export default function PlaySidePanel({
  seriesId,
  meta,
  episodes,
  episodeIndex,
  pendingIndex,
  preparing,
  watched,
  onSelectEpisode,
}: PlaySidePanelProps) {
  const navigate = useNavigate();
  const [activeTab, setActiveTab] = useState<SideTab>("video");
  const [visitedTabs, setVisitedTabs] = useState<Record<SideTab, boolean>>({
    video: true,
    reviews: false,
    recommend: false,
  });
  const [infoExpanded, setInfoExpanded] = useState(false);
  const [abstractOverflow, setAbstractOverflow] = useState(false);
  const abstractRef = useRef<HTMLParagraphElement>(null);
  const [seasons, setSeasons] = useState<SeasonItem[]>([]);
  const [recommendations, setRecommendations] = useState<SeriesItem[]>([]);
  const [recommendTitle, setRecommendTitle] = useState("");
  const [recommendLoading, setRecommendLoading] = useState(false);
  const [recommendError, setRecommendError] = useState("");
  const [recommendReload, setRecommendReload] = useState(0);

  useEffect(() => {
    setActiveTab("video");
    setVisitedTabs({ video: true, reviews: false, recommend: false });
    setInfoExpanded(false);
  }, [seriesId]);

  useEffect(() => {
    if (!visitedTabs.recommend) return;
    let cancelled = false;
    setSeasons([]);
    void hongguoApi
      .seriesSeasons(seriesId)
      .then((list) => {
        if (!cancelled) setSeasons(list ?? []);
      })
      .catch(() => {
        if (!cancelled) setSeasons([]);
      });
    return () => {
      cancelled = true;
    };
  }, [seriesId, visitedTabs.recommend]);

  useEffect(() => {
    if (!visitedTabs.recommend) return;
    let cancelled = false;
    setRecommendLoading(true);
    setRecommendError("");
    setRecommendations([]);
    setRecommendTitle("");
    void hongguoApi
      .seriesRecommendations(seriesId)
      .then((feed) => {
        if (cancelled) return;
        const seen = new Set<string>([seriesId]);
        const items: SeriesItem[] = [];
        for (const item of feed?.items ?? []) {
          if (!item.series_id || seen.has(item.series_id)) continue;
          seen.add(item.series_id);
          items.push(item);
        }
        setRecommendTitle(feed?.title?.trim() || "");
        setRecommendations(items);
      })
      .catch((reason) => {
        if (cancelled) return;
        setRecommendations([]);
        setRecommendError(errorText(reason));
      })
      .finally(() => {
        if (!cancelled) setRecommendLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [seriesId, recommendReload, visitedTabs.recommend]);

  useLayoutEffect(() => {
    if (infoExpanded) return;
    const element = abstractRef.current;
    if (!element) {
      setAbstractOverflow(false);
      return;
    }
    const measure = () => {
      if (element.clientWidth === 0) return;
      setAbstractOverflow(element.scrollHeight > element.clientHeight + 4);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [meta?.abstract, infoExpanded, activeTab, seriesId]);

  const selectTab = (tab: SideTab) => {
    setActiveTab(tab);
    setVisitedTabs((previous) =>
      previous[tab] ? previous : { ...previous, [tab]: true },
    );
  };

  const tags = useMemo(() => {
    if (!meta) return [];
    const seen = new Set<string>();
    const out: string[] = [];
    for (const item of [...meta.category, ...meta.tags]) {
      const tag = item.trim();
      if (!tag || seen.has(tag)) continue;
      seen.add(tag);
      out.push(tag);
    }
    return out;
  }, [meta]);

  const visibleSeasons = seasons.length > 1 ? seasons : [];
  const metaStats = [
    meta?.status,
    meta?.episode_cnt ? `全 ${meta.episode_cnt} 集` : "",
    meta?.play_cnt ? `${formatCount(meta.play_cnt)} 次播放` : "",
    meta?.followed_cnt ? `${formatCount(meta.followed_cnt)} 人关注` : "",
  ].filter((value): value is string => Boolean(value));

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div
        role="tablist"
        aria-label="剧集面板"
        className="flex shrink-0 items-center gap-1 border-b border-hg-border px-3"
      >
        {SIDE_TABS.map((tab) => {
          const active = activeTab === tab.id;
          return (
            <button
              key={tab.id}
              id={`play-side-tab-${tab.id}`}
              type="button"
              role="tab"
              aria-selected={active}
              aria-controls={`play-side-pane-${tab.id}`}
              onClick={() => selectTab(tab.id)}
              className={clsx(
                "relative flex-1 px-2 py-3 text-xs font-medium transition-colors",
                active
                  ? "text-hg-text after:absolute after:inset-x-2 after:bottom-0 after:h-0.5 after:rounded-full after:bg-hg-accent"
                  : "text-hg-muted hover:text-hg-text",
              )}
            >
              {tab.label}
            </button>
          );
        })}
      </div>

      <div
        id="play-side-pane-video"
        role="tabpanel"
        aria-labelledby="play-side-tab-video"
        className={clsx(
          "min-h-0 flex-1 overflow-y-auto",
          activeTab !== "video" && "hidden",
        )}
      >
        <section className="border-b border-hg-border px-4 py-4">
          <h2 className="text-sm font-medium">剧集信息</h2>
          <div className="mt-3 flex gap-3">
            <div className="relative aspect-[3/4] w-[88px] shrink-0 overflow-hidden rounded-lg border border-hg-border bg-hg-panel-2">
              <CoverImage
                src={meta?.cover}
                alt={meta?.title || "剧集封面"}
                loading="eager"
                iconSize={20}
              />
            </div>
            <div className="min-w-0 flex-1">
              <h3 className="break-words text-sm font-semibold leading-5 text-hg-text">
                {meta?.title || "加载中…"}
              </h3>
              <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1.5 text-[11px] text-hg-muted">
                {meta?.score ? (
                  <span
                    title="评分"
                    className="inline-flex items-center gap-1 rounded-md bg-hg-accent/15 px-1.5 py-0.5 text-xs font-semibold text-hg-accent-2"
                  >
                    <Star size={11} fill="currentColor" />
                    {meta.score}
                  </span>
                ) : meta ? (
                  <span>暂无评分</span>
                ) : null}
                {metaStats.map((stat) => (
                  <span key={stat}>{stat}</span>
                ))}
              </div>
            </div>
          </div>
          {tags.length > 0 && (
            <div className="mt-2.5 flex flex-wrap gap-1.5">
              {tags.map((tag) => (
                <span
                  key={tag}
                  className="rounded-md border border-hg-border bg-hg-panel-2/60 px-1.5 py-0.5 text-[10px] text-hg-muted"
                >
                  {tag}
                </span>
              ))}
            </div>
          )}
          {meta?.abstract && (
            <div className="mt-2.5">
              <p
                ref={abstractRef}
                className={clsx(
                  "whitespace-pre-wrap break-words text-[11px] leading-5 text-hg-muted",
                  !infoExpanded && "line-clamp-5",
                )}
              >
                {meta.abstract}
              </p>
              {abstractOverflow && (
                <button
                  type="button"
                  aria-expanded={infoExpanded}
                  onClick={() => setInfoExpanded((value) => !value)}
                  className="mt-1 flex items-center gap-1 text-[11px] text-hg-accent-2 hover:text-hg-accent"
                >
                  {infoExpanded ? (
                    <>
                      收起简介 <ChevronUp size={12} />
                    </>
                  ) : (
                    <>
                      展开完整简介 <ChevronDown size={12} />
                    </>
                  )}
                </button>
              )}
            </div>
          )}
        </section>

        <section className="px-4 py-4">
          <div className="mb-3 flex items-center justify-between">
            <h2 className="text-sm font-medium">选集</h2>
            <span className="text-xs text-hg-muted">
              {episodes.length > 0 ? `共 ${episodes.length} 集` : ""}
            </span>
          </div>
          {episodes.length === 0 ? (
            <p className="py-4 text-center text-xs text-hg-muted">
              {preparing ? "正在加载分集…" : "暂无可播放的分集"}
            </p>
          ) : (
            <div className="max-h-[286px] overflow-y-auto pr-1">
              <div className="grid grid-cols-6 gap-1.5">
                {episodes.map((item, index) => {
                  const isCurrent = index === episodeIndex;
                  const isPending = pendingIndex === index && !isCurrent;
                  const isWatched = watched.has(index);
                  return (
                    <button
                      key={item.vid || index}
                      type="button"
                      disabled={preparing && (isCurrent || isPending)}
                      onClick={() => onSelectEpisode(index)}
                      title={
                        isPending
                          ? `第 ${index + 1} 集 · 正在加载`
                          : isCurrent
                            ? `第 ${index + 1} 集 · 正在播放`
                            : isWatched
                              ? `第 ${index + 1} 集 · 已看`
                              : `第 ${index + 1} 集 · 未看`
                      }
                      className={clsx(
                        "rounded-md py-1.5 text-xs transition-colors",
                        isCurrent
                          ? "bg-hg-accent font-semibold text-white shadow-sm shadow-hg-accent/30"
                          : isPending
                            ? "animate-pulse bg-hg-accent/20 font-medium text-hg-accent ring-1 ring-inset ring-hg-accent/70"
                            : isWatched
                              ? "bg-emerald-400/20 font-medium text-emerald-300 ring-1 ring-inset ring-emerald-400/60 hover:bg-emerald-400/30"
                              : "bg-hg-panel-2 font-medium text-hg-text ring-1 ring-inset ring-hg-border hover:bg-white/10 hover:text-white",
                      )}
                    >
                      {index + 1}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </section>
      </div>

      {visitedTabs.reviews && (
        <div
          id="play-side-pane-reviews"
          role="tabpanel"
          aria-labelledby="play-side-tab-reviews"
          className={clsx(
            "min-h-0 flex-1 overflow-y-auto",
            activeTab !== "reviews" && "hidden",
          )}
        >
          <SeriesReviews seriesId={seriesId} />
        </div>
      )}

      {visitedTabs.recommend && (
        <div
          id="play-side-pane-recommend"
          role="tabpanel"
          aria-labelledby="play-side-tab-recommend"
          className={clsx(
            "min-h-0 flex-1 overflow-y-auto",
            activeTab !== "recommend" && "hidden",
          )}
        >
          {visibleSeasons.length > 0 && (
            <section className="border-b border-hg-border px-4 py-4">
              <h2 className="mb-2.5 text-sm font-medium">同剧各季</h2>
              <div className="flex gap-2 overflow-x-auto pb-1">
                {visibleSeasons.map((season, index) => {
                  const current = String(season.series_id) === seriesId;
                  const title =
                    season.title ||
                    (season.season_index > 0
                      ? `第 ${season.season_index} 季`
                      : `第 ${index + 1} 季`);
                  return (
                    <button
                      key={`${season.series_id}-${index}`}
                      type="button"
                      disabled={current}
                      onClick={() => {
                        if (!current) navigate(`/play/${season.series_id}`);
                      }}
                      className={clsx(
                        "group w-[92px] shrink-0 text-left",
                        current && "cursor-default",
                      )}
                      title={
                        current ? `${title} · 当前播放` : `切换到《${title}》`
                      }
                    >
                      <div
                        className={clsx(
                          "relative aspect-[3/4] w-full overflow-hidden rounded-lg border bg-hg-panel-2",
                          current
                            ? "border-hg-accent/70"
                            : "border-hg-border group-hover:border-hg-accent/60",
                        )}
                      >
                        <CoverImage
                          src={season.cover}
                          alt={title}
                          iconSize={18}
                        />
                        {current && (
                          <span className="absolute left-1 top-1 rounded bg-hg-accent px-1.5 py-0.5 text-[10px] font-medium text-white">
                            当前
                          </span>
                        )}
                        {season.episode_cnt > 0 && (
                          <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1 py-0.5 text-[10px] text-white/90">
                            全 {season.episode_cnt} 集
                          </span>
                        )}
                      </div>
                      <p className="mt-1 line-clamp-2 text-[11px] leading-4 text-hg-text/90">
                        {title}
                      </p>
                    </button>
                  );
                })}
              </div>
            </section>
          )}

          <section className="px-4 py-4">
            <h2 className="mb-2.5 text-sm font-medium">
              {recommendTitle || "同类推荐"}
            </h2>
            {recommendLoading ? (
              <div className="flex items-center justify-center gap-1.5 py-5 text-[11px] text-hg-muted">
                <Loader2 size={13} className="animate-spin" />
                正在加载推荐…
              </div>
            ) : recommendError ? (
              <div className="flex flex-col items-center gap-2 py-5 text-center text-[11px] text-hg-muted">
                <p>{recommendError}</p>
                <button
                  type="button"
                  onClick={() => setRecommendReload((value) => value + 1)}
                  className="flex items-center gap-1 rounded-md border border-hg-border px-2 py-1 text-[11px] text-hg-text hover:border-hg-accent/60"
                >
                  <RefreshCw size={11} />
                  重试
                </button>
              </div>
            ) : recommendations.length === 0 ? (
              <p className="py-5 text-center text-[11px] text-hg-muted">
                暂无相关推荐
              </p>
            ) : (
              <div className="grid grid-cols-2 gap-2.5">
                {recommendations.map((item) => (
                  <button
                    key={item.series_id}
                    type="button"
                    onClick={() => navigate(`/play/${item.series_id}`)}
                    className="group flex flex-col overflow-hidden rounded-xl border border-hg-border bg-hg-panel-2/40 text-left transition-colors hover:border-hg-accent/60"
                  >
                    <div className="relative aspect-[3/4] w-full overflow-hidden bg-hg-panel-2">
                      <CoverImage
                        src={item.cover}
                        alt={item.title}
                        className="transition-transform duration-300 group-hover:scale-[1.03]"
                        iconSize={20}
                      />
                      {item.episode_cnt > 0 && (
                        <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1 py-0.5 text-[10px] text-white/90">
                          全 {item.episode_cnt} 集
                        </span>
                      )}
                    </div>
                    <div className="space-y-1 p-2">
                      <p className="line-clamp-2 text-[11px] font-medium leading-4 text-hg-text">
                        {item.title}
                      </p>
                      {item.score && (
                        <p className="flex items-center gap-1 text-[10px] text-hg-accent-2">
                          <Star size={10} />
                          {item.score}
                        </p>
                      )}
                    </div>
                  </button>
                ))}
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
