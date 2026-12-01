//! Data structures for End Step snapshots, API requests, and responses.

use serde::{Deserialize, Serialize};

use crate::db::UtcDateTime;

/// Admin request body for `POST /api/admin/end-step`.
#[derive(Clone, Debug, Deserialize)]
pub struct GenerateInput {
    /// Calendar year to summarize (e.g. `2026`).
    pub year: i32,
    /// Optional expiration ISO date (`YYYY-MM-DD`) or UTC timestamp. Defaults to Jan 15 of
    /// `year + 1` at 23:59:59 UTC.
    #[serde(default)]
    pub expires_at: Option<String>,
    /// Optional playgroup id to limit generation to; omits to generate for every playgroup.
    #[serde(default)]
    pub playgroup_id: Option<i64>,
}

/// Admin request body for `PATCH /api/admin/end-step/:id`.
#[derive(Clone, Debug, Deserialize)]
pub struct UpdateInput {
    /// New expiration ISO date or timestamp.
    #[serde(default)]
    pub expires_at: Option<String>,
    /// When true, sets `expires_at` to the past immediately.
    #[serde(default)]
    pub expire_now: Option<bool>,
}

/// Result of a generation run.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GenerateOutcome {
    /// Year summarized.
    pub year: i32,
    /// Expiration applied to the generated snapshots.
    pub expires_at: UtcDateTime,
    /// Snapshots created or refreshed.
    pub recaps: Vec<AdminRecapRow>,
}

/// One row in the admin End Step table.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdminRecapRow {
    /// Primary key.
    pub id: i64,
    /// Playgroup id.
    pub playgroup_id: i64,
    /// Playgroup display name.
    pub playgroup_name: String,
    /// Summarized calendar year.
    pub year: i32,
    /// When the snapshot was published.
    pub published_at: UtcDateTime,
    /// When the snapshot stops being visible to members.
    pub expires_at: UtcDateTime,
    /// Whether `published_at <= now < expires_at`.
    pub active: bool,
    /// Total games included in the snapshot.
    pub games_count: usize,
    /// Distinct players with at least one game in the snapshot.
    pub players_count: usize,
    /// Display name of the admin who generated it.
    pub generated_by_name: Option<String>,
    /// Last updated timestamp.
    pub updated_at: UtcDateTime,
}

/// Lightweight status for nav links and home banner (`GET /api/end-step/status`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecapStatus {
    /// Whether an unexpired End Step recap is currently live for the active playgroup.
    pub active: bool,
    /// Summarized year when active.
    pub year: Option<i32>,
    /// Publish timestamp when active.
    pub published_at: Option<UtcDateTime>,
    /// Expiration timestamp when active.
    pub expires_at: Option<UtcDateTime>,
    /// Total games in the active playgroup's snapshot.
    pub games_count: Option<usize>,
    /// Whether the current user has a linked player with at least one game in this recap.
    pub has_personal: bool,
}

impl RecapStatus {
    /// Inactive status when no live recap exists.
    pub fn inactive() -> Self {
        Self {
            active: false,
            year: None,
            published_at: None,
            expires_at: None,
            games_count: None,
            has_personal: false,
        }
    }
}

/// Player option for switching between recaps in the playgroup.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecapPlayerOption {
    /// Player id.
    pub id: i64,
    /// Player name.
    pub name: String,
    /// Games played in the year.
    pub games: usize,
}

/// Full End Step response for `GET /api/end-step`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecapPayload {
    /// Summarized year.
    pub year: i32,
    /// Playgroup id.
    pub playgroup_id: i64,
    /// Playgroup name.
    pub playgroup_name: String,
    /// When published.
    pub published_at: UtcDateTime,
    /// When it expires.
    pub expires_at: UtcDateTime,
    /// The signed-in user's linked player id in this playgroup, if any.
    pub linked_player_id: Option<i64>,
    /// Personal recap for the target player (the user's linked player by default), if they
    /// played at least one game in `year`.
    pub player: Option<PlayerRecap>,
    /// Shared pod-wide highlights for `year`.
    pub playgroup: PlaygroupRecap,
    /// Players in this playgroup who have a snapshot in this recap.
    pub players: Vec<RecapPlayerOption>,
}

/// Win/loss/draw record.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecordSummary {
    /// Total games.
    pub games: usize,
    /// Wins.
    pub wins: usize,
    /// Losses.
    pub losses: usize,
    /// Draws.
    pub draws: usize,
    /// Win percentage (one decimal).
    pub win_rate: f64,
}

/// Monthly game count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonthCount {
    /// `YYYY-MM`.
    pub month: String,
    /// Month label, e.g. `October`.
    pub label: String,
    /// Games played in that month.
    pub games: usize,
}

/// A commander/deck highlight.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeckHighlight {
    /// Deck id.
    pub id: i64,
    /// Deck name.
    pub name: String,
    /// Commander name.
    pub commander_name: String,
    /// Partner name, if any.
    pub partner_name: Option<String>,
    /// Canonical color identity letters (`WUBRG`).
    pub color_identity: String,
    /// Color identity label (`Sultai`, `Mono-Red`, ...).
    pub color_identity_name: String,
    /// Cached `/api/card-images?...` art crop URL for the commander.
    pub art_crop_url: Option<String>,
    /// Cached `/api/card-images?...` art crop URL for the partner, if any.
    pub partner_art_crop_url: Option<String>,
    /// Whether the deck was created during the summarized year.
    pub built_this_year: bool,
    /// Whether the commander is a Game Changer.
    pub game_changer: bool,
    /// Record in the summarized year.
    pub record: RecordSummary,
}

/// WUBRG color exposure row.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColorStat {
    /// `W`, `U`, `B`, `R`, `G`.
    pub id: String,
    /// `White`, `Blue`, `Black`, `Red`, `Green`.
    pub name: String,
    /// Games with a deck containing this color.
    pub games: usize,
    /// Wins with this color.
    pub wins: usize,
    /// Win rate with this color.
    pub win_rate: f64,
    /// Share of deck-bearing games (percentage, one decimal).
    pub share: f64,
}

/// Signature color identity (guild/shard/wedge/mono).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColorIdentitySummary {
    /// Canonical letters (e.g. `UBG`).
    pub id: String,
    /// Common name (e.g. `Sultai`).
    pub name: String,
    /// Games played.
    pub games: usize,
    /// Wins.
    pub wins: usize,
    /// Win rate.
    pub win_rate: f64,
}

/// Win-condition count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConditionCount {
    /// Stored key (`combat_damage`, `infinite_combo`, ...).
    pub condition: String,
    /// Human-readable label (`Combat Damage`, `Infinite Combo`, ...).
    pub label: String,
    /// Games with this condition.
    pub games: usize,
}

/// MVP card mention highlight.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MvpCardHighlight {
    /// Card Scryfall id, if linked.
    pub id: Option<String>,
    /// Card name.
    pub name: String,
    /// Number of games this card was named MVP.
    pub mentions: usize,
    /// Cached card image URL.
    pub image_url: Option<String>,
    /// Cached art crop URL.
    pub art_crop_url: Option<String>,
    /// Whether this card is a Game Changer.
    pub game_changer: bool,
}

/// Elo point on the year's curve.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EloPoint {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Rating after that game.
    pub rating: i64,
}

/// Elo summary for a player during the year.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EloRecap {
    /// Rating carried into Jan 1 of the year (or 1000 if new).
    pub start: i64,
    /// Rating at the end of the year.
    pub end: i64,
    /// Net change (`end - start`).
    pub delta: i64,
    /// Peak rating during the year.
    pub peak: i64,
    /// Date of the peak rating.
    pub peak_date: Option<String>,
    /// Lowest rating during the year.
    pub low: i64,
    /// Final playgroup rank among players with >= `MIN_GAMES`, if eligible.
    pub rank: Option<usize>,
    /// Number of ranked players in the playgroup.
    pub ranked_players: usize,
    /// Rating history points through the year.
    pub history: Vec<EloPoint>,
}

/// Head-to-head relationship highlight (nemesis, victim, table buddy).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RivalPlayerHighlight {
    /// Opponent player id.
    pub id: i64,
    /// Opponent player name.
    pub name: String,
    /// Opponent avatar URL, if any.
    pub avatar_url: Option<String>,
    /// Shared games.
    pub games: usize,
    /// Wins by this player in shared games.
    pub wins: usize,
    /// Wins by the opponent in shared games.
    pub losses: usize,
    /// Times this player eliminated the opponent.
    pub kills: usize,
    /// Times the opponent eliminated this player.
    pub killed_by: usize,
}

/// Opposing commander that beat the player most often.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RivalCommanderHighlight {
    /// Canonical commander id or name.
    pub id: String,
    /// Commander name.
    pub name: String,
    /// Cached art crop URL.
    pub art_crop_url: Option<String>,
    /// Color identity.
    pub color_identity: Option<String>,
    /// Games faced.
    pub faced: usize,
    /// Times that commander won against this player.
    pub beat_me: usize,
    /// Times this player won against that commander.
    pub beaten: usize,
}

/// Politics / rivalry slide payload.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PoliticsRecap {
    /// Total kills recorded across the year (`kills` column sum).
    pub total_kills: i64,
    /// Games with recorded kills.
    pub kill_games: usize,
    /// Opponent who beat or eliminated this player most often.
    pub nemesis: Option<RivalPlayerHighlight>,
    /// Opponent this player eliminated most often.
    pub favorite_victim: Option<RivalPlayerHighlight>,
    /// Opponent this player shared the most pods with.
    pub table_buddy: Option<RivalPlayerHighlight>,
    /// Opposing commander that beat this player most often.
    pub nemesis_commander: Option<RivalCommanderHighlight>,
}

/// Highlight of one rated game (rad night or saltiest survival).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameMoment {
    /// Game id.
    pub id: i64,
    /// When played.
    pub played_at: UtcDateTime,
    /// Duration in minutes, if recorded.
    pub duration_minutes: Option<i64>,
    /// Turns, if recorded.
    pub turns: Option<i64>,
    /// Number of seats.
    pub players: usize,
    /// Winner name, if any.
    pub winner_name: Option<String>,
    /// Commander piloted by the player in that game, if recorded.
    pub commander_name: Option<String>,
    /// Average table satisfaction rating, if available.
    pub average_satisfaction: Option<f64>,
    /// Player's own rating, if available.
    pub my_satisfaction: Option<i64>,
}

/// Salt / satisfaction slide payload.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaltRecap {
    /// Number of games this player rated.
    pub my_ratings: usize,
    /// Player's average rating (1.0 - 5.0).
    pub my_average: Option<f64>,
    /// Number of opponent seat ratings at this player's tables.
    pub opponent_ratings: usize,
    /// Average rating other players gave games with this player.
    pub opponent_average: Option<f64>,
    /// Playgroup-wide average rating for comparison.
    pub playgroup_average: Option<f64>,
    /// Highest-rated game the player sat in.
    pub best_vibe_game: Option<GameMoment>,
    /// Lowest-rated game the player sat in.
    pub saltiest_game: Option<GameMoment>,
}

/// Seat record.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeatRecord {
    /// 1-based seat number.
    pub seat: i64,
    /// Games in this seat.
    pub games: usize,
    /// Wins in this seat.
    pub wins: usize,
    /// Win rate in this seat.
    pub win_rate: f64,
}

/// Generated playful table archetype derived from the year's stats.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TableArchetype {
    /// Short title, e.g. `The Archenemy`.
    pub title: String,
    /// Subtitle / flavor line explaining why they earned it.
    pub tagline: String,
    /// Supporting stat blurb, e.g. `42.5% win rate across 24 games`.
    pub reason: String,
}

/// Seat & pace personality slide payload.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PaceRecap {
    /// Seat played most often.
    pub favorite_seat: Option<SeatRecord>,
    /// Seat with the highest win rate.
    pub best_seat: Option<SeatRecord>,
    /// All seats played (sorted by seat number).
    pub seats: Vec<SeatRecord>,
    /// Fastest win (shortest duration, or fewest turns when no duration).
    pub fastest_win: Option<GameMoment>,
    /// Longest game sat in.
    pub longest_game: Option<GameMoment>,
    /// Average game duration in minutes.
    pub average_duration_minutes: Option<f64>,
    /// Average game turns.
    pub average_turns: Option<f64>,
}

/// Complete personal End Step snapshot for one player in one year.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerRecap {
    /// Player id.
    pub player_id: i64,
    /// Player display name.
    pub player_name: String,
    /// Linked user's avatar URL, if any.
    pub avatar_url: Option<String>,
    /// Year record.
    pub record: RecordSummary,
    /// Total recorded minutes at the table across the year.
    pub total_minutes: i64,
    /// Games with recorded duration.
    pub timed_games: usize,
    /// Total recorded turns across the year.
    pub total_turns: i64,
    /// Games with recorded turns.
    pub turn_games: usize,
    /// Distinct calendar days with at least one game.
    pub game_nights: usize,
    /// Longest win streak during the year.
    pub longest_win_streak: usize,
    /// Longest streak of consecutive active weeks with a game.
    pub longest_active_weeks: usize,
    /// Busiest month of the year.
    pub busiest_month: Option<MonthCount>,
    /// Monthly activity counts (every month with at least one game, chronological).
    pub games_by_month: Vec<MonthCount>,
    /// Top played deck/commander.
    pub signature_deck: Option<DeckHighlight>,
    /// Up to 3 top decks (including the signature deck).
    pub top_decks: Vec<DeckHighlight>,
    /// Distinct commanders piloted during the year.
    pub distinct_commanders: usize,
    /// Distinct decks piloted during the year.
    pub distinct_decks: usize,
    /// WUBRG color exposure.
    pub color_exposure: Vec<ColorStat>,
    /// Most-played color identity (guild/shard/wedge).
    pub signature_identity: Option<ColorIdentitySummary>,
    /// Color(s) never touched (0 games) or lowest-played color.
    pub untouched_colors: Vec<String>,
    /// Color with the lowest win rate (at least 2 games), if any.
    pub cursed_color: Option<ColorStat>,
    /// Win conditions in games this player won.
    pub win_conditions: Vec<ConditionCount>,
    /// Win conditions in games this player lost.
    pub loss_conditions: Vec<ConditionCount>,
    /// Top MVP cards named on this player's seats.
    pub mvp_cards: Vec<MvpCardHighlight>,
    /// Elo trajectory across the year.
    pub elo: Option<EloRecap>,
    /// Table politics: kills, nemesis, favorite victim, table buddy, rival commander.
    pub politics: PoliticsRecap,
    /// Satisfaction / salt report (present when ratings exist for this player or their tables).
    pub salt: Option<SaltRecap>,
    /// Seat & pace details.
    pub pace: PaceRecap,
    /// Generated playful archetype.
    pub archetype: TableArchetype,
}

/// Top pod commander highlight.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PodCommanderHighlight {
    /// Canonical id or name.
    pub id: String,
    /// Commander name.
    pub name: String,
    /// Cached art crop URL.
    pub art_crop_url: Option<String>,
    /// Color identity.
    pub color_identity: Option<String>,
    /// Games played pod-wide.
    pub games: usize,
    /// Wins pod-wide.
    pub wins: usize,
    /// Win rate pod-wide.
    pub win_rate: f64,
    /// Distinct pilots.
    pub pilots: usize,
}

/// Elo climber highlight for the pod.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PodClimberHighlight {
    /// Player id.
    pub id: i64,
    /// Player name.
    pub name: String,
    /// Rating at start of year.
    pub start: i64,
    /// Rating at end of year.
    pub end: i64,
    /// Net Elo gain.
    pub delta: i64,
}

/// Pod leaderboard highlight.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PodPlayerHighlight {
    /// Player id.
    pub id: i64,
    /// Player name.
    pub name: String,
    /// Record.
    pub record: RecordSummary,
}

/// Shared pod-wide End Step highlights.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaygroupRecap {
    /// Total games recorded in the playgroup during the year.
    pub games_count: usize,
    /// Total player-seats recorded.
    pub seats_count: usize,
    /// Distinct players who played at least one game.
    pub active_players: usize,
    /// Distinct commanders piloted across the pod.
    pub distinct_commanders: usize,
    /// Total recorded table minutes across the pod.
    pub total_minutes: i64,
    /// Total recorded turns across the pod.
    pub total_turns: i64,
    /// Busiest month for the pod.
    pub busiest_month: Option<MonthCount>,
    /// Most-played commander pod-wide.
    pub top_commander: Option<PodCommanderHighlight>,
    /// Top win-rate player (with >= `MIN_GAMES`).
    pub top_winner: Option<PodPlayerHighlight>,
    /// Most active player (most games).
    pub ironman: Option<PodPlayerHighlight>,
    /// Biggest positive Elo climber of the year.
    pub biggest_climber: Option<PodClimberHighlight>,
    /// Most common win condition pod-wide.
    pub top_win_condition: Option<ConditionCount>,
    /// Pod-wide average satisfaction rating.
    pub average_satisfaction: Option<f64>,
    /// Saltiest game (lowest average with >= 2 ratings).
    pub saltiest_game: Option<GameMoment>,
}
