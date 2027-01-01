import type {
  FavoriteItem,
  SeriesItem,
  SeriesMeta,
  WatchLaterItem,
} from "./api";

export function seriesItemFromMeta(meta: SeriesMeta): SeriesItem {
  return {
    series_id: meta.series_id,
    title: meta.title,
    episode_cnt: meta.episode_cnt || 0,
    cover: meta.cover || "",
    abstract: meta.abstract || "",
    category: meta.category || [],
    tags: meta.tags || [],
    play_cnt: meta.play_cnt || 0,
    score: "",
    copyright: meta.copyright || "",
    vid: "",
    duration: 0,
    today: false,
  };
}

function storedSeries(
  seriesId: string,
  title: string,
  cover: string,
  metaJson: string,
): SeriesItem {
  try {
    const parsed = JSON.parse(metaJson) as Partial<SeriesItem>;
    return {
      series_id: seriesId,
      title: title || parsed.title || "未命名短剧",
      episode_cnt: parsed.episode_cnt ?? 0,
      cover: cover || parsed.cover || "",
      abstract: parsed.abstract ?? "",
      category: Array.isArray(parsed.category) ? parsed.category : [],
      tags: Array.isArray(parsed.tags) ? parsed.tags : [],
      play_cnt: parsed.play_cnt ?? 0,
      score: parsed.score ?? "",
      copyright: parsed.copyright ?? "",
      vid: parsed.vid ?? "",
      duration: parsed.duration ?? 0,
      today: false,
    };
  } catch {
    return {
      series_id: seriesId,
      title: title || "未命名短剧",
      episode_cnt: 0,
      cover: cover || "",
      abstract: "",
      category: [],
      tags: [],
      play_cnt: 0,
      score: "",
      copyright: "",
      vid: "",
      duration: 0,
      today: false,
    };
  }
}

export function favoriteToSeries(item: FavoriteItem): SeriesItem {
  return storedSeries(item.series_id, item.title, item.cover, item.meta_json);
}

export function watchLaterToSeries(item: WatchLaterItem): SeriesItem {
  return storedSeries(item.series_id, item.title, item.cover, item.meta_json);
}

export interface EpisodeProgress {
  episodeIndex: number;
  episodeCnt: number;
  positionRatio: number;
}

export function episodeProgressText(
  progress: Pick<EpisodeProgress, "episodeIndex" | "episodeCnt">,
  fallbackEpisodeCnt = 0,
): string {
  const current = Math.max(0, progress.episodeIndex) + 1;
  const total = progress.episodeCnt > 0 ? progress.episodeCnt : fallbackEpisodeCnt;
  return total > 0 ? `${current}集/${total}集` : `${current}集`;
}

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "00:00";
  const total = Math.floor(seconds);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  const mm = String(minutes).padStart(2, "0");
  const ss = String(secs).padStart(2, "0");
  return hours > 0 ? `${hours}:${mm}:${ss}` : `${mm}:${ss}`;
}
