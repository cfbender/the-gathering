import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import {
  ChevronLeft,
  ChevronRight,
  Clock3,
  Crown,
  Download,
  Flame,
  Gamepad2,
  Palette,
  RotateCcw,
  Share2,
  Sparkles,
  Swords,
  TrendingUp,
  Trophy,
  Users,
} from "lucide-react"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { EmptyPanel } from "@/components/app-shell"
import { CardArtBackground } from "@/components/card-art-background"
import { CommanderArt } from "@/components/commander-art"
import { GameChangerBadge } from "@/components/game-changer-badge"
import { ColorIdentity, ManaSymbol } from "@/components/mana-symbols"
import { PlayerAvatar } from "@/components/player-avatar"
import { EloChart } from "@/components/stats/elo-chart"
import { SatisfactionBadge } from "@/features/satisfaction/satisfaction"
import { ApiError } from "@/lib/api"
import { cn } from "@/lib/cn"
import {
  endStepCardUrl,
  getEndStepRecap,
  type PlayerRecap,
  type PlaygroupRecap,
  type RecapPayload,
} from "./end-step"

interface SlideSpec {
  id: string
  label: string
  render: () => React.ReactNode
}

function formatHours(minutes: number) {
  const hours = Math.floor(minutes / 60)
  const remainder = minutes % 60
  if (hours === 0) return `${remainder}m`
  if (remainder === 0) return `${hours}h`
  return `${hours}h ${remainder}m`
}

function formatShortDate(iso: string) {
  return new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(new Date(iso))
}

function buildSlides(payload: RecapPayload, cardUrl: string): SlideSpec[] {
  const slides: SlideSpec[] = []
  const { year, playgroup, player } = payload

  if (player) {
    // 1. Opening Number
    slides.push({
      id: "opening",
      label: "The Opening Number",
      render: () => (
        <OpeningSlide year={year} player={player} playgroupName={payload.playgroup_name} />
      ),
    })

    // 2. Signature Commander
    if (player.signature_deck) {
      slides.push({
        id: "commander",
        label: "Signature Commander",
        render: () => <CommanderSlide player={player} />,
      })
    }

    // 3. Color Identity
    if (player.color_exposure.some((c) => c.games > 0)) {
      slides.push({
        id: "colors",
        label: "Color Identity",
        render: () => <ColorSlide player={player} />,
      })
    }

    // 4. How You Win & Lose + MVP
    if (
      player.win_conditions.length > 0 ||
      player.loss_conditions.length > 0 ||
      player.mvp_cards.length > 0
    ) {
      slides.push({
        id: "outcomes",
        label: "Wins, Losses & MVP",
        render: () => <OutcomesSlide player={player} />,
      })
    }

    // 5. Elo Arc
    if (player.elo && player.elo.history.length >= 2) {
      slides.push({
        id: "elo",
        label: "The Elo Arc",
        render: () => <EloSlide player={player} />,
      })
    }

    // 6. Table Politics
    const p = player.politics
    if (
      p.nemesis ||
      p.favorite_victim ||
      p.table_buddy ||
      p.nemesis_commander ||
      p.total_kills > 0
    ) {
      slides.push({
        id: "politics",
        label: "Table Politics",
        render: () => <PoliticsSlide player={player} />,
      })
    }

    // 7. Salt Report
    if (player.salt) {
      slides.push({
        id: "salt",
        label: "The Salt Report",
        render: () => <SaltSlide player={player} />,
      })
    }

    // 8. Seat, Pace & Archetype
    slides.push({
      id: "pace",
      label: "Table Archetype",
      render: () => <PaceArchetypeSlide player={player} />,
    })
  }

  // 9. Playgroup Highlights
  slides.push({
    id: "playgroup",
    label: "Playgroup Highlights",
    render: () => (
      <PlaygroupSlide year={year} playgroupName={payload.playgroup_name} playgroup={playgroup} />
    ),
  })

  // 10. Shareable Summary Card
  slides.push({
    id: "share",
    label: "Share Card",
    render: () => (
      <ShareSlide
        year={year}
        playerName={player?.player_name ?? payload.playgroup_name}
        cardUrl={cardUrl}
      />
    ),
  })

  return slides
}

export function EndStepPage() {
  const [selectedPlayerId, setSelectedPlayerId] = useState<number | undefined>(undefined)
  const [slideIndex, setSlideIndex] = useState(0)
  const touchStartX = useRef<number | null>(null)

  const recap = useQuery({
    queryKey: ["end-step", "recap", selectedPlayerId ?? "me"],
    queryFn: () => getEndStepRecap(selectedPlayerId),
    retry: (failureCount, error) =>
      !(error instanceof ApiError && error.status === 404) && failureCount < 1,
  })

  const payload = recap.data
  const cardUrl = endStepCardUrl(selectedPlayerId)
  const slides = useMemo(() => (payload ? buildSlides(payload, cardUrl) : []), [payload, cardUrl])
  const safeIndex = Math.min(slideIndex, Math.max(0, slides.length - 1))

  const goNext = useCallback(() => {
    setSlideIndex((current) => Math.min(slides.length - 1, current + 1))
  }, [slides.length])

  const goPrev = useCallback(() => {
    setSlideIndex((current) => Math.max(0, current - 1))
  }, [])

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.target instanceof HTMLInputElement || event.target instanceof HTMLSelectElement) {
        return
      }
      if (event.key === "ArrowRight" || event.key === " ") {
        event.preventDefault()
        goNext()
      } else if (event.key === "ArrowLeft") {
        event.preventDefault()
        goPrev()
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [goNext, goPrev])

  if (recap.isPending) {
    return (
      <div className="grid min-h-80 place-items-center">
        <span className="loading loading-spinner loading-lg" />
      </div>
    )
  }

  if (recap.error instanceof ApiError && recap.error.status === 404) {
    return (
      <div className="mx-auto max-w-xl">
        <EmptyPanel
          title="End Step is not active right now"
          description="Your playgroup's year-in-review appears in December when an administrator generates it and fades away in January."
          icon={<Sparkles className="size-10" aria-hidden="true" />}
          action={
            <Link to="/" className="btn btn-primary">
              Back to dashboard
            </Link>
          }
        />
      </div>
    )
  }

  if (recap.isError || !payload) {
    return <div className="alert alert-error">Could not load End Step right now.</div>
  }

  const currentSlide = slides[safeIndex]
  const expiresLabel = formatShortDate(payload.expires_at)

  function switchPlayer(raw: string) {
    const next = raw ? Number(raw) : undefined
    setSelectedPlayerId(next)
    setSlideIndex(0)
  }

  return (
    <div className="mx-auto flex max-w-4xl flex-col gap-5">
      {/* Top chrome: title, player switcher, expiry */}
      <header className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <p className="text-primary flex items-center gap-1.5 text-xs font-bold tracking-[0.2em] uppercase">
            <Sparkles className="size-3.5" aria-hidden="true" />
            End Step {payload.year} · {payload.playgroup_name}
          </p>
          <h1 className="mt-1 text-2xl font-black tracking-tight sm:text-3xl">
            {payload.player
              ? `${payload.player.player_name}'s Year at the Table`
              : `${payload.playgroup_name}'s Year at the Table`}
          </h1>
          <p className="text-base-content/60 mt-0.5 text-xs">
            Frozen snapshot · available through {expiresLabel}
          </p>
        </div>

        {payload.players.length > 0 && (
          <label className="flex items-center gap-2 text-sm">
            <span className="text-base-content/65 font-medium">Viewing</span>
            <select
              aria-label="Choose player recap"
              className="select select-sm min-w-44"
              value={payload.player?.player_id ?? ""}
              onChange={(event) => switchPlayer(event.target.value)}
            >
              {!payload.player && <option value="">Playgroup highlights</option>}
              {payload.players.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.name} ({option.games} {option.games === 1 ? "game" : "games"})
                </option>
              ))}
            </select>
          </label>
        )}
      </header>

      {/* Progress segments (Spotify Wrapped style) */}
      <nav
        aria-label="End Step slides"
        className="grid gap-1.5"
        style={{ gridTemplateColumns: `repeat(${slides.length}, minmax(0, 1fr))` }}
      >
        {slides.map((slide, index) => (
          <button
            key={slide.id}
            type="button"
            aria-label={`${index + 1}. ${slide.label}`}
            aria-current={index === safeIndex ? "step" : undefined}
            title={slide.label}
            onClick={() => setSlideIndex(index)}
            className="group py-2 focus:outline-none"
          >
            <span
              className={cn(
                "block h-1.5 w-full rounded-full transition-colors",
                index < safeIndex
                  ? "bg-primary/70 group-hover:bg-primary"
                  : index === safeIndex
                    ? "bg-primary"
                    : "bg-base-300 group-hover:bg-base-content/35",
              )}
            />
          </button>
        ))}
      </nav>

      {/* Active Story Card */}
      <div
        className="card border-base-300 bg-base-200 relative min-h-[29rem] overflow-hidden border shadow-lg sm:min-h-[32rem]"
        onTouchStart={(event) => {
          touchStartX.current = event.touches[0]?.clientX ?? null
        }}
        onTouchEnd={(event) => {
          const start = touchStartX.current
          const end = event.changedTouches[0]?.clientX
          touchStartX.current = null
          if (start === null || end === undefined) return
          const delta = start - end
          if (delta > 45) goNext()
          else if (delta < -45) goPrev()
        }}
      >
        <div className="card-body relative z-10 flex flex-1 flex-col justify-between p-6 sm:p-8">
          {currentSlide?.render()}
        </div>
      </div>

      {/* Navigation bar */}
      <footer className="flex items-center justify-between gap-3">
        <button
          type="button"
          className="btn btn-outline btn-sm gap-1.5"
          disabled={safeIndex === 0}
          onClick={goPrev}
        >
          <ChevronLeft className="size-4" /> Previous
        </button>

        <div className="text-center">
          <p className="text-sm font-semibold">{currentSlide?.label}</p>
          <p className="text-base-content/55 text-xs tabular-nums">
            Slide {safeIndex + 1} of {slides.length}
          </p>
        </div>

        <button
          type="button"
          className="btn btn-primary btn-sm gap-1.5"
          disabled={safeIndex === slides.length - 1}
          onClick={goNext}
        >
          Next <ChevronRight className="size-4" />
        </button>
      </footer>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 1: The Opening Number                                                */
/* -------------------------------------------------------------------------- */

function OpeningSlide({
  year,
  player,
  playgroupName,
}: {
  year: number
  player: PlayerRecap
  playgroupName: string
}) {
  const maxMonth = Math.max(1, ...player.games_by_month.map((m) => m.games))
  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div>
        <span className="badge badge-primary badge-outline mb-3 uppercase">
          Chapter 01 · {year} in {playgroupName}
        </span>
        <div className="flex flex-wrap items-baseline gap-4">
          <span className="text-primary text-6xl font-black tracking-tight tabular-nums sm:text-7xl">
            {player.record.games}
          </span>
          <div>
            <p className="text-2xl font-black tracking-tight sm:text-3xl">
              {player.record.games === 1 ? "game shuffled up." : "games shuffled up."}
            </p>
            <p className="text-base-content/70 mt-1 text-base">
              {player.record.wins}W–{player.record.losses}L
              {player.record.draws > 0 ? `–${player.record.draws}D` : ""} ·{" "}
              <strong className="text-secondary">{player.record.win_rate}% win rate</strong>
            </p>
          </div>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <MiniStat
          icon={<Clock3 className="size-4" />}
          label="Time at table"
          value={player.total_minutes > 0 ? formatHours(player.total_minutes) : "—"}
          detail={player.timed_games > 0 ? `${player.timed_games} timed games` : "unrecorded"}
        />
        <MiniStat
          icon={<RotateCcw className="size-4" />}
          label="Total turns"
          value={player.total_turns > 0 ? player.total_turns.toLocaleString() : "—"}
          detail={player.turn_games > 0 ? `${player.turn_games} games tracked` : "unrecorded"}
        />
        <MiniStat
          icon={<Flame className="text-accent size-4" />}
          label="Best win streak"
          value={player.longest_win_streak}
          detail={`${player.game_nights} game night${player.game_nights === 1 ? "" : "s"}`}
        />
        <MiniStat
          icon={<Gamepad2 className="size-4" />}
          label="Busiest month"
          value={player.busiest_month?.label ?? "—"}
          detail={
            player.busiest_month
              ? `${player.busiest_month.games} game${player.busiest_month.games === 1 ? "" : "s"}`
              : "—"
          }
        />
      </div>

      {player.games_by_month.length > 1 && (
        <div>
          <p className="text-base-content/60 mb-2 text-xs font-bold tracking-wider uppercase">
            Games by month
          </p>
          <div className="flex h-20 items-end gap-1.5">
            {player.games_by_month.map((m) => (
              <div key={m.month} className="flex flex-1 flex-col items-center gap-1">
                <span className="text-base-content/65 text-[11px] font-semibold tabular-nums">
                  {m.games}
                </span>
                <div
                  className="bg-primary/80 w-full rounded-t"
                  style={{ height: `${Math.max(12, (m.games / maxMonth) * 48)}px` }}
                />
                <span className="text-base-content/55 text-[10px] font-medium">
                  {m.label.slice(0, 3)}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 2: Signature Commander                                               */
/* -------------------------------------------------------------------------- */

function CommanderSlide({ player }: { player: PlayerRecap }) {
  const sig = player.signature_deck
  if (!sig) return null
  const runnersUp = player.top_decks.slice(1)

  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div className="border-base-300 bg-base-300/40 relative overflow-hidden rounded-2xl border p-6">
        <CardArtBackground imageUrl={sig.art_crop_url} partnerImageUrl={sig.partner_art_crop_url} />
        <div className="relative z-10 flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <span className="badge badge-accent text-xs font-bold uppercase">
              Signature Commander
            </span>
            {sig.built_this_year && (
              <span className="badge badge-secondary badge-outline text-xs font-bold uppercase">
                Built this year
              </span>
            )}
            {sig.game_changer && <GameChangerBadge />}
          </div>
          <div>
            <h2 className="text-3xl font-black tracking-tight sm:text-4xl">
              {sig.commander_name}
              {sig.partner_name ? ` / ${sig.partner_name}` : ""}
            </h2>
            <p className="text-base-content/80 mt-1 flex flex-wrap items-center gap-2 text-base font-medium">
              <span>{sig.name}</span>
              <ColorIdentity colors={sig.color_identity} />
            </p>
          </div>
          <div className="mt-2 flex flex-wrap items-baseline gap-6 tabular-nums">
            <div>
              <span className="text-3xl font-black">{sig.record.games}</span>
              <span className="text-base-content/75 ml-1.5 text-sm">
                {sig.record.games === 1 ? "game" : "games"}
              </span>
            </div>
            <div>
              <span className="text-secondary text-3xl font-black">{sig.record.win_rate}%</span>
              <span className="text-base-content/75 ml-1.5 text-sm">
                ({sig.record.wins}W–{sig.record.losses}L)
              </span>
            </div>
          </div>
        </div>
      </div>

      <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end">
        {runnersUp.length > 0 ? (
          <div>
            <p className="text-base-content/60 mb-2 text-xs font-bold tracking-wider uppercase">
              Also in the rotation
            </p>
            <div className="grid gap-2 sm:grid-cols-2">
              {runnersUp.map((deck) => (
                <div
                  key={deck.id}
                  className="bg-base-100/70 border-base-300 flex items-center gap-3 rounded-xl border p-2.5"
                >
                  <div className="bg-base-300 relative grid size-11 shrink-0 place-items-center overflow-hidden rounded-lg">
                    <Crown className="text-base-content/35 size-5" aria-hidden="true" />
                    <CommanderArt
                      imageUrl={deck.art_crop_url}
                      partnerImageUrl={deck.partner_art_crop_url}
                    />
                  </div>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-bold">{deck.commander_name}</p>
                    <p className="text-base-content/65 truncate text-xs">
                      {deck.record.games} games · {deck.record.win_rate}% WR
                    </p>
                  </div>
                </div>
              ))}
            </div>
          </div>
        ) : (
          <p className="text-base-content/70 text-sm">One loyal deck carried your whole year.</p>
        )}

        <div className="bg-base-100/60 border-base-300 rounded-xl border px-4 py-3 text-right">
          <p className="text-2xl font-black tabular-nums">{player.distinct_commanders}</p>
          <p className="text-base-content/65 text-xs">
            distinct commander{player.distinct_commanders === 1 ? "" : "s"}
          </p>
        </div>
      </div>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 3: Your Color Identity                                               */
/* -------------------------------------------------------------------------- */

function ColorSlide({ player }: { player: PlayerRecap }) {
  const sig = player.signature_identity
  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div>
        <span className="badge badge-primary badge-outline mb-3 uppercase">
          <Palette className="size-3.5" /> Your Color Identity
        </span>
        <div className="flex flex-wrap items-center gap-3">
          <h2 className="text-3xl font-black tracking-tight sm:text-4xl">
            {sig ? sig.name : "Across the pie"}
          </h2>
          {sig?.id && <ColorIdentity colors={sig.id} className="text-2xl" />}
        </div>
        {sig && (
          <p className="text-base-content/70 mt-1 text-base">
            Your signature mana base: {sig.games} game{sig.games === 1 ? "" : "s"} at{" "}
            <strong className="text-secondary">{sig.win_rate}% win rate</strong>.
          </p>
        )}
      </div>

      <div className="grid gap-3">
        {player.color_exposure.map((color) => (
          <div key={color.id} className="grid grid-cols-[6.5rem_1fr_5.5rem] items-center gap-3">
            <span className="flex items-center gap-2 text-sm font-semibold">
              <ManaSymbol symbol={color.id} className="m-0 translate-y-0" />
              {color.name}
            </span>
            <div className="bg-base-300 h-3 overflow-hidden rounded-full">
              <div
                className="bg-primary h-full rounded-full transition-all"
                style={{ width: `${Math.max(color.games > 0 ? 4 : 0, color.share)}%` }}
              />
            </div>
            <span className="text-right text-xs font-semibold tabular-nums">
              {color.share}% · {color.win_rate}% WR
            </span>
          </div>
        ))}
      </div>

      <div className="flex flex-wrap gap-3 text-sm">
        {player.untouched_colors.length > 0 && (
          <div className="bg-base-100/70 border-base-300 flex-1 rounded-xl border p-3">
            <p className="text-base-content/60 text-xs font-bold uppercase">Never touched</p>
            <p className="mt-0.5 font-semibold">{player.untouched_colors.join(", ")}</p>
          </div>
        )}
        {player.cursed_color && (
          <div className="bg-base-100/70 border-base-300 flex-1 rounded-xl border p-3">
            <p className="text-base-content/60 text-xs font-bold uppercase">Roughest color</p>
            <p className="mt-0.5 font-semibold">
              {player.cursed_color.name} ({player.cursed_color.win_rate}% across{" "}
              {player.cursed_color.games} games)
            </p>
          </div>
        )}
      </div>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 4: How You Win & Lose + MVP Card                                     */
/* -------------------------------------------------------------------------- */

function OutcomesSlide({ player }: { player: PlayerRecap }) {
  const topWin = player.win_conditions[0]
  const topLoss = player.loss_conditions[0]
  const topMvp = player.mvp_cards[0]

  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div>
        <span className="badge badge-primary badge-outline mb-3 uppercase">
          <Trophy className="size-3.5" /> How Games Ended
        </span>
        <h2 className="text-3xl font-black tracking-tight sm:text-4xl">
          {topWin ? `Closed out with ${topWin.label}.` : "Your signature cards & finishes."}
        </h2>
      </div>

      <div className="grid gap-4 md:grid-cols-2">
        <div className="bg-base-100/70 border-base-300 rounded-xl border p-4">
          <p className="text-secondary text-xs font-bold tracking-wider uppercase">How you won</p>
          {player.win_conditions.length === 0 ? (
            <p className="text-base-content/60 mt-2 text-sm">No win conditions recorded.</p>
          ) : (
            <ul className="mt-3 space-y-2 text-sm">
              {player.win_conditions.slice(0, 4).map((c) => (
                <li key={c.condition} className="flex items-center justify-between gap-2">
                  <span className="font-medium">{c.label}</span>
                  <span className="badge badge-secondary badge-outline badge-sm tabular-nums">
                    {c.games}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="bg-base-100/70 border-base-300 rounded-xl border p-4">
          <p className="text-error text-xs font-bold tracking-wider uppercase">
            What ended your runs
          </p>
          {player.loss_conditions.length === 0 ? (
            <p className="text-base-content/60 mt-2 text-sm">No loss conditions recorded.</p>
          ) : (
            <ul className="mt-3 space-y-2 text-sm">
              {player.loss_conditions.slice(0, 4).map((c) => (
                <li key={c.condition} className="flex items-center justify-between gap-2">
                  <span className="font-medium">{c.label}</span>
                  <span className="badge badge-outline badge-sm tabular-nums">{c.games}</span>
                </li>
              ))}
            </ul>
          )}
          {topLoss && (
            <p className="text-base-content/60 mt-3 text-xs">
              Most common downfall: {topLoss.label} ({topLoss.games}×).
            </p>
          )}
        </div>
      </div>

      {topMvp && (
        <div className="bg-base-100/80 border-accent/40 flex items-center gap-4 rounded-xl border p-4">
          {topMvp.art_crop_url && (
            <img
              src={topMvp.art_crop_url}
              alt={topMvp.name}
              className="size-16 shrink-0 rounded-lg object-cover"
            />
          )}
          <div className="min-w-0 flex-1">
            <p className="text-accent text-xs font-bold tracking-wider uppercase">
              MVP Card of the Year
            </p>
            <p className="mt-0.5 flex flex-wrap items-center gap-2 text-lg font-black">
              <span className="truncate">{topMvp.name}</span>
              {topMvp.game_changer && <GameChangerBadge />}
            </p>
            <p className="text-base-content/70 text-xs">
              Named MVP {topMvp.mentions} time{topMvp.mentions === 1 ? "" : "s"}
              {player.mvp_cards.length > 1
                ? ` · also featured: ${player.mvp_cards
                    .slice(1, 3)
                    .map((c) => c.name)
                    .join(", ")}`
                : ""}
            </p>
          </div>
        </div>
      )}
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 5: The Elo Arc                                                       */
/* -------------------------------------------------------------------------- */

function EloSlide({ player }: { player: PlayerRecap }) {
  const elo = player.elo
  if (!elo) return null
  const deltaSign = elo.delta >= 0 ? "+" : ""

  return (
    <div className="flex flex-1 flex-col justify-between gap-5">
      <div>
        <span className="badge badge-primary badge-outline mb-3 uppercase">
          <TrendingUp className="size-3.5" /> The Elo Arc
        </span>
        <div className="flex flex-wrap items-baseline gap-4">
          <span className="text-5xl font-black tracking-tight tabular-nums">{elo.end}</span>
          <span
            className={cn(
              "text-2xl font-black tabular-nums",
              elo.delta >= 0 ? "text-secondary" : "text-error",
            )}
          >
            {deltaSign}
            {elo.delta}
          </span>
          {elo.rank && (
            <span className="badge badge-accent badge-outline">
              Rank #{elo.rank} of {elo.ranked_players}
            </span>
          )}
        </div>
        <p className="text-base-content/70 mt-1 text-sm">
          Opened the year at {elo.start}, peaked at <strong>{elo.peak}</strong>
          {elo.peak_date ? ` (${elo.peak_date})` : ""}, low of {elo.low}.
        </p>
      </div>

      <div className="bg-base-100/60 border-base-300 flex min-h-56 flex-1 flex-col rounded-xl border p-4">
        <EloChart
          showLegend={false}
          series={[
            {
              id: player.player_id,
              name: player.player_name,
              rating: elo.end,
              start: elo.start,
              history: elo.history,
            },
          ]}
        />
      </div>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 6: Table Politics                                                    */
/* -------------------------------------------------------------------------- */

function PoliticsSlide({ player }: { player: PlayerRecap }) {
  const p = player.politics
  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div>
        <span className="badge badge-primary badge-outline mb-3 uppercase">
          <Swords className="size-3.5" /> Table Politics
        </span>
        <h2 className="text-3xl font-black tracking-tight sm:text-4xl">
          Allies, targets, and grudges.
        </h2>
        {p.total_kills > 0 && (
          <p className="text-base-content/70 mt-1 text-base">
            You racked up <strong>{p.total_kills} eliminations</strong> across {p.kill_games}{" "}
            tracked games.
          </p>
        )}
      </div>

      <div className="grid gap-3 sm:grid-cols-3">
        {p.nemesis && (
          <RivalTile
            eyebrow="Your Nemesis"
            tone="text-error"
            name={p.nemesis.name}
            avatarUrl={p.nemesis.avatar_url}
            detail={
              p.nemesis.killed_by > 0
                ? `Knocked you out ${p.nemesis.killed_by}× · won ${p.nemesis.losses} of ${p.nemesis.games}`
                : `Beat you ${p.nemesis.losses}× in ${p.nemesis.games} shared pods`
            }
          />
        )}
        {p.favorite_victim && (
          <RivalTile
            eyebrow="Favorite Target"
            tone="text-secondary"
            name={p.favorite_victim.name}
            avatarUrl={p.favorite_victim.avatar_url}
            detail={`You knocked them out ${p.favorite_victim.kills}× (${p.favorite_victim.wins} wins)`}
          />
        )}
        {p.table_buddy && (
          <RivalTile
            eyebrow="Table Buddy"
            tone="text-accent"
            name={p.table_buddy.name}
            avatarUrl={p.table_buddy.avatar_url}
            detail={`Shared ${p.table_buddy.games} pods together`}
          />
        )}
      </div>

      {p.nemesis_commander && (
        <div className="bg-base-100/75 border-base-300 flex items-center gap-4 rounded-xl border p-4">
          {p.nemesis_commander.art_crop_url && (
            <img
              src={p.nemesis_commander.art_crop_url}
              alt={p.nemesis_commander.name}
              className="size-16 shrink-0 rounded-lg object-cover"
            />
          )}
          <div className="min-w-0 flex-1">
            <p className="text-error text-xs font-bold tracking-wider uppercase">
              Public Enemy Commander
            </p>
            <p className="mt-0.5 truncate text-lg font-black">{p.nemesis_commander.name}</p>
            <p className="text-base-content/70 text-xs">
              Beat you {p.nemesis_commander.beat_me}× across {p.nemesis_commander.faced} meetings
              (you won {p.nemesis_commander.beaten}×).
            </p>
          </div>
        </div>
      )}
    </div>
  )
}

function RivalTile({
  eyebrow,
  tone,
  name,
  avatarUrl,
  detail,
}: {
  eyebrow: string
  tone: string
  name: string
  avatarUrl: string | null
  detail: string
}) {
  return (
    <div className="bg-base-100/70 border-base-300 flex flex-col gap-2 rounded-xl border p-4">
      <p className={cn("text-xs font-bold tracking-wider uppercase", tone)}>{eyebrow}</p>
      <div className="flex items-center gap-2.5">
        <PlayerAvatar name={name} avatarUrl={avatarUrl} size="sm" />
        <p className="truncate text-lg font-black">{name}</p>
      </div>
      <p className="text-base-content/70 text-xs">{detail}</p>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 7: The Salt Report                                                   */
/* -------------------------------------------------------------------------- */

function SaltSlide({ player }: { player: PlayerRecap }) {
  const salt = player.salt
  if (!salt) return null
  const delta =
    salt.opponent_average !== null && salt.playgroup_average !== null
      ? Number((salt.opponent_average - salt.playgroup_average).toFixed(2))
      : null

  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div>
        <span className="badge badge-primary badge-outline mb-3 uppercase">The Salt Report</span>
        <h2 className="text-3xl font-black tracking-tight sm:text-4xl">
          {delta !== null && delta >= 0.15
            ? "Good vibes followed your seat."
            : delta !== null && delta <= -0.15
              ? "You brought the spice to the pod."
              : "Steady table vibes all year."}
        </h2>
        {delta !== null && (
          <p className="text-base-content/70 mt-1 text-sm">
            Opponents averaged <strong>{salt.opponent_average}/5</strong> at your tables vs.{" "}
            {salt.playgroup_average}/5 pod-wide ({delta >= 0 ? "+" : ""}
            {delta}).
          </p>
        )}
      </div>

      <div className="grid gap-3 sm:grid-cols-2">
        <div className="bg-base-100/70 border-base-300 rounded-xl border p-4">
          <p className="text-base-content/60 text-xs font-bold uppercase">Your own ratings</p>
          <div className="mt-2">
            {salt.my_average !== null ? (
              <SatisfactionBadge average value={salt.my_average} ratings={salt.my_ratings} />
            ) : (
              <span className="text-base-content/55 text-sm">None submitted</span>
            )}
          </div>
          <p className="text-base-content/60 mt-1 text-xs">{salt.my_ratings} games rated</p>
        </div>

        <div className="bg-base-100/70 border-base-300 rounded-xl border p-4">
          <p className="text-base-content/60 text-xs font-bold uppercase">
            Opponents at your table
          </p>
          <div className="mt-2">
            {salt.opponent_average !== null ? (
              <SatisfactionBadge
                average
                value={salt.opponent_average}
                ratings={salt.opponent_ratings}
              />
            ) : (
              <span className="text-base-content/55 text-sm">None submitted</span>
            )}
          </div>
          <p className="text-base-content/60 mt-1 text-xs">
            {salt.opponent_ratings} opponent ratings
          </p>
        </div>
      </div>

      <div className="grid gap-3 sm:grid-cols-2">
        {salt.best_vibe_game && (
          <div className="bg-base-100/70 border-secondary/35 rounded-xl border p-4">
            <p className="text-secondary text-xs font-bold uppercase">Raddest night</p>
            <p className="mt-1 font-bold">
              {formatShortDate(salt.best_vibe_game.played_at)} ·{" "}
              {salt.best_vibe_game.average_satisfaction}/5
            </p>
            <p className="text-base-content/65 text-xs">
              {salt.best_vibe_game.commander_name
                ? `Piloting ${salt.best_vibe_game.commander_name}`
                : `${salt.best_vibe_game.players}-player pod`}
            </p>
          </div>
        )}
        {salt.saltiest_game && (
          <div className="bg-base-100/70 border-error/35 rounded-xl border p-4">
            <p className="text-error text-xs font-bold uppercase">Saltiest survival</p>
            <p className="mt-1 font-bold">
              {formatShortDate(salt.saltiest_game.played_at)} ·{" "}
              {salt.saltiest_game.average_satisfaction}/5
            </p>
            <p className="text-base-content/65 text-xs">
              {salt.saltiest_game.winner_name
                ? `Won by ${salt.saltiest_game.winner_name}`
                : `${salt.saltiest_game.players}-player pod`}
            </p>
          </div>
        )}
      </div>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 8: Seat, Pace & Archetype                                            */
/* -------------------------------------------------------------------------- */

function PaceArchetypeSlide({ player }: { player: PlayerRecap }) {
  const { pace, archetype } = player
  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div className="border-accent/40 bg-base-100/80 rounded-2xl border p-6 text-center">
        <p className="text-accent text-xs font-bold tracking-[0.25em] uppercase">
          Your Table Archetype
        </p>
        <h2 className="mt-2 text-3xl font-black tracking-tight sm:text-5xl">{archetype.title}</h2>
        <p className="text-base-content/80 mx-auto mt-2 max-w-xl text-base">{archetype.tagline}</p>
        <span className="badge badge-accent badge-outline mt-4">{archetype.reason}</span>
      </div>

      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <MiniStat
          label="Favorite seat"
          value={pace.favorite_seat ? `Seat ${pace.favorite_seat.seat}` : "—"}
          detail={pace.favorite_seat ? `${pace.favorite_seat.games} games` : "unrecorded"}
        />
        <MiniStat
          label="Best seat"
          value={pace.best_seat ? `Seat ${pace.best_seat.seat}` : "—"}
          detail={pace.best_seat ? `${pace.best_seat.win_rate}% win rate` : "unrecorded"}
        />
        <MiniStat
          label="Fastest win"
          value={pace.fastest_win?.duration_minutes ? `${pace.fastest_win.duration_minutes}m` : "—"}
          detail={pace.fastest_win?.turns ? `${pace.fastest_win.turns} turns` : "speedrun"}
        />
        <MiniStat
          label="Longest marathon"
          value={
            pace.longest_game?.duration_minutes
              ? formatHours(pace.longest_game.duration_minutes)
              : "—"
          }
          detail={pace.longest_game?.turns ? `${pace.longest_game.turns} turns` : "grind"}
        />
      </div>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 9: Playgroup Highlights                                              */
/* -------------------------------------------------------------------------- */

function PlaygroupSlide({
  year,
  playgroupName,
  playgroup,
}: {
  year: number
  playgroupName: string
  playgroup: PlaygroupRecap
}) {
  return (
    <div className="flex flex-1 flex-col justify-between gap-6">
      <div>
        <span className="badge badge-primary badge-outline mb-3 uppercase">
          <Users className="size-3.5" /> Pod-Wide · {playgroupName}
        </span>
        <h2 className="text-3xl font-black tracking-tight sm:text-4xl">
          {playgroup.games_count} games in {year} across {playgroup.active_players} players.
        </h2>
        <p className="text-base-content/70 mt-1 text-base">
          {playgroup.distinct_commanders} distinct commanders hit the battlefield
          {playgroup.total_minutes > 0 ? ` · ${formatHours(playgroup.total_minutes)} logged` : ""}.
        </p>
      </div>

      <div className="grid gap-3 sm:grid-cols-2">
        {playgroup.top_commander && (
          <div className="bg-base-100/75 border-base-300 flex items-center gap-3.5 rounded-xl border p-4">
            {playgroup.top_commander.art_crop_url && (
              <img
                src={playgroup.top_commander.art_crop_url}
                alt={playgroup.top_commander.name}
                className="size-14 shrink-0 rounded-lg object-cover"
              />
            )}
            <div className="min-w-0">
              <p className="text-primary text-xs font-bold uppercase">Pod&apos;s top commander</p>
              <p className="truncate font-black">{playgroup.top_commander.name}</p>
              <p className="text-base-content/65 text-xs">
                {playgroup.top_commander.games} games · {playgroup.top_commander.win_rate}% WR
              </p>
            </div>
          </div>
        )}

        {playgroup.biggest_climber && (
          <div className="bg-base-100/75 border-base-300 rounded-xl border p-4">
            <p className="text-secondary text-xs font-bold uppercase">Biggest Elo climb</p>
            <p className="mt-0.5 text-lg font-black">{playgroup.biggest_climber.name}</p>
            <p className="text-base-content/70 text-xs tabular-nums">
              +{playgroup.biggest_climber.delta} Elo ({playgroup.biggest_climber.start} →{" "}
              {playgroup.biggest_climber.end})
            </p>
          </div>
        )}

        {playgroup.top_winner && (
          <div className="bg-base-100/75 border-base-300 rounded-xl border p-4">
            <p className="text-accent flex items-center gap-1 text-xs font-bold uppercase">
              <Crown className="size-3.5" /> Top win rate
            </p>
            <p className="mt-0.5 text-lg font-black">{playgroup.top_winner.name}</p>
            <p className="text-base-content/70 text-xs tabular-nums">
              {playgroup.top_winner.record.win_rate}% ({playgroup.top_winner.record.wins}W in{" "}
              {playgroup.top_winner.record.games} games)
            </p>
          </div>
        )}

        {playgroup.saltiest_game ? (
          <div className="bg-base-100/75 border-base-300 rounded-xl border p-4">
            <p className="text-error text-xs font-bold uppercase">Saltiest game of {year}</p>
            <p className="mt-0.5 text-lg font-black">
              {playgroup.saltiest_game.average_satisfaction}/5 on{" "}
              {formatShortDate(playgroup.saltiest_game.played_at)}
            </p>
            <p className="text-base-content/70 text-xs">
              {playgroup.saltiest_game.winner_name
                ? `Won by ${playgroup.saltiest_game.winner_name}`
                : `${playgroup.saltiest_game.players} players`}
            </p>
          </div>
        ) : (
          playgroup.ironman && (
            <div className="bg-base-100/75 border-base-300 rounded-xl border p-4">
              <p className="text-base-content/65 text-xs font-bold uppercase">Most games played</p>
              <p className="mt-0.5 text-lg font-black">{playgroup.ironman.name}</p>
              <p className="text-base-content/70 text-xs tabular-nums">
                {playgroup.ironman.record.games} games logged
              </p>
            </div>
          )
        )}
      </div>
    </div>
  )
}

/* -------------------------------------------------------------------------- */
/* Slide 10: Shareable PNG Card                                               */
/* -------------------------------------------------------------------------- */

function ShareSlide({
  year,
  playerName,
  cardUrl,
}: {
  year: number
  playerName: string
  cardUrl: string
}) {
  const filename = `end-step-${year}-${playerName.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.png`
  return (
    <div className="flex flex-1 flex-col justify-between gap-5">
      <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-end">
        <div>
          <span className="badge badge-primary badge-outline mb-2 uppercase">
            <Share2 className="size-3.5" /> Ready for Discord
          </span>
          <h2 className="text-2xl font-black tracking-tight sm:text-3xl">
            Your End Step {year} card
          </h2>
        </div>
        <a href={cardUrl} download={filename} className="btn btn-primary btn-sm gap-1.5 self-start">
          <Download className="size-4" /> Download PNG
        </a>
      </div>

      <div className="border-base-300 bg-base-300/40 overflow-hidden rounded-xl border">
        <img
          src={cardUrl}
          alt={`End Step ${year} summary card for ${playerName}`}
          className="aspect-video max-h-[25rem] w-full object-contain"
        />
      </div>
    </div>
  )
}

function MiniStat({
  icon,
  label,
  value,
  detail,
}: {
  icon?: React.ReactNode
  label: string
  value: React.ReactNode
  detail?: string
}) {
  return (
    <div className="bg-base-100/70 border-base-300 rounded-xl border p-3.5">
      <p className="text-base-content/60 flex items-center gap-1.5 text-xs font-bold uppercase">
        {icon}
        {label}
      </p>
      <p className="mt-1 truncate text-2xl font-black tabular-nums">{value}</p>
      {detail && <p className="text-base-content/60 mt-0.5 truncate text-xs">{detail}</p>}
    </div>
  )
}
