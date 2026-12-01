import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import type { FormEvent } from "react"
import { CalendarClock, RefreshCw, Sparkles, Trash2 } from "lucide-react"
import { useState } from "react"
import { SudoPrompt } from "@/components/sudo-prompt"
import { ConfirmDialog } from "@/components/ui/confirm-dialog"
import { errorMessage, isSudoRequired } from "@/lib/auth"
import { formValue } from "@/lib/form"
import {
  deleteEndStep,
  generateEndStep,
  listAdminEndSteps,
  updateEndStepExpiry,
} from "@/features/end-step/end-step"
import type { AdminRecapRow } from "@/features/end-step/end-step"

function defaultYear() {
  const now = new Date()
  // In January, admins most likely mean the year that just ended.
  return now.getMonth() === 0 ? now.getFullYear() - 1 : now.getFullYear()
}

function defaultExpiryFor(year: number) {
  return `${year + 1}-01-15`
}

function formatDate(iso: string) {
  return new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(new Date(iso))
}

/**
 * Admin controls for generating, refreshing, expiring, and deleting seasonal End Step
 * year-in-review snapshots.
 */
export function AdminEndStepSection() {
  const queryClient = useQueryClient()
  const [year, setYear] = useState(defaultYear)
  const [expiresAt, setExpiresAt] = useState(() => defaultExpiryFor(defaultYear()))
  const [confirmDelete, setConfirmDelete] = useState<AdminRecapRow | null>(null)

  const recaps = useQuery({
    queryKey: ["admin", "end-step"],
    queryFn: listAdminEndSteps,
  })

  const refreshQueries = () => {
    void queryClient.invalidateQueries({ queryKey: ["admin", "end-step"] })
    void queryClient.invalidateQueries({ queryKey: ["end-step"] })
  }

  const run = useMutation({
    mutationFn: (input: { year: number; expires_at?: string }) => generateEndStep(input),
    onSuccess: refreshQueries,
  })

  const expire = useMutation({
    mutationFn: (row: AdminRecapRow) => updateEndStepExpiry(row.id, { expire_now: true }),
    onSuccess: refreshQueries,
  })

  const remove = useMutation({
    mutationFn: (row: AdminRecapRow) => deleteEndStep(row.id),
    onSuccess: () => {
      setConfirmDelete(null)
      refreshQueries()
    },
  })

  const mutationError = run.error ?? expire.error ?? remove.error

  function onYearChange(nextYear: number) {
    setYear(nextYear)
    if (Number.isInteger(nextYear) && nextYear >= 2000 && nextYear <= 2100) {
      setExpiresAt(defaultExpiryFor(nextYear))
    }
  }

  function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const rawYear = Number(formValue(event.currentTarget, "end_step_year"))
    const rawExpiry = formValue(event.currentTarget, "end_step_expires_at")
    run.mutate({ year: rawYear, expires_at: rawExpiry || undefined })
  }

  return (
    <section
      className="card bg-base-200 border-base-300 border"
      aria-labelledby="end-step-admin-heading"
    >
      <div className="card-body gap-4 p-4 sm:p-5">
        <div>
          <h2 id="end-step-admin-heading" className="flex items-center gap-2 text-lg font-semibold">
            <Sparkles className="text-primary size-5" /> End Step (year in review)
          </h2>
          <p className="text-base-content/70 mt-1 text-sm">
            Generate frozen year-in-review snapshots for every playgroup (typically in December).
            Members see an End Step banner and nav link until the expiration date passes, after
            which it disappears automatically. Re-running for the same year refreshes the snapshot.
          </p>
        </div>

        <form className="grid gap-3 sm:grid-cols-[8rem_1fr_auto] sm:items-end" onSubmit={onSubmit}>
          <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium">Year</span>
            <input
              type="number"
              name="end_step_year"
              min={2000}
              max={2100}
              required
              value={year}
              onChange={(event) => onYearChange(Number(event.target.value))}
              className="input w-full tabular-nums"
              disabled={run.isPending}
            />
          </label>
          <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium">Expires after (UTC date)</span>
            <input
              type="date"
              name="end_step_expires_at"
              value={expiresAt}
              onChange={(event) => setExpiresAt(event.target.value)}
              className="input w-full"
              disabled={run.isPending}
            />
          </label>
          <button type="submit" className="btn btn-primary gap-1.5" disabled={run.isPending}>
            <RefreshCw className={`size-4 ${run.isPending ? "animate-spin" : ""}`} />
            {run.isPending ? "Generating…" : `Generate End Step ${year}`}
          </button>
        </form>

        {run.data && (
          <p className="text-success text-sm" role="status">
            Generated End Step {run.data.year} for {run.data.recaps.length} playgroup
            {run.data.recaps.length === 1 ? "" : "s"} (active through{" "}
            {formatDate(run.data.expires_at)}).
          </p>
        )}

        {mutationError && !isSudoRequired(mutationError) && (
          <p className="text-error text-sm">
            {errorMessage(mutationError, "year") ??
              errorMessage(mutationError, "expires_at") ??
              errorMessage(mutationError)}
          </p>
        )}
        <SudoPrompt
          error={mutationError}
          onSuccess={() => {
            if (run.isError && run.variables) run.mutate(run.variables)
            else if (expire.isError && expire.variables) expire.mutate(expire.variables)
            else if (remove.isError && remove.variables) remove.mutate(remove.variables)
          }}
        />

        {recaps.data && recaps.data.length > 0 && (
          <div className="border-base-300 space-y-2 border-t pt-4">
            <h3 className="text-base-content/70 text-xs font-bold tracking-wider uppercase">
              Generated snapshots
            </h3>
            <ul className="divide-base-300 border-base-300 divide-y rounded-xl border">
              {recaps.data.map((row) => (
                <li
                  key={row.id}
                  className="flex flex-col justify-between gap-3 p-3 sm:flex-row sm:items-center"
                >
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-semibold">
                        {row.playgroup_name} · {row.year}
                      </span>
                      <span
                        className={`badge badge-sm ${row.active ? "badge-success" : "badge-ghost"}`}
                      >
                        {row.active ? "Active" : "Expired"}
                      </span>
                    </div>
                    <p className="text-base-content/65 mt-0.5 text-xs">
                      {row.games_count} games · {row.players_count} players ·{" "}
                      {row.active
                        ? `expires ${formatDate(row.expires_at)}`
                        : `expired ${formatDate(row.expires_at)}`}
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {row.active && (
                      <button
                        type="button"
                        className="btn btn-ghost btn-xs gap-1"
                        disabled={expire.isPending || remove.isPending}
                        onClick={() => expire.mutate(row)}
                      >
                        <CalendarClock className="size-3.5" /> Expire now
                      </button>
                    )}
                    <button
                      type="button"
                      className="btn btn-ghost btn-xs text-error gap-1"
                      disabled={expire.isPending || remove.isPending}
                      onClick={() => setConfirmDelete(row)}
                    >
                      <Trash2 className="size-3.5" /> Delete
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>

      <ConfirmDialog
        open={confirmDelete !== null}
        onOpenChange={(open) => !open && setConfirmDelete(null)}
        title={
          confirmDelete
            ? `Delete End Step ${confirmDelete.year} for ${confirmDelete.playgroup_name}?`
            : "Delete snapshot?"
        }
        confirmLabel="Delete snapshot"
        destructive
        onConfirm={() => confirmDelete && remove.mutate(confirmDelete)}
      >
        This permanently removes the saved year-in-review snapshot. You can regenerate it later at
        any time.
      </ConfirmDialog>
    </section>
  )
}
