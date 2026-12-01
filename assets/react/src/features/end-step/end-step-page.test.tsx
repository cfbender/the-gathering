import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { cleanup, fireEvent, render, screen } from "@testing-library/react"
import { afterEach, describe, expect, it, vi } from "vite-plus/test"
import { EndStepPage } from "./end-step-page"
import type { RecapPayload } from "./end-step"

vi.mock("@tanstack/react-router", () => ({
  Link: ({
    to,
    children,
    className,
  }: {
    to: string
    children: React.ReactNode
    className?: string
  }) => (
    <a href={to} className={className}>
      {children}
    </a>
  ),
}))

const samplePayload: RecapPayload = {
  year: 2026,
  playgroup_id: 1,
  playgroup_name: "Friday Pod",
  published_at: "2026-12-01T12:00:00Z",
  expires_at: "2027-01-15T23:59:59Z",
  linked_player_id: 1,
  player: {
    player_id: 1,
    player_name: "Cody",
    avatar_url: null,
    record: { games: 18, wins: 7, losses: 10, draws: 1, win_rate: 38.9 },
    total_minutes: 1080,
    timed_games: 18,
    total_turns: 152,
    turn_games: 18,
    game_nights: 9,
    longest_win_streak: 3,
    longest_active_weeks: 4,
    busiest_month: { month: "2026-10", label: "October", games: 6 },
    games_by_month: [
      { month: "2026-09", label: "September", games: 4 },
      { month: "2026-10", label: "October", games: 6 },
    ],
    signature_deck: {
      id: 10,
      name: "Grave Intentions",
      commander_name: "Muldrotha, the Gravetide",
      partner_name: null,
      color_identity: "UBG",
      color_identity_name: "Sultai",
      art_crop_url: null,
      partner_art_crop_url: null,
      built_this_year: true,
      game_changer: false,
      record: { games: 10, wins: 5, losses: 5, draws: 0, win_rate: 50.0 },
    },
    top_decks: [
      {
        id: 10,
        name: "Grave Intentions",
        commander_name: "Muldrotha, the Gravetide",
        partner_name: null,
        color_identity: "UBG",
        color_identity_name: "Sultai",
        art_crop_url: null,
        partner_art_crop_url: null,
        built_this_year: true,
        game_changer: false,
        record: { games: 10, wins: 5, losses: 5, draws: 0, win_rate: 50.0 },
      },
    ],
    distinct_commanders: 3,
    distinct_decks: 3,
    color_exposure: [
      { id: "W", name: "White", games: 0, wins: 0, losses: 0, draws: 0, win_rate: 0, share: 0 },
      { id: "U", name: "Blue", games: 10, wins: 5, losses: 5, draws: 0, win_rate: 50, share: 55.6 },
      {
        id: "B",
        name: "Black",
        games: 10,
        wins: 5,
        losses: 5,
        draws: 0,
        win_rate: 50,
        share: 55.6,
      },
      { id: "R", name: "Red", games: 8, wins: 2, losses: 6, draws: 0, win_rate: 25, share: 44.4 },
      {
        id: "G",
        name: "Green",
        games: 10,
        wins: 5,
        losses: 5,
        draws: 0,
        win_rate: 50,
        share: 55.6,
      },
    ],
    signature_identity: { id: "UBG", name: "Sultai", games: 10, wins: 5, win_rate: 50 },
    untouched_colors: ["White"],
    cursed_color: {
      id: "R",
      name: "Red",
      games: 8,
      wins: 2,
      losses: 6,
      draws: 0,
      win_rate: 25,
      share: 44.4,
    },
    win_conditions: [{ condition: "combat_damage", label: "Combat Damage", games: 5 }],
    loss_conditions: [{ condition: "infinite_combo", label: "Infinite Combo", games: 4 }],
    mvp_cards: [
      {
        id: "rhystic",
        name: "Rhystic Study",
        mentions: 4,
        image_url: null,
        art_crop_url: null,
        game_changer: true,
      },
    ],
    elo: {
      start: 1000,
      end: 1062,
      delta: 62,
      peak: 1080,
      peak_date: "2026-10-20",
      low: 985,
      rank: 1,
      ranked_players: 4,
      history: [
        { date: "2026-01-01", rating: 1000 },
        { date: "2026-10-20", rating: 1080 },
        { date: "2026-11-15", rating: 1062 },
      ],
    },
    politics: {
      total_kills: 14,
      kill_games: 10,
      nemesis: {
        id: 2,
        name: "Mara",
        avatar_url: null,
        games: 15,
        wins: 6,
        losses: 5,
        kills: 4,
        killed_by: 3,
      },
      favorite_victim: {
        id: 3,
        name: "Theo",
        avatar_url: null,
        games: 12,
        wins: 5,
        losses: 2,
        kills: 6,
        killed_by: 1,
      },
      table_buddy: {
        id: 2,
        name: "Mara",
        avatar_url: null,
        games: 15,
        wins: 6,
        losses: 5,
        kills: 4,
        killed_by: 3,
      },
      nemesis_commander: {
        id: "krenko",
        name: "Krenko, Mob Boss",
        art_crop_url: null,
        color_identity: "R",
        faced: 8,
        beat_me: 4,
        beaten: 3,
      },
    },
    salt: {
      my_ratings: 10,
      my_average: 4.3,
      opponent_ratings: 28,
      opponent_average: 4.1,
      playgroup_average: 4.0,
      best_vibe_game: {
        id: 5,
        played_at: "2026-10-12T20:00:00Z",
        duration_minutes: 60,
        turns: 9,
        players: 4,
        winner_name: "Cody",
        commander_name: "Muldrotha, the Gravetide",
        average_satisfaction: 4.8,
        my_satisfaction: 5,
      },
      saltiest_game: {
        id: 8,
        played_at: "2026-11-02T20:00:00Z",
        duration_minutes: 115,
        turns: 14,
        players: 4,
        winner_name: "Mara",
        commander_name: "Muldrotha, the Gravetide",
        average_satisfaction: 2.3,
        my_satisfaction: 2,
      },
    },
    pace: {
      favorite_seat: { seat: 2, games: 7, wins: 3, win_rate: 42.9 },
      best_seat: { seat: 1, games: 5, wins: 3, win_rate: 60 },
      seats: [
        { seat: 1, games: 5, wins: 3, win_rate: 60 },
        { seat: 2, games: 7, wins: 3, win_rate: 42.9 },
      ],
      fastest_win: {
        id: 3,
        played_at: "2026-09-10T20:00:00Z",
        duration_minutes: 32,
        turns: 6,
        players: 4,
        winner_name: "Cody",
        commander_name: "Muldrotha, the Gravetide",
        average_satisfaction: 4.5,
        my_satisfaction: 5,
      },
      longest_game: {
        id: 8,
        played_at: "2026-11-02T20:00:00Z",
        duration_minutes: 115,
        turns: 14,
        players: 4,
        winner_name: "Mara",
        commander_name: "Muldrotha, the Gravetide",
        average_satisfaction: 2.3,
        my_satisfaction: 2,
      },
      average_duration_minutes: 60,
      average_turns: 8.4,
    },
    archetype: {
      title: "The Archenemy",
      tagline: "Three players wasn't enough to keep you off the throne.",
      reason: "38.9% win rate across 18 games",
    },
  },
  playgroup: {
    games_count: 24,
    seats_count: 96,
    active_players: 5,
    distinct_commanders: 12,
    total_minutes: 1440,
    total_turns: 204,
    busiest_month: { month: "2026-10", label: "October", games: 8 },
    top_commander: {
      id: "muldrotha",
      name: "Muldrotha, the Gravetide",
      art_crop_url: null,
      color_identity: "UBG",
      games: 10,
      wins: 5,
      win_rate: 50,
      pilots: 1,
    },
    top_winner: {
      id: 1,
      name: "Cody",
      record: { games: 18, wins: 7, losses: 10, draws: 1, win_rate: 38.9 },
    },
    ironman: {
      id: 1,
      name: "Cody",
      record: { games: 18, wins: 7, losses: 10, draws: 1, win_rate: 38.9 },
    },
    biggest_climber: { id: 1, name: "Cody", start: 1000, end: 1062, delta: 62 },
    top_win_condition: { condition: "combat_damage", label: "Combat Damage", games: 14 },
    average_satisfaction: 4.0,
    saltiest_game: null,
  },
  players: [
    { id: 1, name: "Cody", games: 18 },
    { id: 2, name: "Mara", games: 15 },
  ],
}

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

describe("EndStepPage", () => {
  it("steps through all ten slides including the shareable PNG card", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(JSON.stringify({ data: samplePayload }), {
            status: 200,
            headers: { "content-type": "application/json" },
          }),
      ),
    )

    render(
      <QueryClientProvider
        client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}
      >
        <EndStepPage />
      </QueryClientProvider>,
    )

    // Slide 1: Opening number
    expect(await screen.findByText(/Cody's Year at the Table/)).toBeTruthy()
    expect(screen.getByText("Slide 1 of 10")).toBeTruthy()

    // Slide 2: Signature commander
    fireEvent.click(screen.getByRole("button", { name: /Next/ }))
    expect(screen.getByText("Muldrotha, the Gravetide")).toBeTruthy()
    expect(screen.getByText("Built this year")).toBeTruthy()

    // Jump straight to Share Card (slide 10)
    fireEvent.click(screen.getByRole("button", { name: "10. Share Card" }))
    expect(screen.getByText("Slide 10 of 10")).toBeTruthy()
    const download = screen.getByRole("link", { name: /Download PNG/ })
    expect(download.getAttribute("href")).toBe("/api/end-step/card")
  })

  it("shows an unavailable state when End Step has expired (404)", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async () =>
          new Response(JSON.stringify({ errors: { detail: "Not Found" } }), {
            status: 404,
            headers: { "content-type": "application/json" },
          }),
      ),
    )

    render(
      <QueryClientProvider
        client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}
      >
        <EndStepPage />
      </QueryClientProvider>,
    )

    expect(await screen.findByText("End Step is not active right now")).toBeTruthy()
  })
})
