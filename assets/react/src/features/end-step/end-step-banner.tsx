import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { ArrowRight, Sparkles, X } from "lucide-react"
import { useState } from "react"
import { endStepStatusQueryOptions } from "./end-step"

const dismissKey = (year: number, publishedAt: string | null) =>
  `the-gathering:end-step-dismissed:${year}:${publishedAt ?? ""}`

function isDismissed(year: number, publishedAt: string | null) {
  try {
    return window.localStorage.getItem(dismissKey(year, publishedAt)) === "1"
  } catch {
    return false
  }
}

export function EndStepBanner() {
  const status = useQuery(endStepStatusQueryOptions)
  const [dismissed, setDismissed] = useState(false)

  const data = status.data
  if (!data?.active || !data.year) return null
  if (dismissed || isDismissed(data.year, data.published_at)) return null

  const expiresDate = data.expires_at
    ? new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(new Date(data.expires_at))
    : null

  function dismiss() {
    if (!data?.year) return
    try {
      window.localStorage.setItem(dismissKey(data.year, data.published_at), "1")
    } catch {
      // Ignore storage errors in private browsing.
    }
    setDismissed(true)
  }

  return (
    <aside
      aria-label={`End Step ${data.year}`}
      className="border-primary/40 bg-base-200 relative overflow-hidden rounded-2xl border p-5 shadow-sm"
    >
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_top_right,color-mix(in_oklch,var(--color-primary)_22%,transparent),transparent_60%),radial-gradient(ellipse_at_bottom_left,color-mix(in_oklch,var(--color-accent)_18%,transparent),transparent_55%)]"
      />
      <div className="relative z-10 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div className="flex items-start gap-3.5">
          <div className="bg-primary/15 text-primary border-primary/30 grid size-11 shrink-0 place-items-center rounded-xl border">
            <Sparkles className="size-5" aria-hidden="true" />
          </div>
          <div className="min-w-0">
            <p className="text-primary text-xs font-bold tracking-[0.2em] uppercase">
              End Step {data.year}
            </p>
            <h2 className="mt-0.5 text-lg font-black tracking-tight sm:text-xl">
              {data.has_personal
                ? `Your ${data.year} year at the table is ready.`
                : `Your playgroup's ${data.year} year in review is live.`}
            </h2>
            <p className="text-base-content/70 mt-1 text-sm">
              {data.games_count ?? 0} games frozen in the chronicle
              {expiresDate ? ` · available through ${expiresDate}` : ""}.
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2 self-start sm:self-center">
          <Link to="/end-step" className="btn btn-primary btn-sm gap-1.5">
            Open End Step
            <ArrowRight className="size-4" aria-hidden="true" />
          </Link>
          <button
            type="button"
            className="btn btn-ghost btn-sm btn-square"
            aria-label="Dismiss End Step banner"
            onClick={dismiss}
          >
            <X className="size-4" />
          </button>
        </div>
      </div>
    </aside>
  )
}
