import { queryOptions } from "@tanstack/react-query"
import { api } from "@/lib/api"
import type { ColorExposure } from "@/lib/stats"

interface Data<T> {
  data: T
}

export interface EndStepStatus {
  active: boolean
  year: number | null
  published_at: string | null
  expires_at: string | null
  games_count: number | null
  has_personal: boolean
}

export interface AdminRecapRow {
  id: number
  playgroup_id: number
  playgroup_name: string
  year: number
  published_at: string
  expires_at: string
  active: boolean
  games_count: number
  players_count: number
  generated_by_name: string | null
  updated_at: string
}

export interface GenerateOutcome {
  year: number
  expires_at: string
  recaps: AdminRecapRow[]
}

export interface RecordSummary {
  games: number
  wins: number
  losses: number
  draws: number
  win_rate: number
}

export interface MonthCount {
  month: string
  label: string
  games: number
}

export interface DeckHighlight {
  id: number
  name: string
  commander_name: string
  partner_name: string | null
  color_identity: string
  color_identity_name: string
  art_crop_url: string | null
  partner_art_crop_url: string | null
  built_this_year: boolean
  game_changer: boolean
  record: RecordSummary
}

export interface ColorIdentitySummary {
  id: string
  name: string
  games: number
  wins: number
  win_rate: number
}

export interface ConditionCount {
  condition: string
  label: string
  games: number
}

export interface MvpCardHighlight {
  id: string | null
  name: string
  mentions: number
  image_url: string | null
  art_crop_url: string | null
  game_changer: boolean
}

export interface EloRecap {
  start: number
  end: number
  delta: number
  peak: number
  peak_date: string | null
  low: number
  rank: number | null
  ranked_players: number
  history: { date: string; rating: number }[]
}

export interface RivalPlayerHighlight {
  id: number
  name: string
  avatar_url: string | null
  games: number
  wins: number
  losses: number
  kills: number
  killed_by: number
}

export interface RivalCommanderHighlight {
  id: string
  name: string
  art_crop_url: string | null
  color_identity: string | null
  faced: number
  beat_me: number
  beaten: number
}

export interface PoliticsRecap {
  total_kills: number
  kill_games: number
  nemesis: RivalPlayerHighlight | null
  favorite_victim: RivalPlayerHighlight | null
  table_buddy: RivalPlayerHighlight | null
  nemesis_commander: RivalCommanderHighlight | null
}

export interface GameMoment {
  id: number
  played_at: string
  duration_minutes: number | null
  turns: number | null
  players: number
  winner_name: string | null
  commander_name: string | null
  average_satisfaction: number | null
  my_satisfaction: number | null
}

export interface SaltRecap {
  my_ratings: number
  my_average: number | null
  opponent_ratings: number
  opponent_average: number | null
  playgroup_average: number | null
  best_vibe_game: GameMoment | null
  saltiest_game: GameMoment | null
}

export interface SeatRecord {
  seat: number
  games: number
  wins: number
  win_rate: number
}

export interface TableArchetype {
  title: string
  tagline: string
  reason: string
}

export interface PaceRecap {
  favorite_seat: SeatRecord | null
  best_seat: SeatRecord | null
  seats: SeatRecord[]
  fastest_win: GameMoment | null
  longest_game: GameMoment | null
  average_duration_minutes: number | null
  average_turns: number | null
}

export interface PlayerRecap {
  player_id: number
  player_name: string
  avatar_url: string | null
  record: RecordSummary
  total_minutes: number
  timed_games: number
  total_turns: number
  turn_games: number
  game_nights: number
  longest_win_streak: number
  longest_active_weeks: number
  busiest_month: MonthCount | null
  games_by_month: MonthCount[]
  signature_deck: DeckHighlight | null
  top_decks: DeckHighlight[]
  distinct_commanders: number
  distinct_decks: number
  color_exposure: ColorExposure[]
  signature_identity: ColorIdentitySummary | null
  untouched_colors: string[]
  cursed_color: ColorExposure | null
  win_conditions: ConditionCount[]
  loss_conditions: ConditionCount[]
  mvp_cards: MvpCardHighlight[]
  elo: EloRecap | null
  politics: PoliticsRecap
  salt: SaltRecap | null
  pace: PaceRecap
  archetype: TableArchetype
}

export interface PlaygroupRecap {
  games_count: number
  seats_count: number
  active_players: number
  distinct_commanders: number
  total_minutes: number
  total_turns: number
  busiest_month: MonthCount | null
  top_commander: {
    id: string
    name: string
    art_crop_url: string | null
    color_identity: string | null
    games: number
    wins: number
    win_rate: number
    pilots: number
  } | null
  top_winner: { id: number; name: string; record: RecordSummary } | null
  ironman: { id: number; name: string; record: RecordSummary } | null
  biggest_climber: { id: number; name: string; start: number; end: number; delta: number } | null
  top_win_condition: ConditionCount | null
  average_satisfaction: number | null
  saltiest_game: GameMoment | null
}

export interface RecapPlayerOption {
  id: number
  name: string
  games: number
}

export interface RecapPayload {
  year: number
  playgroup_id: number
  playgroup_name: string
  published_at: string
  expires_at: string
  linked_player_id: number | null
  player: PlayerRecap | null
  playgroup: PlaygroupRecap
  players: RecapPlayerOption[]
}

export const endStepStatusQueryOptions = queryOptions({
  queryKey: ["end-step", "status"],
  queryFn: async () => (await api<Data<EndStepStatus>>("/api/end-step/status")).data,
  staleTime: 60_000,
})

export function getEndStepRecap(playerId?: number) {
  const qs = playerId ? `?player_id=${playerId}` : ""
  return api<Data<RecapPayload>>(`/api/end-step${qs}`).then((body) => body.data)
}

export function endStepCardUrl(playerId?: number) {
  return playerId ? `/api/end-step/card?player_id=${playerId}` : "/api/end-step/card"
}

export function listAdminEndSteps() {
  return api<Data<AdminRecapRow[]>>("/api/admin/end-step").then((body) => body.data)
}

export function generateEndStep(input: {
  year: number
  expires_at?: string | null
  playgroup_id?: number | null
}) {
  return api<Data<GenerateOutcome>>("/api/admin/end-step", {
    method: "POST",
    body: JSON.stringify({
      year: input.year,
      ...(input.expires_at ? { expires_at: input.expires_at } : {}),
      ...(input.playgroup_id ? { playgroup_id: input.playgroup_id } : {}),
    }),
  }).then((body) => body.data)
}

export function updateEndStepExpiry(
  id: number,
  input: { expires_at?: string; expire_now?: boolean },
) {
  return api<Data<AdminRecapRow>>(`/api/admin/end-step/${id}`, {
    method: "PATCH",
    body: JSON.stringify(input),
  }).then((body) => body.data)
}

export function deleteEndStep(id: number) {
  return api<void>(`/api/admin/end-step/${id}`, { method: "DELETE" })
}
