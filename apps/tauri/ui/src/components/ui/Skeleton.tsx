interface SkeletonProps {
  className?: string;
}

export function Skeleton({ className = "h-4 w-full" }: SkeletonProps) {
  return (
    <div
      aria-hidden="true"
      className={`animate-pulse rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] ${className}`}
    />
  );
}

export function ScreenSkeleton({ rows = 4 }: { rows?: number }) {
  return (
    <div className="space-y-4" role="status" aria-label="Loading telemetry">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <Skeleton className="h-36 w-full rounded-[var(--radius-lg)]" />
        <Skeleton className="h-36 w-full rounded-[var(--radius-lg)]" />
        <Skeleton className="h-36 w-full rounded-[var(--radius-lg)]" />
      </div>
      <div className="card-surface p-5 space-y-3">
        {Array.from({ length: rows }, (_, i) => (
          <Skeleton key={i} className="h-10 w-full" />
        ))}
      </div>
    </div>
  );
}
