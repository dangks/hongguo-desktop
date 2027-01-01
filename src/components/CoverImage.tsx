import { useState } from "react";
import clsx from "clsx";
import { Play } from "lucide-react";

interface CoverImageProps {
  src?: string;
  alt: string;
  className?: string;
  loading?: "eager" | "lazy";
  iconSize?: number;
}

export default function CoverImage({
  src,
  alt,
  className,
  loading = "lazy",
  iconSize = 20,
}: CoverImageProps) {
  const [failedSrc, setFailedSrc] = useState<string | null>(null);

  if (!src || failedSrc === src) {
    return (
      <div className="flex h-full w-full items-center justify-center text-hg-muted">
        <Play size={iconSize} className="opacity-40" />
      </div>
    );
  }

  return (
    <img
      src={src}
      alt={alt}
      loading={loading}
      referrerPolicy="no-referrer"
      onError={() => setFailedSrc(src)}
      className={clsx("h-full w-full object-cover", className)}
    />
  );
}
