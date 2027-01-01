import { useState } from "react";
import { Play, Star } from "lucide-react";
import type { SeriesItem } from "../lib/api";
import {
  episodeProgressText,
  type EpisodeProgress,
} from "../lib/series";
import SeriesContextMenu from "./SeriesContextMenu";

interface SeriesCardProps {
  item: SeriesItem;
  onOpen: (item: SeriesItem) => void;
  progress?: EpisodeProgress;
}

export default function SeriesCard({ item, onOpen, progress }: SeriesCardProps) {
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);

  return (
    <>
    <button
      type="button"
      onClick={() => onOpen(item)}
      onContextMenu={(event) => {
        event.preventDefault();
        setMenu({ x: event.clientX, y: event.clientY });
      }}
      className="group flex flex-col overflow-hidden rounded-xl border border-hg-border bg-hg-panel/70 text-left transition-colors hover:border-hg-accent/60"
    >
      <div className="relative aspect-[3/4] w-full overflow-hidden bg-hg-panel-2">
        {item.cover ? (
          <img
            src={item.cover}
            alt={item.title}
            loading="lazy"
            className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
          />
        ) : (
          <div className="flex h-full w-full items-center justify-center text-hg-muted">
            <Play size={26} className="opacity-40" />
          </div>
        )}
        {item.episode_cnt > 0 && (
          <span className="absolute bottom-1.5 right-1.5 rounded bg-black/70 px-1.5 py-0.5 text-[10px] text-white/90">
            全 {item.episode_cnt} 集
          </span>
        )}
        {item.today && (
          <span className="absolute left-1.5 top-1.5 rounded bg-hg-accent px-1.5 py-0.5 text-[10px] font-medium text-white">
            今日上新
          </span>
        )}
        {progress && (
          <>
            <span className="absolute bottom-2 left-1.5 rounded bg-black/75 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
              {episodeProgressText(progress, item.episode_cnt)}
            </span>
            {progress.positionRatio > 0 && (
              <span
                className="absolute bottom-0 left-0 h-1 bg-emerald-400"
                style={{ width: `${Math.round(progress.positionRatio * 100)}%` }}
              />
            )}
          </>
        )}
      </div>
      <div className="flex flex-1 flex-col gap-1 p-2.5">
        <p className="line-clamp-2 text-sm font-medium leading-5 text-hg-text">
          {item.title}
        </p>
        {item.category.length > 0 && (
          <p className="truncate text-[11px] text-hg-muted">
            {item.category.slice(0, 3).join(" · ")}
          </p>
        )}
        {item.score && (
          <p className="flex items-center gap-1 text-[11px] text-hg-accent-2">
            <Star size={11} />
            {item.score}
          </p>
        )}
      </div>
    </button>
    {menu && (
      <SeriesContextMenu
        item={item}
        x={menu.x}
        y={menu.y}
        onClose={() => setMenu(null)}
        onOpen={() => {
          setMenu(null);
          onOpen(item);
        }}
      />
    )}
    </>
  );
}
