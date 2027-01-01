import { ChevronLeft, ChevronRight, Loader2, Play, RotateCcw } from "lucide-react";
import StageVideo from "./StageVideo";
import { usePlayerStore } from "../stores/playerStore";
import { useWindowStore } from "../stores/windowStore";

export default function MiniStage() {
  const setMini = useWindowStore((state) => state.setMini);
  const meta = usePlayerStore((state) => state.meta);
  const episodes = usePlayerStore((state) => state.episodes);
  const episodeIndex = usePlayerStore((state) => state.episodeIndex);
  const media = usePlayerStore((state) => state.media);
  const preparing = usePlayerStore((state) => state.preparing);
  const error = usePlayerStore((state) => state.error);
  const selectEpisode = usePlayerStore((state) => state.selectEpisode);
  const retryEpisode = usePlayerStore((state) => state.retryEpisode);

  if (!meta || episodes.length === 0) {
    return (
      <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-4 p-5 text-center">
        <div className="flex aspect-[9/16] w-[46%] max-w-[220px] items-center justify-center rounded-2xl border border-dashed border-hg-border bg-hg-panel text-xs leading-5 text-hg-muted">
          竖屏播放区
          <br />
          在主界面选择剧集后显示
        </div>
        <div>
          <p className="text-sm text-hg-text">尚未选择剧集</p>
          <p className="mt-1 text-xs text-hg-muted">
            在主界面选择任意剧集后可进入迷你播放
          </p>
        </div>
        <button
          type="button"
          onClick={() => void setMini(false)}
          className="rounded-lg bg-hg-accent px-4 py-2 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90"
        >
          返回主界面
        </button>
      </div>
    );
  }

  const episode = episodes[episodeIndex];
  const hasPrev = episodeIndex > 0;
  const hasNext = episodeIndex + 1 < episodes.length;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="relative min-h-0 flex-1 bg-black">
        <StageVideo nativeControls className="h-full w-full bg-black object-contain" />
        {preparing ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 bg-black/55 text-xs text-white">
            <Loader2 size={18} className="animate-spin" />
            正在加载分集…
          </div>
        ) : error ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 bg-black/80 px-4 text-xs text-hg-muted">
            <p className="text-center">{error}</p>
            <button
              type="button"
              onClick={() => void retryEpisode()}
              className="flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white"
            >
              <RotateCcw size={13} />
              重试
            </button>
          </div>
        ) : !media ? (
          <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 bg-black/70 text-xs text-hg-muted">
            <Play size={22} className="opacity-50" />
            暂无播放内容
          </div>
        ) : null}
      </div>
      <div className="border-t border-hg-border bg-hg-panel/95 px-3 py-2">
        <p className="truncate text-xs font-medium text-hg-text">{meta.title}</p>
        <p className="mt-0.5 truncate text-[11px] text-hg-muted">
          第 {episodeIndex + 1} 集 / 共 {episodes.length} 集
        </p>
        <div className="mt-2 flex items-center gap-2">
          <button
            type="button"
            disabled={!hasPrev || preparing}
            onClick={() => void selectEpisode(episodeIndex - 1, 0)}
            className="flex flex-1 items-center justify-center gap-1 rounded-lg border border-hg-border bg-hg-panel-2 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-40"
          >
            <ChevronLeft size={14} />
            上一集
          </button>
          <button
            type="button"
            disabled={!hasNext || preparing}
            onClick={() => void selectEpisode(episodeIndex + 1, 0)}
            className="flex flex-1 items-center justify-center gap-1 rounded-lg border border-hg-border bg-hg-panel-2 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-40"
          >
            下一集
            <ChevronRight size={14} />
          </button>
        </div>
        {episode && (
          <p className="mt-1.5 truncate text-[10px] text-hg-muted/70">
            {episode.title}
          </p>
        )}
      </div>
    </div>
  );
}
