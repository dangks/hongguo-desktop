import { useCallback, useEffect, useState } from "react";
import { libraryApi } from "./api";
import { HISTORY_CHANGED_EVENT, LIBRARY_CHANGED_EVENT } from "./events";
import type { EpisodeProgress } from "./series";

export type WatchProgressMap = Record<string, EpisodeProgress>;

export function useWatchProgress(): WatchProgressMap {
  const [progressMap, setProgressMap] = useState<WatchProgressMap>({});

  const load = useCallback(async () => {
    try {
      const list = await libraryApi.history(500);
      const next: WatchProgressMap = {};
      for (const item of list ?? []) {
        next[item.series_id] = {
          episodeIndex: item.episode_index,
          episodeCnt: item.episode_cnt,
          positionRatio:
            item.duration_ms > 0
              ? Math.min(1, Math.max(0, item.position_ms / item.duration_ms))
              : 0,
        };
      }
      setProgressMap(next);
    } catch {
      setProgressMap({});
    }
  }, []);

  useEffect(() => {
    void load();
    window.addEventListener(LIBRARY_CHANGED_EVENT, load);
    window.addEventListener(HISTORY_CHANGED_EVENT, load);
    return () => {
      window.removeEventListener(LIBRARY_CHANGED_EVENT, load);
      window.removeEventListener(HISTORY_CHANGED_EVENT, load);
    };
  }, [load]);

  return progressMap;
}
