import { forwardRef } from "react";

export interface VideoPlayerProps {
  src?: string;
  poster?: string;
  autoPlay?: boolean;
  className?: string;
  onLoadedMetadata?: (video: HTMLVideoElement) => void;
  onTimeUpdate?: (currentTime: number, duration: number) => void;
  onEnded?: () => void;
  onError?: () => void;
}

export const VideoPlayer = forwardRef<HTMLVideoElement, VideoPlayerProps>(
  function VideoPlayer(
    {
      src,
      poster,
      autoPlay,
      className,
      onLoadedMetadata,
      onTimeUpdate,
      onEnded,
      onError,
    },
    ref,
  ) {
    return (
      <video
        ref={ref}
        src={src}
        poster={poster}
        controls
        playsInline
        autoPlay={autoPlay}
        className={className ?? "h-full w-full bg-black object-contain"}
        onLoadedMetadata={(event) => onLoadedMetadata?.(event.currentTarget)}
        onTimeUpdate={(event) => {
          const video = event.currentTarget;
          onTimeUpdate?.(video.currentTime, video.duration || 0);
        }}
        onEnded={onEnded}
        onError={onError}
      />
    );
  },
);
