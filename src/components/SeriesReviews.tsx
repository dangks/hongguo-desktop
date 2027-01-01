import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type FormEvent,
} from "react";
import { useNavigate } from "react-router-dom";
import clsx from "clsx";
import {
  ChevronDown,
  Loader2,
  MessageCircle,
  RefreshCw,
  Send,
  ThumbsUp,
  X,
} from "lucide-react";
import {
  hongguoApi,
  type ReplyItem,
  type ReviewItem,
  type ReviewPage,
} from "../lib/api";
import { getAccountStatus } from "../lib/account";
import { ACCOUNT_CHANGED_EVENT } from "../lib/events";

interface SeriesReviewsProps {
  seriesId: string;
}

interface ReplyThread {
  items: ReplyItem[];
  cursor: string;
  hasMore: boolean;
  total: number;
  loading: boolean;
  loadingMore: boolean;
  loaded: boolean;
  error: string;
}

interface ReplyTarget {
  reviewId: string;
  toUserId: string | null;
  toName: string;
  text: string;
}

interface Notice {
  kind: "info" | "error";
  text: string;
}

function errorText(reason: unknown): string {
  const raw = reason instanceof Error ? reason.message : String(reason ?? "");
  return raw || "操作失败，请稍后重试";
}

function emptyThread(): ReplyThread {
  return {
    items: [],
    cursor: "",
    hasMore: false,
    total: 0,
    loading: false,
    loadingMore: false,
    loaded: false,
    error: "",
  };
}

function formatTimestamp(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "刚刚";
  const ms = value > 1e12 ? value : value * 1000;
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return "刚刚";
  const now = new Date();
  const sameYear = date.getFullYear() === now.getFullYear();
  return date.toLocaleString("zh-CN", {
    ...(sameYear ? {} : { year: "numeric" }),
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

function initialOf(name: string): string {
  const trimmed = name.trim();
  if (!trimmed) return "匿";
  return Array.from(trimmed)[0];
}

export default function SeriesReviews({ seriesId }: SeriesReviewsProps) {
  const navigate = useNavigate();
  const activeSeriesRef = useRef(seriesId);
  activeSeriesRef.current = seriesId;
  const reviewSeqRef = useRef(0);

  const [sort, setSort] = useState<1 | 0>(1);
  const [refreshKey, setRefreshKey] = useState(0);
  const [page, setPage] = useState<ReviewPage | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState("");
  const [signedIn, setSignedIn] = useState(false);
  const [authHint, setAuthHint] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  const [composerOpen, setComposerOpen] = useState(false);
  const [score, setScore] = useState(10);
  const [draft, setDraft] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [composerError, setComposerError] = useState("");

  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [summaryExpanded, setSummaryExpanded] = useState(false);
  const [threads, setThreads] = useState<Record<string, ReplyThread>>({});
  const [replying, setReplying] = useState<ReplyTarget | null>(null);
  const [replySubmitting, setReplySubmitting] = useState(false);
  const [replyError, setReplyError] = useState("");
  const [likeBusy, setLikeBusy] = useState<Set<string>>(new Set());

  useEffect(() => {
    let mounted = true;
    const refresh = () => {
      void getAccountStatus()
        .then((status) => {
          if (!mounted) return;
          setSignedIn(Boolean(status.signedIn));
          if (status.signedIn) setAuthHint(false);
        })
        .catch(() => {
          if (mounted) setSignedIn(false);
        });
    };
    refresh();
    window.addEventListener(ACCOUNT_CHANGED_EVENT, refresh);
    return () => {
      mounted = false;
      window.removeEventListener(ACCOUNT_CHANGED_EVENT, refresh);
    };
  }, []);

  useEffect(() => {
    setPage(null);
    setError("");
    setLoadingMore(false);
    setExpanded(new Set());
    setThreads({});
    setReplying(null);
    setReplyError("");
    setComposerOpen(false);
    setComposerError("");
    setDraft("");
    setNotice(null);
    setAuthHint(false);
  }, [seriesId]);

  useEffect(() => {
    const seq = ++reviewSeqRef.current;
    const targetSeries = seriesId;
    setLoading(true);
    setError("");
    setPage(null);
    setLoadingMore(false);
    setExpanded(new Set());
    setSummaryExpanded(false);
    setThreads({});
    setReplying(null);
    setReplyError("");
    void hongguoApi
      .reviews(targetSeries, "", sort)
      .then((result) => {
        if (seq !== reviewSeqRef.current) return;
        if (activeSeriesRef.current !== targetSeries) return;
        setPage(result);
      })
      .catch((reason) => {
        if (seq !== reviewSeqRef.current) return;
        setError(errorText(reason));
      })
      .finally(() => {
        if (seq === reviewSeqRef.current) setLoading(false);
      });
  }, [seriesId, sort, refreshKey]);

  const requireLogin = useCallback(() => {
    if (signedIn) return true;
    setAuthHint(true);
    return false;
  }, [signedIn]);

  const patchReview = useCallback(
    (reviewId: string, mapper: (review: ReviewItem) => ReviewItem) => {
      setPage((prev) =>
        prev
          ? {
              ...prev,
              items: prev.items.map((item) =>
                item.id === reviewId ? mapper(item) : item,
              ),
            }
          : prev,
      );
    },
    [],
  );

  const loadMoreReviews = async () => {
    if (!page || !page.has_more || !page.cursor || loadingMore) return;
    const seq = reviewSeqRef.current;
    const targetSeries = seriesId;
    setLoadingMore(true);
    setError("");
    try {
      const next = await hongguoApi.reviews(
        targetSeries,
        page.cursor,
        sort,
      );
      if (seq !== reviewSeqRef.current) return;
      if (activeSeriesRef.current !== targetSeries) return;
      setPage((prev) => {
        if (!prev) return next;
        const seen = new Set(prev.items.map((item) => item.id));
        return {
          ...next,
          items: [
            ...prev.items,
            ...next.items.filter((item) => !seen.has(item.id)),
          ],
        };
      });
    } catch (reason) {
      if (seq === reviewSeqRef.current) setError(errorText(reason));
    } finally {
      if (seq === reviewSeqRef.current) setLoadingMore(false);
    }
  };

  const submitReview = async (event?: FormEvent) => {
    event?.preventDefault();
    if (submitting) return;
    if (!requireLogin()) return;
    const text = draft.trim();
    if (!text) {
      setComposerError("请输入剧评内容");
      return;
    }
    if (score < 1 || score > 10) {
      setComposerError("评分必须在 1 到 10 分之间");
      return;
    }
    const targetSeries = seriesId;
    setSubmitting(true);
    setComposerError("");
    setNotice(null);
    try {
      const created = await hongguoApi.addReview(targetSeries, score, text);
      if (activeSeriesRef.current !== targetSeries) return;
      setDraft("");
      setComposerOpen(false);
      setNotice({ kind: "info", text: "剧评已发布" });
      const seq = ++reviewSeqRef.current;
      try {
        const fresh = await hongguoApi.reviews(targetSeries, "", sort);
        if (seq === reviewSeqRef.current && activeSeriesRef.current === targetSeries) {
          setPage(fresh);
          setExpanded(new Set());
          setSummaryExpanded(false);
          setThreads({});
          setReplying(null);
        }
      } catch {
        if (activeSeriesRef.current === targetSeries && created.id) {
          setPage((prev) => {
            if (!prev) return prev;
            if (prev.items.some((item) => item.id === created.id)) return prev;
            return {
              ...prev,
              items: [created, ...prev.items],
              total: prev.total + 1,
              score_count: prev.score_count + 1,
            };
          });
        }
      }
    } catch (reason) {
      setComposerError(errorText(reason));
    } finally {
      setSubmitting(false);
    }
  };

  const updateThread = useCallback(
    (reviewId: string, mapper: (thread: ReplyThread) => ReplyThread) => {
      setThreads((prev) => ({
        ...prev,
        [reviewId]: mapper(prev[reviewId] ?? emptyThread()),
      }));
    },
    [],
  );

  const fetchReplies = useCallback(
    async (reviewId: string, cursor: string, append: boolean) => {
      const targetSeries = seriesId;
      updateThread(reviewId, (thread) => ({
        ...thread,
        loading: !append,
        loadingMore: append,
        error: "",
      }));
      try {
        const result = await hongguoApi.replies(
          targetSeries,
          reviewId,
          cursor,
        );
        if (activeSeriesRef.current !== targetSeries) return;
        updateThread(reviewId, (thread) => {
          const seen = new Set(
            append ? thread.items.map((item) => item.id) : [],
          );
          const items = append
            ? [
                ...thread.items,
                ...result.items.filter((item) => !seen.has(item.id)),
              ]
            : result.items;
          return {
            ...thread,
            items,
            cursor: result.cursor,
            hasMore: result.has_more,
            total: result.total,
            loading: false,
            loadingMore: false,
            loaded: true,
            error: "",
          };
        });
      } catch (reason) {
        if (activeSeriesRef.current !== targetSeries) return;
        updateThread(reviewId, (thread) => ({
          ...thread,
          loading: false,
          loadingMore: false,
          error: errorText(reason),
        }));
      }
    },
    [seriesId, updateThread],
  );

  const toggleReplies = (reviewId: string) => {
    if (expanded.has(reviewId)) {
      setExpanded((prev) => {
        const next = new Set(prev);
        next.delete(reviewId);
        return next;
      });
      return;
    }
    setExpanded((prev) => new Set(prev).add(reviewId));
    const thread = threads[reviewId];
    if (thread?.loaded || thread?.loading) return;
    void fetchReplies(reviewId, "", false);
  };

  const startReply = (
    reviewId: string,
    toUserId: string | null,
    toName: string,
  ) => {
    if (!requireLogin()) return;
    setReplyError("");
    setNotice(null);
    setReplying({ reviewId, toUserId, toName, text: "" });
    setExpanded((prev) => new Set(prev).add(reviewId));
    const thread = threads[reviewId];
    if (!thread?.loaded && !thread?.loading) {
      void fetchReplies(reviewId, "", false);
    }
  };

  const submitReply = async () => {
    if (!replying || replySubmitting) return;
    if (!requireLogin()) return;
    const text = replying.text.trim();
    if (!text) {
      setReplyError("请输入回复内容");
      return;
    }
    const target = replying;
    const targetSeries = seriesId;
    setReplySubmitting(true);
    setReplyError("");
    setNotice(null);
    try {
      const created = await hongguoApi.addReply(
        targetSeries,
        target.reviewId,
        target.toUserId,
        text,
      );
      if (activeSeriesRef.current !== targetSeries) return;
      const localReply: ReplyItem = created.id
        ? created
        : { ...created, id: `local-${Date.now()}` };
      patchReview(target.reviewId, (review) => ({
        ...review,
        reply_count: review.reply_count + 1,
      }));
      updateThread(target.reviewId, (thread) => {
        const seen = new Set(thread.items.map((item) => item.id));
        const items = seen.has(localReply.id)
          ? thread.items
          : [localReply, ...thread.items];
        return {
          ...thread,
          items,
          total: thread.loaded ? thread.total + 1 : thread.total,
          loaded: true,
          loading: false,
          loadingMore: false,
          error: "",
        };
      });
      setExpanded((prev) => new Set(prev).add(target.reviewId));
      setReplying(null);
      setNotice({ kind: "info", text: "回复已发布" });
    } catch (reason) {
      setReplyError(errorText(reason));
    } finally {
      setReplySubmitting(false);
    }
  };

  const toggleReviewLike = async (review: ReviewItem) => {
    const key = `r:${review.id}`;
    if (likeBusy.has(key)) return;
    if (!requireLogin()) return;
    setNotice(null);
    setLikeBusy((prev) => new Set(prev).add(key));
    const nextLiked = !review.liked;
    const nextCount = Math.max(
      0,
      review.like_count + (nextLiked ? 1 : -1),
    );
    patchReview(review.id, (item) => ({
      ...item,
      liked: nextLiked,
      like_count: nextCount,
    }));
    try {
      await hongguoApi.likeComment(seriesId, review.id, 2, nextLiked);
    } catch (reason) {
      patchReview(review.id, (item) => ({
        ...item,
        liked: review.liked,
        like_count: review.like_count,
      }));
      setNotice({ kind: "error", text: `点赞失败：${errorText(reason)}` });
    } finally {
      setLikeBusy((prev) => {
        const next = new Set(prev);
        next.delete(key);
        return next;
      });
    }
  };

  const toggleReplyLike = async (
    reviewId: string,
    reply: ReplyItem,
    index: number,
  ) => {
    const key = `p:${reply.id || index}`;
    if (likeBusy.has(key)) return;
    if (!requireLogin()) return;
    setNotice(null);
    if (!reply.id || reply.id.startsWith("local-")) return;
    setLikeBusy((prev) => new Set(prev).add(key));
    const nextLiked = !reply.liked;
    const nextCount = Math.max(
      0,
      reply.like_count + (nextLiked ? 1 : -1),
    );
    const patchReply = (liked: boolean, likeCount: number) => {
      updateThread(reviewId, (thread) => ({
        ...thread,
        items: thread.items.map((item, itemIndex) =>
          itemIndex === index ? { ...item, liked, like_count: likeCount } : item,
        ),
      }));
    };
    patchReply(nextLiked, nextCount);
    try {
      await hongguoApi.likeComment(seriesId, reply.id, 8, nextLiked);
    } catch (reason) {
      patchReply(reply.liked, reply.like_count);
      setNotice({ kind: "error", text: `点赞失败：${errorText(reason)}` });
    } finally {
      setLikeBusy((prev) => {
        const next = new Set(prev);
        next.delete(key);
        return next;
      });
    }
  };

  const hasAiSummary = useMemo(() => {
    if (!page) return false;
    return (
      Boolean(page.ai_summary?.trim()) || page.ai_summary_items.length > 0
    );
  }, [page]);

  const replyLabel = replying?.toName
    ? `回复 @${replying.toName}`
    : "回复剧评";

  return (
    <section className="border-b border-hg-border px-4 py-4">
      <div className="mb-3 flex items-center justify-between gap-2">
        <h2 className="text-sm font-medium">
          剧评
          {page && page.total > 0 ? (
            <span className="ml-1 text-xs font-normal text-hg-muted">
              {page.total}
            </span>
          ) : null}
        </h2>
        <div className="flex items-center gap-1 rounded-lg border border-hg-border bg-hg-panel-2/60 p-0.5">
          {(
            [
              { value: 1 as const, label: "最热" },
              { value: 0 as const, label: "最新" },
            ]
          ).map((option) => (
            <button
              key={option.value}
              type="button"
              onClick={() => setSort(option.value)}
              className={clsx(
                "rounded-md px-2 py-1 text-[11px] transition-colors",
                sort === option.value
                  ? "bg-hg-accent/20 font-medium text-hg-accent"
                  : "text-hg-muted hover:text-hg-text",
              )}
            >
              {option.label}
            </button>
          ))}
        </div>
      </div>

      {authHint && (
        <div className="mb-3 flex items-center gap-2 rounded-lg border border-amber-400/25 bg-amber-400/10 px-3 py-2 text-[11px] text-amber-200">
          <span className="min-w-0 flex-1">
            登录后才能发布剧评、回复或点赞。
          </span>
          <button
            type="button"
            onClick={() => navigate("/settings")}
            className="shrink-0 rounded-md bg-amber-400/20 px-2 py-1 font-medium text-amber-100 hover:bg-amber-400/30"
          >
            去登录
          </button>
          <button
            type="button"
            onClick={() => setAuthHint(false)}
            className="shrink-0 rounded p-0.5 text-amber-200/70 hover:bg-white/10 hover:text-white"
            title="关闭提示"
            aria-label="关闭提示"
          >
            <X size={12} />
          </button>
        </div>
      )}

      {notice && (
        <div
          className={clsx(
            "mb-3 flex items-center gap-2 rounded-lg border px-3 py-2 text-[11px]",
            notice.kind === "error"
              ? "border-red-500/30 bg-red-500/10 text-red-300"
              : "border-emerald-400/25 bg-emerald-400/10 text-emerald-200",
          )}
        >
          <span className="min-w-0 flex-1">{notice.text}</span>
          <button
            type="button"
            onClick={() => setNotice(null)}
            className="shrink-0 rounded p-0.5 opacity-70 hover:bg-white/10 hover:opacity-100"
            title="关闭提示"
            aria-label="关闭提示"
          >
            <X size={12} />
          </button>
        </div>
      )}

      {hasAiSummary && page && (
        <div className="mb-3 rounded-xl border border-hg-border bg-hg-panel-2/50 p-3">
          <button
            type="button"
            onClick={() => setSummaryExpanded((value) => !value)}
            aria-expanded={summaryExpanded}
            aria-controls="ai-review-summary"
            className="flex w-full items-start justify-between gap-2 text-left"
          >
            <div className="min-w-0 flex-1">
              {(page.drama_score !== null || page.score_count > 0) && (
                <div className="flex items-baseline gap-2">
                  {page.drama_score !== null && (
                    <span className="text-2xl font-semibold leading-none text-hg-accent-2">
                      {page.drama_score.toFixed(1)}
                    </span>
                  )}
                  {page.drama_score !== null && (
                    <span className="text-[11px] text-hg-muted">/ 10</span>
                  )}
                  {page.score_count > 0 && (
                    <span className="text-[11px] text-hg-muted">
                      {page.score_count} 人评分
                    </span>
                  )}
                </div>
              )}
              <div
                className={clsx(
                  "flex items-center gap-1.5 text-[11px] font-medium text-hg-text/80",
                  (page.drama_score !== null || page.score_count > 0) &&
                    "mt-2",
                )}
              >
                AI 剧评总结
              </div>
            </div>
            <ChevronDown
              size={15}
              className={clsx(
                "mt-0.5 shrink-0 text-hg-muted transition-transform",
                summaryExpanded && "rotate-180",
              )}
            />
          </button>
          {summaryExpanded && (
            <div id="ai-review-summary" className="mt-2.5 space-y-2">
              {page.ai_summary?.trim() && (
                <p className="whitespace-pre-wrap break-words text-[11px] leading-5 text-hg-muted">
                  {page.ai_summary}
                </p>
              )}
              {page.ai_summary_items.length > 0 && (
                <ul className="space-y-1.5">
                  {page.ai_summary_items.map((point, index) => (
                    <li
                      key={`${point.dimension}-${index}`}
                      className="text-[11px] leading-5 text-hg-muted"
                    >
                      {point.dimension && (
                        <span className="mr-1 font-medium text-hg-text/80">
                          {point.dimension}：
                        </span>
                      )}
                      <span className="break-words">{point.text}</span>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </div>
      )}

      <div className="mb-3">
        <button
          type="button"
          onClick={() => {
            if (!requireLogin()) return;
            setComposerError("");
            setComposerOpen((value) => !value);
          }}
          className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-2 text-xs font-medium text-hg-text transition-colors hover:border-hg-accent/60 hover:text-white"
        >
          <MessageCircle size={14} />
          {composerOpen ? "收起剧评输入" : "写剧评"}
        </button>
      </div>

      {composerOpen && (
        <form
          onSubmit={(event) => void submitReview(event)}
          className="mb-4 space-y-2.5 rounded-xl border border-hg-border bg-hg-panel-2/50 p-3"
        >
          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-[11px] text-hg-muted">
              <span>评分</span>
              <span className="font-medium text-hg-accent-2">{score} 分</span>
            </div>
            <input
              type="range"
              min={1}
              max={10}
              step={1}
              value={score}
              onChange={(event) => setScore(Number(event.target.value))}
              className="player-range w-full"
              aria-label="剧评评分"
            />
          </div>
          <textarea
            rows={4}
            maxLength={1000}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            placeholder="说说你对这部剧的看法…"
            className="w-full resize-y rounded-lg border border-hg-border bg-black/30 px-3 py-2 text-xs leading-5 text-hg-text outline-none placeholder:text-hg-muted/60 focus:border-hg-accent/60"
          />
          <div className="flex items-center justify-between gap-2">
            <span className="text-[10px] text-hg-muted/70">
              {draft.length} / 1000
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => {
                  setComposerOpen(false);
                  setComposerError("");
                }}
                className="rounded-lg border border-hg-border px-3 py-1.5 text-xs text-hg-muted hover:text-hg-text"
              >
                取消
              </button>
              <button
                type="submit"
                disabled={submitting}
                className="flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white hover:bg-hg-accent/90 disabled:opacity-50"
              >
                {submitting ? (
                  <Loader2 size={13} className="animate-spin" />
                ) : (
                  <Send size={13} />
                )}
                发布剧评
              </button>
            </div>
          </div>
          {composerError && (
            <p className="rounded-lg border border-red-500/30 bg-red-500/10 px-2.5 py-1.5 text-[11px] text-red-300">
              {composerError}
            </p>
          )}
        </form>
      )}

      {loading && !page && (
        <div className="flex items-center justify-center gap-2 py-8 text-xs text-hg-muted">
          <Loader2 size={15} className="animate-spin" />
          正在加载剧评…
        </div>
      )}

      {!loading && error && !page && (
        <div className="flex flex-col items-center gap-2 rounded-lg border border-hg-border bg-hg-panel-2/40 px-3 py-5 text-center text-xs text-hg-muted">
          <p>{error}</p>
          <button
            type="button"
            onClick={() => setRefreshKey((value) => value + 1)}
            className="flex items-center gap-1 rounded-lg border border-hg-border px-2.5 py-1 text-[11px] text-hg-text hover:border-hg-accent/60"
          >
            <RefreshCw size={12} />
            重试
          </button>
        </div>
      )}

      {page && page.items.length === 0 && !loading && (
        <p className="rounded-lg border border-dashed border-hg-border px-3 py-5 text-center text-xs text-hg-muted">
          还没有剧评，来写第一条吧
        </p>
      )}

      {page && page.items.length > 0 && (
        <div className="space-y-2.5">
          {page.items.map((review) => {
            const isExpanded = expanded.has(review.id);
            const thread = threads[review.id];
            const reviewLikeBusy = likeBusy.has(`r:${review.id}`);
            const replyingHere = replying?.reviewId === review.id;
            return (
              <article
                key={review.id}
                className="rounded-xl border border-hg-border bg-hg-panel-2/40 p-3"
              >
                <div className="flex gap-2.5">
                  <div className="flex h-7 w-7 shrink-0 items-center justify-center overflow-hidden rounded-full bg-hg-panel-2 text-[11px] text-hg-muted ring-1 ring-hg-border">
                    {review.author.avatar_url ? (
                      <img
                        src={review.author.avatar_url}
                        alt=""
                        loading="lazy"
                        referrerPolicy="no-referrer"
                        className="h-full w-full object-cover"
                      />
                    ) : (
                      initialOf(review.author.name)
                    )}
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="min-w-0 flex-1 truncate text-xs font-medium text-hg-text">
                        {review.author.name || "红果用户"}
                      </span>
                      {review.score > 0 && (
                        <span className="shrink-0 rounded bg-hg-accent/15 px-1.5 py-0.5 text-[10px] font-medium text-hg-accent-2">
                          {review.score}
                          {review.score_suffix || " 分"}
                        </span>
                      )}
                      <span className="shrink-0 text-[10px] text-hg-muted/70">
                        {formatTimestamp(review.created_at)}
                      </span>
                    </div>
                    <p className="mt-1.5 whitespace-pre-wrap break-words text-xs leading-5 text-hg-text/90">
                      {review.text}
                    </p>
                    {review.images.length > 0 && (
                      <div className="mt-2 grid grid-cols-3 gap-1.5">
                        {review.images.map((image, index) => (
                          <div
                            key={`${image}-${index}`}
                            className="block aspect-square overflow-hidden rounded-md bg-black/30"
                          >
                            <img
                              src={image}
                              alt=""
                              loading="lazy"
                              referrerPolicy="no-referrer"
                              className="h-full w-full object-cover"
                            />
                          </div>
                        ))}
                      </div>
                    )}
                    <div className="mt-2 flex flex-wrap items-center gap-1">
                      <button
                        type="button"
                        disabled={reviewLikeBusy}
                        onClick={() => void toggleReviewLike(review)}
                        className={clsx(
                          "flex items-center gap-1 rounded-md px-1.5 py-1 text-[11px] transition-colors hover:bg-white/5 disabled:opacity-50",
                          review.liked
                            ? "text-hg-accent"
                            : "text-hg-muted hover:text-hg-text",
                        )}
                      >
                        <ThumbsUp
                          size={12}
                          fill={review.liked ? "currentColor" : "none"}
                        />
                        {review.like_count > 0 ? review.like_count : "赞"}
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          startReply(
                            review.id,
                            null,
                            review.author.name || "红果用户",
                          )
                        }
                        className="flex items-center gap-1 rounded-md px-1.5 py-1 text-[11px] text-hg-muted transition-colors hover:bg-white/5 hover:text-hg-text"
                      >
                        <MessageCircle size={12} />
                        回复
                      </button>
                      {review.reply_count > 0 && (
                        <button
                          type="button"
                          onClick={() => toggleReplies(review.id)}
                          className="rounded-md px-1.5 py-1 text-[11px] text-hg-muted transition-colors hover:bg-white/5 hover:text-hg-text"
                        >
                          {isExpanded ? "收起回复" : "查看回复"}（
                          {review.reply_count}）
                        </button>
                      )}
                    </div>

                    {isExpanded && (
                      <div className="mt-2 space-y-2 border-l-2 border-hg-border/80 pl-2.5">
                        {thread?.loading && (
                          <div className="flex items-center gap-1.5 py-1 text-[11px] text-hg-muted">
                            <Loader2 size={12} className="animate-spin" />
                            正在加载回复…
                          </div>
                        )}
                        {!thread?.loading && thread?.error && (
                          <div className="flex items-center gap-2 text-[11px] text-red-300">
                            <span className="min-w-0 flex-1 break-words">
                              {thread.error}
                            </span>
                            <button
                              type="button"
                              onClick={() =>
                                void fetchReplies(review.id, "", false)
                              }
                              className="shrink-0 rounded border border-hg-border px-2 py-0.5 text-[10px] text-hg-text hover:border-hg-accent/60"
                            >
                              重试
                            </button>
                          </div>
                        )}
                        {thread?.loaded &&
                          thread.items.length === 0 &&
                          !thread.loading &&
                          !thread.error && (
                            <p className="py-1 text-[11px] text-hg-muted">
                              暂无回复
                            </p>
                          )}
                        {thread?.items.map((reply, index) => {
                          const replyLikeBusy = likeBusy.has(
                            `p:${reply.id || index}`,
                          );
                          return (
                            <div
                              key={`${reply.id || "reply"}-${index}`}
                              className="rounded-lg bg-hg-panel/70 p-2"
                            >
                              <div className="flex gap-2">
                                <div className="flex h-5 w-5 shrink-0 items-center justify-center overflow-hidden rounded-full bg-hg-panel-2 text-[10px] text-hg-muted ring-1 ring-hg-border">
                                  {reply.author.avatar_url ? (
                                    <img
                                      src={reply.author.avatar_url}
                                      alt=""
                                      loading="lazy"
                                      referrerPolicy="no-referrer"
                                      className="h-full w-full object-cover"
                                    />
                                  ) : (
                                    initialOf(reply.author.name)
                                  )}
                                </div>
                                <div className="min-w-0 flex-1">
                                  <div className="flex items-center gap-1.5">
                                    <span className="min-w-0 truncate text-[11px] font-medium text-hg-text/90">
                                      {reply.author.name || "红果用户"}
                                    </span>
                                    {reply.reply_to_name && (
                                      <span className="min-w-0 truncate text-[10px] text-hg-muted">
                                        回复 @{reply.reply_to_name}
                                      </span>
                                    )}
                                    <span className="ml-auto shrink-0 text-[10px] text-hg-muted/60">
                                      {formatTimestamp(reply.created_at)}
                                    </span>
                                  </div>
                                  <p className="mt-1 whitespace-pre-wrap break-words text-[11px] leading-5 text-hg-text/85">
                                    {reply.text}
                                  </p>
                                  {reply.images.length > 0 && (
                                    <div className="mt-1.5 flex flex-wrap gap-1.5">
                                      {reply.images.map((image, imageIndex) => (
                                        <div
                                          key={`${image}-${imageIndex}`}
                                          className="block h-14 w-14 overflow-hidden rounded bg-black/30"
                                        >
                                          <img
                                            src={image}
                                            alt=""
                                            loading="lazy"
                                            referrerPolicy="no-referrer"
                                            className="h-full w-full object-cover"
                                          />
                                        </div>
                                      ))}
                                    </div>
                                  )}
                                  <div className="mt-1 flex items-center gap-1">
                                    <button
                                      type="button"
                                      disabled={replyLikeBusy}
                                      onClick={() =>
                                        void toggleReplyLike(
                                          review.id,
                                          reply,
                                          index,
                                        )
                                      }
                                      className={clsx(
                                        "flex items-center gap-1 rounded px-1 py-0.5 text-[10px] transition-colors hover:bg-white/5 disabled:opacity-50",
                                        reply.liked
                                          ? "text-hg-accent"
                                          : "text-hg-muted hover:text-hg-text",
                                      )}
                                    >
                                      <ThumbsUp
                                        size={11}
                                        fill={
                                          reply.liked ? "currentColor" : "none"
                                        }
                                      />
                                      {reply.like_count > 0
                                        ? reply.like_count
                                        : "赞"}
                                    </button>
                                    <button
                                      type="button"
                                      onClick={() =>
                                        startReply(
                                          review.id,
                                          reply.author.id || null,
                                          reply.author.name || "红果用户",
                                        )
                                      }
                                      className="flex items-center gap-1 rounded px-1 py-0.5 text-[10px] text-hg-muted transition-colors hover:bg-white/5 hover:text-hg-text"
                                    >
                                      <MessageCircle size={11} />
                                      回复
                                    </button>
                                  </div>
                                </div>
                              </div>
                            </div>
                          );
                        })}
                        {thread?.hasMore && (
                          <button
                            type="button"
                            disabled={thread.loadingMore}
                            onClick={() =>
                              void fetchReplies(
                                review.id,
                                thread.cursor,
                                true,
                              )
                            }
                            className="flex items-center gap-1 rounded-md px-1.5 py-1 text-[11px] text-hg-muted hover:text-hg-text disabled:opacity-50"
                          >
                            {thread.loadingMore && (
                              <Loader2 size={11} className="animate-spin" />
                            )}
                            加载更多回复
                          </button>
                        )}
                      </div>
                    )}

                    {replyingHere && replying && (
                      <div className="mt-2.5 space-y-2 rounded-lg border border-hg-accent/25 bg-black/20 p-2.5">
                        <div className="flex items-center justify-between text-[11px] text-hg-muted">
                          <span className="truncate">{replyLabel}</span>
                          <button
                            type="button"
                            onClick={() => {
                              setReplying(null);
                              setReplyError("");
                            }}
                            className="rounded p-0.5 hover:bg-white/10 hover:text-white"
                            title="取消回复"
                            aria-label="取消回复"
                          >
                            <X size={12} />
                          </button>
                        </div>
                        <textarea
                          rows={2}
                          maxLength={1000}
                          value={replying.text}
                          onChange={(event) =>
                            setReplying({
                              ...replying,
                              text: event.target.value,
                            })
                          }
                          placeholder={
                            replying.toName
                              ? `回复 @${replying.toName}…`
                              : "写下你的回复…"
                          }
                          className="w-full resize-y rounded-md border border-hg-border bg-black/30 px-2.5 py-2 text-[11px] leading-5 text-hg-text outline-none placeholder:text-hg-muted/60 focus:border-hg-accent/60"
                        />
                        <div className="flex justify-end">
                          <button
                            type="button"
                            disabled={replySubmitting}
                            onClick={() => void submitReply()}
                            className="flex items-center gap-1.5 rounded-md bg-hg-accent px-2.5 py-1.5 text-[11px] font-medium text-white hover:bg-hg-accent/90 disabled:opacity-50"
                          >
                            {replySubmitting ? (
                              <Loader2 size={12} className="animate-spin" />
                            ) : (
                              <Send size={12} />
                            )}
                            发送回复
                          </button>
                        </div>
                        {replyError && (
                          <p className="text-[11px] text-red-300">
                            {replyError}
                          </p>
                        )}
                      </div>
                    )}
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}

      {page && error && (
        <div className="mt-3 flex items-center gap-2 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-[11px] text-red-300">
          <span className="min-w-0 flex-1 break-words">{error}</span>
          <button
            type="button"
            onClick={() => void loadMoreReviews()}
            className="shrink-0 rounded border border-red-400/30 px-2 py-0.5 text-[10px] text-red-200 hover:bg-red-400/10"
          >
            重试
          </button>
        </div>
      )}

      {page && page.has_more && (
        <button
          type="button"
          disabled={loadingMore}
          onClick={() => void loadMoreReviews()}
          className="mt-3 flex w-full items-center justify-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2/60 px-3 py-2 text-xs text-hg-text hover:border-hg-accent/60 disabled:opacity-50"
        >
          {loadingMore && <Loader2 size={13} className="animate-spin" />}
          {loadingMore ? "正在加载更多…" : "加载更多剧评"}
        </button>
      )}
    </section>
  );
}
