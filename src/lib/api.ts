import { callCommand } from "./tauri";

export interface SeriesItem {
  series_id: string;
  title: string;
  episode_cnt: number;
  cover: string;
  abstract: string;
  category: string[];
  tags: string[];
  play_cnt: number;
  score: string;
  copyright: string;
  vid: string;
  duration: number;
  today: boolean;
}

export interface Episode {
  index: number;
  vid: string;
  title: string;
  duration: number;
  cover: string;
  comment_count: number;
  digged_count: number;
}

export interface Celebrity {
  nickname: string;
  role_name: string;
  avatar: string;
  intro: string;
}

export interface SeriesMeta {
  series_id: string;
  title: string;
  abstract: string;
  copyright: string;
  episode_cnt: number;
  status: string;
  play_cnt: number;
  followed_cnt: number;
  create_time: number;
  cover: string;
  category: string[];
  tags: string[];
  celebrities: Celebrity[];
}

export interface SeriesDetail {
  meta: SeriesMeta;
  episodes: Episode[];
}

export interface PageResult<T> {
  items: T[];
  has_more: boolean;
  next_offset: number;
}

export interface PlayInfo {
  vid: string;
  url: string;
  definition: string;
  size: number;
  codec: string;
  encrypt: boolean;
  spade_a: string;
  content_key: string | null;
}

export interface PreparedMedia {
  url: string;
  definition: string;
  codec: string;
  size: number;
  cached: boolean;
  stripped: boolean;
}

export interface FavoriteItem {
  series_id: string;
  title: string;
  cover: string;
  meta_json: string;
  created_at: number;
  folder_id: number;
}

export interface FavoriteInput {
  series_id: string;
  title: string;
  cover: string;
  meta_json: string;
  folder_id?: number | null;
}

export interface FavoriteFolder {
  id: number;
  name: string;
  is_default: boolean;
  count: number;
  created_at: number;
}

export type FavoriteSort =
  | "created_desc"
  | "created_asc"
  | "title_asc"
  | "title_desc";

export interface FilterOption {
  id: string;
  name: string;
}

export interface FilterGroup {
  row_type: string;
  row_name: string;
  selection_type: string;
  items: FilterOption[];
}

export interface RankBoard {
  id: string;
  title: string;
  group: string;
  subtitle: string;
}

export interface RankItem {
  rank: number;
  series: SeriesItem;
  primary_metric_text: string;
  score_text: string;
  favorite_text: string;
  like_text: string;
  status_tags: string[];
  tags: string[];
  reservation_only: boolean;
}

export interface RankPage {
  board_id: string;
  board_title: string;
  updated_text: string;
  page_num: number;
  total_pages: number;
  boards: RankBoard[];
  items: RankItem[];
}

export interface HistoryItem {
  series_id: string;
  title: string;
  cover: string;
  abstract: string;
  episode_cnt: number;
  episode_vid: string;
  episode_index: number;
  position_ms: number;
  duration_ms: number;
  updated_at: number;
}

export interface HistoryInput {
  series_id: string;
  title: string;
  cover: string;
  abstract?: string;
  episode_cnt?: number;
  episode_vid: string;
  episode_index: number;
  position_ms: number;
  duration_ms: number;
}

export interface WatchLaterItem {
  series_id: string;
  title: string;
  cover: string;
  meta_json: string;
  created_at: number;
}

export interface WatchLaterInput {
  series_id: string;
  title: string;
  cover: string;
  meta_json: string;
}

export interface SearchHistoryItem {
  query: string;
  updated_at: number;
}

export const hongguoApi = {
  search: (query: string, limit = 20, offset = 0) =>
    callCommand<PageResult<SeriesItem>>("hg_search", { query, limit, offset }),
  detail: (seriesId: string, refresh = false) =>
    callCommand<SeriesDetail>("hg_detail", { seriesId, refresh }),
  play: (vid: string, quality?: string) =>
    callCommand<PlayInfo>("hg_play", { vid, quality }),
  home: (
    genre = "short_play",
    onlyToday = false,
    limit = 18,
    offset = 0,
    theme?: string,
  ) =>
    callCommand<PageResult<SeriesItem>>("hg_home", {
      genre,
      onlyToday,
      limit,
      offset,
      theme: theme || null,
    }),
  homeFilters: (genre = "short_play") =>
    callCommand<FilterGroup[]>("hg_home_filters", { genre }),
  rankings: (boardId = "hot-drama", page = 1, forceRefresh = false) =>
    callCommand<RankPage>("hg_rankings", {
      boardId: boardId || null,
      page,
      forceRefresh,
    }),
  prepareStream: (vid: string, quality?: string) =>
    callCommand<PreparedMedia>("hg_prepare_stream", { vid, quality }),
  prefetchStream: (vid: string, quality?: string) =>
    callCommand<void>("hg_prefetch_stream", { vid, quality }),
};

export const libraryApi = {
  favorites: (folderId?: number, sort: FavoriteSort = "created_desc") =>
    callCommand<FavoriteItem[]>("hg_favorites_list", {
      folderId: folderId ?? null,
      sort,
    }),
  saveFavorite: (item: FavoriteInput) =>
    callCommand<FavoriteItem>("hg_favorite_save", { item }),
  removeFavorite: (seriesId: string) =>
    callCommand<void>("hg_favorite_remove", { seriesId }),
  folders: () => callCommand<FavoriteFolder[]>("hg_favorite_folders_list"),
  createFolder: (name: string) =>
    callCommand<FavoriteFolder>("hg_favorite_folder_create", { name }),
  renameFolder: (id: number, name: string) =>
    callCommand<FavoriteFolder>("hg_favorite_folder_rename", { id, name }),
  removeFolder: (id: number) =>
    callCommand<void>("hg_favorite_folder_remove", { id }),
  moveFavorite: (seriesId: string, folderId: number) =>
    callCommand<FavoriteItem>("hg_favorite_move", { seriesId, folderId }),
  history: (limit = 100) =>
    callCommand<HistoryItem[]>("hg_history_list", { limit }),
  saveHistory: (item: HistoryInput, force = false) =>
    callCommand<void>("hg_history_save", { item, force }),
  removeHistory: (seriesId: string) =>
    callCommand<void>("hg_history_remove", { seriesId }),
  clearHistory: () => callCommand<void>("hg_history_clear"),
  watchedList: (seriesId: string) =>
    callCommand<number[]>("hg_watched_list", { seriesId }),
  watchedMark: (seriesId: string, episodeIndex: number) =>
    callCommand<void>("hg_watched_mark", { seriesId, episodeIndex }),
  watchLater: () => callCommand<WatchLaterItem[]>("hg_watch_later_list"),
  saveWatchLater: (item: WatchLaterInput) =>
    callCommand<WatchLaterItem>("hg_watch_later_save", { item }),
  removeWatchLater: (seriesId: string) =>
    callCommand<void>("hg_watch_later_remove", { seriesId }),
  clearWatchLater: () => callCommand<void>("hg_watch_later_clear"),
  searchHistory: (limit = 20) =>
    callCommand<SearchHistoryItem[]>("hg_search_history_list", { limit }),
  addSearchHistory: (query: string) =>
    callCommand<void>("hg_search_history_add", { query }),
  removeSearchHistory: (query: string) =>
    callCommand<void>("hg_search_history_remove", { query }),
  clearSearchHistory: () => callCommand<void>("hg_search_history_clear"),
};
