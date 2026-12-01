//! Snapshot computation for a playgroup's End Step year-in-review.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sqlx::SqliteConnection;

use crate::catalog::{self, ArtUrls, CardRef};
use crate::games::color_identity;
use crate::games::player::list_players;
use crate::games::{Game, GameResult, Seat, WinCondition};
use crate::playgroups::Playgroup;
use crate::stats::MIN_GAMES;
use crate::stats::commanders::{self, SeatInGame};
use crate::stats::elo;
use crate::stats::query::{self, DateRange};
use crate::stats::records::{Record, average, group_by, percentage};
use crate::stats::salt::Ratings;

use super::model::{
    ColorIdentitySummary, ColorStat, ConditionCount, DeckHighlight, EloPoint, EloRecap, GameMoment,
    MonthCount, MvpCardHighlight, PaceRecap, PlayerRecap, PlaygroupRecap, PodClimberHighlight,
    PodCommanderHighlight, PodPlayerHighlight, PoliticsRecap, RecordSummary,
    RivalCommanderHighlight, RivalPlayerHighlight, SaltRecap, SeatRecord, TableArchetype,
};

/// Computed snapshots for one playgroup and all of its active players in a calendar year.
pub struct ComputedPlaygroup {
    /// Pod-wide highlights.
    pub playgroup: PlaygroupRecap,
    /// Per-player snapshots, `(player_id, snapshot)`.
    pub players: Vec<(i64, PlayerRecap)>,
}

fn month_label(month: u8) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

fn record_summary(record: Record) -> RecordSummary {
    RecordSummary {
        games: record.games,
        wins: record.wins,
        losses: record.losses,
        draws: record.draws,
        win_rate: record.win_rate,
    }
}

fn my_seat(game: &Game, player_id: i64) -> Option<&Seat> {
    game.seats.iter().find(|seat| seat.player_id == player_id)
}

/// Computes all End Step snapshots for `playgroup` covering Jan 1 – Dec 31 of `year` (UTC).
pub async fn compute_playgroup(
    conn: &mut SqliteConnection,
    playgroup: &Playgroup,
    year: i32,
) -> Result<ComputedPlaygroup, sqlx::Error> {
    let range = DateRange {
        date_from: Some(format!("{year:04}-01-01")),
        date_to: Some(format!("{year:04}-12-31")),
        tz: None,
    };

    let games = query::games(conn, playgroup.id, &range, None, None).await?;
    let cutoff = query::detailed_stats_from(conn).await?;
    let detailed = query::detailed(&games, cutoff);

    // Elo replays every game up through the end of `year` so carried-in ratings are exact.
    let elo_games = query::games(
        conn,
        playgroup.id,
        &query::without_date_from(&range),
        None,
        None,
    )
    .await?;
    let elo_ratings = elo::ratings(&elo_games, query::window_start(&range));

    let avatars: HashMap<i64, Option<String>> = list_players(conn, playgroup.id, true)
        .await?
        .into_iter()
        .map(|p| (p.id, p.avatar_url))
        .collect();

    // Collect every card and printing referenced across the year's games once so art lookup
    // stays fast.
    let card_art = load_art(conn, &games).await?;

    let all_seats: Vec<(&Game, &Seat)> = games
        .iter()
        .flat_map(|game| game.seats.iter().map(move |seat| (game, seat)))
        .collect();
    let pod_satisfaction = Ratings::of(all_seats.iter().map(|(_, s)| s.satisfaction));

    let playgroup_recap = build_playgroup_recap(
        conn,
        playgroup.id,
        &range,
        &games,
        &detailed,
        &elo_ratings,
        &pod_satisfaction,
    )
    .await?;

    // Distinct players who sat in at least one game during `year`.
    let mut player_names: BTreeMap<i64, String> = BTreeMap::new();
    for (_, seat) in &all_seats {
        player_names
            .entry(seat.player_id)
            .or_insert_with(|| seat.player.name.clone());
    }

    let ranked_elo: Vec<&elo::Rating> = elo_ratings
        .iter()
        .filter(|rating| rating.games >= MIN_GAMES)
        .collect();

    let mut player_recaps = Vec::with_capacity(player_names.len());
    for (player_id, player_name) in player_names {
        let player_games: Vec<&Game> = games
            .iter()
            .filter(|game| my_seat(game, player_id).is_some())
            .collect();
        let detailed_player_games: Vec<&Game> = detailed
            .iter()
            .copied()
            .filter(|game| my_seat(game, player_id).is_some())
            .collect();

        let recap = build_player_recap(
            conn,
            year,
            player_id,
            player_name,
            avatars.get(&player_id).cloned().flatten(),
            &avatars,
            &player_games,
            &detailed_player_games,
            &card_art,
            &elo_ratings,
            &ranked_elo,
            pod_satisfaction.average,
        )
        .await?;
        player_recaps.push((player_id, recap));
    }

    Ok(ComputedPlaygroup {
        playgroup: playgroup_recap,
        players: player_recaps,
    })
}

async fn load_art(conn: &mut SqliteConnection, games: &[Game]) -> Result<ArtUrls, sqlx::Error> {
    let mut refs = Vec::new();
    for game in games {
        for seat in &game.seats {
            if seat.mvp_card_id.is_some() || seat.mvp_card_name.is_some() {
                refs.push(CardRef::Card(
                    seat.mvp_card_id.clone(),
                    seat.mvp_card_name.clone(),
                ));
            }
            if let Some(deck) = &seat.deck {
                refs.push(CardRef::Card(
                    deck.commander_card_id.clone(),
                    Some(deck.commander_name.clone()),
                ));
                if deck.commander_printing_id.is_some() {
                    refs.push(CardRef::Printing(deck.commander_printing_id.clone()));
                }
                if deck.partner_card_id.is_some() || deck.partner_name.is_some() {
                    refs.push(CardRef::Card(
                        deck.partner_card_id.clone(),
                        deck.partner_name.clone(),
                    ));
                }
                if deck.partner_printing_id.is_some() {
                    refs.push(CardRef::Printing(deck.partner_printing_id.clone()));
                }
            }
        }
    }
    catalog::art_crop_urls_in(conn, &refs).await
}

fn monthly_counts<'a>(games: impl IntoIterator<Item = &'a Game>) -> Vec<MonthCount> {
    let grouped = group_by(games, |game| {
        let date = game.played_at.date();
        (date.year(), u8::from(date.month()))
    });
    grouped
        .into_iter()
        .map(|((y, m), rows)| MonthCount {
            month: format!("{y:04}-{m:02}"),
            label: month_label(m).to_owned(),
            games: rows.len(),
        })
        .collect()
}

fn busiest_month(months: &[MonthCount]) -> Option<MonthCount> {
    months
        .iter()
        .max_by(|a, b| a.games.cmp(&b.games).then_with(|| a.month.cmp(&b.month)))
        .cloned()
}

fn condition_counts<'a>(games: impl IntoIterator<Item = &'a Game>) -> Vec<ConditionCount> {
    let recorded: Vec<WinCondition> = games
        .into_iter()
        .filter_map(|game| game.win_condition)
        .filter(|condition| *condition != WinCondition::Unknown)
        .collect();
    let mut rows: Vec<(WinCondition, usize)> = group_by(recorded, |condition| *condition)
        .into_iter()
        .map(|(condition, list)| (condition, list.len()))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.as_str().cmp(b.0.as_str())));
    rows.into_iter()
        .map(|(condition, games)| ConditionCount {
            condition: condition.as_str().to_owned(),
            label: condition.label().to_owned(),
            games,
        })
        .collect()
}

fn game_moment(game: &Game, player_id: Option<i64>) -> GameMoment {
    let ratings = Ratings::of(game.seats.iter().map(|s| s.satisfaction));
    let seat = player_id.and_then(|id| my_seat(game, id));
    GameMoment {
        id: game.id,
        played_at: game.played_at,
        duration_minutes: game.duration_minutes,
        turns: game.turns,
        players: game.seats.len(),
        winner_name: game.winner().map(|w| w.player.name.clone()),
        commander_name: seat
            .and_then(|s| s.deck.as_ref())
            .map(|d| d.commander_name.clone()),
        average_satisfaction: ratings.average,
        my_satisfaction: seat.and_then(|s| s.satisfaction),
    }
}

async fn build_playgroup_recap(
    conn: &mut SqliteConnection,
    playgroup_id: i64,
    range: &DateRange,
    games: &[Game],
    detailed: &[&Game],
    elo_ratings: &[elo::Rating],
    pod_satisfaction: &Ratings,
) -> Result<PlaygroupRecap, sqlx::Error> {
    let seats: Vec<&Seat> = games.iter().flat_map(|game| &game.seats).collect();
    let active_players: HashSet<i64> = seats.iter().map(|s| s.player_id).collect();
    let distinct_commanders: HashSet<String> = seats
        .iter()
        .filter_map(|s| s.deck.as_ref())
        .flat_map(|deck| {
            let mut names = vec![lotus::normalize_name(&deck.commander_name)];
            if let Some(partner) = &deck.partner_name {
                names.push(lotus::normalize_name(partner));
            }
            names
        })
        .collect();

    let total_minutes: i64 = detailed.iter().filter_map(|g| g.duration_minutes).sum();
    let total_turns: i64 = detailed.iter().filter_map(|g| g.turns).sum();

    let months = monthly_counts(games.iter());
    let busiest = busiest_month(&months);

    // Top commander pod-wide via existing commander stats so canonicalization and art match.
    let top_commander = commanders::list(conn, playgroup_id, range)
        .await?
        .into_iter()
        .next()
        .map(|row| PodCommanderHighlight {
            id: row
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            name: row
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            art_crop_url: row
                .get("art_crop_url")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            color_identity: row
                .get("color_identity")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            games: usize::try_from(
                row.get("games")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or_default(),
            )
            .unwrap_or_default(),
            wins: usize::try_from(
                row.get("wins")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or_default(),
            )
            .unwrap_or_default(),
            win_rate: row
                .get("win_rate")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or_default(),
            pilots: usize::try_from(
                row.get("pilots")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or_default(),
            )
            .unwrap_or_default(),
        });

    let by_player: Vec<PodPlayerHighlight> = group_by(seats.iter().copied(), |s| s.player_id)
        .into_values()
        .filter_map(|rows| {
            let first = rows.first()?;
            Some(PodPlayerHighlight {
                id: first.player_id,
                name: first.player.name.clone(),
                record: record_summary(Record::of_seats(rows)),
            })
        })
        .collect();

    let top_winner = by_player
        .iter()
        .filter(|p| p.record.games >= MIN_GAMES)
        .max_by(|a, b| {
            a.record
                .win_rate
                .total_cmp(&b.record.win_rate)
                .then_with(|| a.record.games.cmp(&b.record.games))
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase()))
        })
        .cloned();

    let ironman = by_player
        .iter()
        .max_by(|a, b| {
            a.record
                .games
                .cmp(&b.record.games)
                .then_with(|| a.record.wins.cmp(&b.record.wins))
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase()))
        })
        .cloned();

    let biggest_climber = elo_ratings
        .iter()
        .filter(|r| r.games >= MIN_GAMES && r.rating > r.start)
        .max_by(|a, b| {
            (a.rating - a.start)
                .cmp(&(b.rating - b.start))
                .then_with(|| a.rating.cmp(&b.rating))
        })
        .map(|r| PodClimberHighlight {
            id: r.id,
            name: r.name.clone(),
            start: r.start,
            end: r.rating,
            delta: r.rating - r.start,
        });

    let top_win_condition = condition_counts(games.iter()).into_iter().next();

    // Saltiest game with at least 2 ratings.
    let mut saltiest: Option<(&Game, Ratings)> = None;
    for game in games {
        let ratings = Ratings::of(game.seats.iter().map(|seat| seat.satisfaction));
        let (Some(avg), true) = (ratings.average, ratings.ratings >= 2) else {
            continue;
        };
        let better = saltiest.as_ref().is_none_or(|(_, best)| {
            match avg.total_cmp(&best.average.unwrap_or(f64::MAX)) {
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Equal => ratings.ratings > best.ratings,
                std::cmp::Ordering::Greater => false,
            }
        });
        if better {
            saltiest = Some((game, ratings));
        }
    }

    Ok(PlaygroupRecap {
        games_count: games.len(),
        seats_count: seats.len(),
        active_players: active_players.len(),
        distinct_commanders: distinct_commanders.len(),
        total_minutes,
        total_turns,
        busiest_month: busiest,
        top_commander,
        top_winner,
        ironman,
        biggest_climber,
        top_win_condition,
        average_satisfaction: pod_satisfaction.average,
        saltiest_game: saltiest.map(|(game, _)| game_moment(game, None)),
    })
}

#[allow(clippy::too_many_arguments)]
async fn build_player_recap(
    conn: &mut SqliteConnection,
    year: i32,
    player_id: i64,
    player_name: String,
    avatar_url: Option<String>,
    avatars: &HashMap<i64, Option<String>>,
    player_games: &[&Game],
    detailed_player_games: &[&Game],
    card_art: &ArtUrls,
    elo_ratings: &[elo::Rating],
    ranked_elo: &[&elo::Rating],
    pod_avg_satisfaction: Option<f64>,
) -> Result<PlayerRecap, sqlx::Error> {
    let seats: Vec<&Seat> = player_games
        .iter()
        .filter_map(|g| my_seat(g, player_id))
        .collect();
    let detailed_seats: Vec<&Seat> = detailed_player_games
        .iter()
        .filter_map(|g| my_seat(g, player_id))
        .collect();

    let record = Record::of_seats(seats.iter().copied());

    // Time & turns from detailed games.
    let timed: Vec<i64> = detailed_player_games
        .iter()
        .filter_map(|g| g.duration_minutes)
        .collect();
    let total_minutes: i64 = timed.iter().sum();
    let timed_games = timed.len();

    let turns_list: Vec<i64> = detailed_player_games
        .iter()
        .filter_map(|g| g.turns)
        .collect();
    let total_turns: i64 = turns_list.iter().sum();
    let turn_games = turns_list.len();

    // Distinct days & consecutive active ISO weeks.
    let distinct_days: BTreeSet<time::Date> =
        player_games.iter().map(|g| g.played_at.date()).collect();
    let game_nights = distinct_days.len();
    let longest_active_weeks = longest_week_streak(&distinct_days);

    // Longest win streak (oldest first).
    let longest_win_streak = {
        let mut longest = 0usize;
        let mut run = 0usize;
        for seat in seats.iter().rev() {
            if seat.result == GameResult::Win {
                run += 1;
                longest = longest.max(run);
            } else {
                run = 0;
            }
        }
        longest
    };

    let games_by_month = monthly_counts(player_games.iter().copied());
    let busiest = busiest_month(&games_by_month);

    // Decks & commanders.
    let deck_seats: Vec<&Seat> = seats.iter().copied().filter(|s| s.deck.is_some()).collect();
    let mut deck_highlights: Vec<DeckHighlight> =
        group_by(deck_seats.iter().copied(), |s| s.deck_id)
            .into_values()
            .filter_map(|group| {
                let deck = group.first()?.deck.as_ref()?;
                let rec = Record::of_seats(group.iter().copied());
                let canonical_ci = color_identity::canonical(&deck.color_identity);
                let art_crop_url = card_art.art_crop_url(
                    deck.commander_card_id.as_deref(),
                    Some(&deck.commander_name),
                    deck.commander_printing_id.as_deref(),
                );
                let partner_art_crop_url = deck.partner_name.as_deref().and_then(|partner| {
                    card_art.art_crop_url(
                        deck.partner_card_id.as_deref(),
                        Some(partner),
                        deck.partner_printing_id.as_deref(),
                    )
                });
                let game_changer = card_art.game_changer(
                    deck.commander_card_id.as_deref(),
                    Some(&deck.commander_name),
                ) || deck.partner_name.as_deref().is_some_and(|partner| {
                    card_art.game_changer(deck.partner_card_id.as_deref(), Some(partner))
                });
                Some(DeckHighlight {
                    id: deck.id,
                    name: deck.name.clone(),
                    commander_name: deck.commander_name.clone(),
                    partner_name: deck.partner_name.clone(),
                    color_identity: canonical_ci.clone(),
                    color_identity_name: color_identity::name(&canonical_ci),
                    art_crop_url,
                    partner_art_crop_url,
                    built_this_year: deck.inserted_at.date().year() == year,
                    game_changer,
                    record: record_summary(rec),
                })
            })
            .collect();
    deck_highlights.sort_by(|a, b| {
        b.record
            .games
            .cmp(&a.record.games)
            .then_with(|| b.record.win_rate.total_cmp(&a.record.win_rate))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let distinct_decks = deck_highlights.len();
    let distinct_commanders: usize = deck_seats
        .iter()
        .filter_map(|s| s.deck.as_ref())
        .map(|d| lotus::normalize_name(&d.commander_name))
        .collect::<HashSet<_>>()
        .len();
    let top_decks: Vec<DeckHighlight> = deck_highlights.into_iter().take(3).collect();
    let signature_deck = top_decks.first().cloned();

    // Color exposure & signature identity.
    let color_exposure: Vec<ColorStat> = [
        ("W", "White"),
        ("U", "Blue"),
        ("B", "Black"),
        ("R", "Red"),
        ("G", "Green"),
    ]
    .into_iter()
    .map(|(code, name)| {
        let rows: Vec<&Seat> = deck_seats
            .iter()
            .copied()
            .filter(|s| {
                s.deck
                    .as_ref()
                    .is_some_and(|d| color_identity::canonical(&d.color_identity).contains(code))
            })
            .collect();
        let rec = Record::of_seats(rows.iter().copied());
        ColorStat {
            id: code.to_owned(),
            name: name.to_owned(),
            games: rec.games,
            wins: rec.wins,
            win_rate: rec.win_rate,
            share: percentage(rows.len(), deck_seats.len()),
        }
    })
    .collect();

    let untouched_colors: Vec<String> = color_exposure
        .iter()
        .filter(|c| c.games == 0)
        .map(|c| c.name.clone())
        .collect();
    let cursed_color = color_exposure
        .iter()
        .filter(|c| c.games >= 2)
        .min_by(|a, b| {
            a.win_rate
                .total_cmp(&b.win_rate)
                .then_with(|| b.games.cmp(&a.games))
        })
        .cloned();

    let mut identity_groups: Vec<ColorIdentitySummary> =
        group_by(deck_seats.iter().copied(), |s| {
            color_identity::canonical(
                s.deck
                    .as_ref()
                    .map(|d| d.color_identity.as_str())
                    .unwrap_or_default(),
            )
        })
        .into_iter()
        .map(|(ci, rows)| {
            let rec = Record::of_seats(rows);
            ColorIdentitySummary {
                name: color_identity::name(&ci),
                id: ci,
                games: rec.games,
                wins: rec.wins,
                win_rate: rec.win_rate,
            }
        })
        .collect();
    identity_groups.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then_with(|| b.win_rate.total_cmp(&a.win_rate))
            .then_with(|| a.name.cmp(&b.name))
    });
    let signature_identity = identity_groups.into_iter().next();

    // Win / loss conditions & MVP cards.
    let won_games = player_games
        .iter()
        .copied()
        .filter(|g| my_seat(g, player_id).is_some_and(|s| s.result == GameResult::Win));
    let lost_games = player_games
        .iter()
        .copied()
        .filter(|g| my_seat(g, player_id).is_some_and(|s| s.result == GameResult::Loss));
    let win_conditions = condition_counts(won_games);
    let loss_conditions = condition_counts(lost_games);
    let mvp_cards = build_mvp_cards(&detailed_seats, card_art);

    // Elo arc.
    let elo = elo_ratings.iter().find(|r| r.id == player_id).map(|r| {
        let peak_date = r
            .history
            .iter()
            .filter(|(_, rating)| *rating == r.peak)
            .map(|(date, _)| date.clone())
            .next();
        let low = r
            .history
            .iter()
            .map(|(_, rating)| *rating)
            .min()
            .unwrap_or(r.start);
        let rank = ranked_elo
            .iter()
            .position(|entry| entry.id == player_id)
            .map(|idx| idx + 1);
        EloRecap {
            start: r.start,
            end: r.rating,
            delta: r.rating - r.start,
            peak: r.peak,
            peak_date,
            low,
            rank,
            ranked_players: ranked_elo.len(),
            history: r
                .history
                .iter()
                .map(|(date, rating)| EloPoint {
                    date: date.clone(),
                    rating: *rating,
                })
                .collect(),
        }
    });

    // Politics: kills, nemesis, victim, buddy, rival commander.
    let politics = build_politics(conn, player_id, player_games, avatars).await?;

    // Salt report.
    let salt = build_salt(player_id, player_games, pod_avg_satisfaction);

    // Seat & pace.
    let pace = build_pace(player_id, detailed_player_games, &detailed_seats);

    // Generated archetype.
    let archetype = classify_archetype(
        record,
        distinct_decks,
        &win_conditions,
        &politics,
        salt.as_ref(),
        &pace,
        elo.as_ref(),
    );

    Ok(PlayerRecap {
        player_id,
        player_name,
        avatar_url,
        record: record_summary(record),
        total_minutes,
        timed_games,
        total_turns,
        turn_games,
        game_nights,
        longest_win_streak,
        longest_active_weeks,
        busiest_month: busiest,
        games_by_month,
        signature_deck,
        top_decks,
        distinct_commanders,
        distinct_decks,
        color_exposure,
        signature_identity,
        untouched_colors,
        cursed_color,
        win_conditions,
        loss_conditions,
        mvp_cards,
        elo,
        politics,
        salt,
        pace,
        archetype,
    })
}

fn longest_week_streak(days: &BTreeSet<time::Date>) -> usize {
    if days.is_empty() {
        return 0;
    }
    // Map each date to the Monday of its ISO week, expressed as Julian day divided by 7.
    let weeks: BTreeSet<i32> = days
        .iter()
        .map(|date| {
            let days_from_monday = i32::from(date.weekday().number_days_from_monday());
            (date.to_julian_day() - days_from_monday) / 7
        })
        .collect();
    let mut best = 0usize;
    let mut run = 0usize;
    let mut prev: Option<i32> = None;
    for week in weeks {
        if prev == Some(week - 1) {
            run += 1;
        } else {
            run = 1;
        }
        best = best.max(run);
        prev = Some(week);
    }
    best
}

fn build_mvp_cards(seats: &[&Seat], card_art: &ArtUrls) -> Vec<MvpCardHighlight> {
    let named = seats.iter().filter(|seat| {
        seat.mvp_card_name
            .as_deref()
            .is_some_and(|name| !name.is_empty())
    });
    let mut rows: Vec<MvpCardHighlight> = group_by(named, |seat| {
        (seat.mvp_card_id.clone(), seat.mvp_card_name.clone())
    })
    .into_iter()
    .map(|((id, name), group)| {
        let name = name.unwrap_or_default();
        MvpCardHighlight {
            id: id.clone(),
            name: name.clone(),
            mentions: group.len(),
            image_url: card_art.card_image_url(id.as_deref(), Some(&name), None),
            art_crop_url: card_art.art_crop_url(id.as_deref(), Some(&name), None),
            game_changer: card_art.game_changer(id.as_deref(), Some(&name)),
        }
    })
    .collect();
    rows.sort_by(|a, b| {
        b.mentions
            .cmp(&a.mentions)
            .then_with(|| a.name.cmp(&b.name))
    });
    rows.truncate(5);
    rows
}

async fn build_politics(
    conn: &mut SqliteConnection,
    player_id: i64,
    player_games: &[&Game],
    avatars: &HashMap<i64, Option<String>>,
) -> Result<PoliticsRecap, sqlx::Error> {
    let mut total_kills: i64 = 0;
    let mut kill_games: usize = 0;
    for game in player_games {
        if let Some(seat) = my_seat(game, player_id)
            && let Some(kills) = seat.kills
        {
            total_kills += kills;
            kill_games += 1;
        }
    }

    let opponent_rows = player_games.iter().flat_map(|game| {
        let mine = my_seat(game, player_id);
        game.seats
            .iter()
            .filter(move |seat| seat.player_id != player_id)
            .map(move |opponent| (opponent, mine))
    });

    let rivals: Vec<RivalPlayerHighlight> = group_by(opponent_rows, |(opp, _)| opp.player_id)
        .into_values()
        .filter_map(|rows| {
            let opp = &rows.first()?.0.player;
            let wins = rows
                .iter()
                .filter(|(_, mine)| mine.is_some_and(|s| s.result == GameResult::Win))
                .count();
            let losses = rows
                .iter()
                .filter(|(theirs, _)| theirs.result == GameResult::Win)
                .count();
            let kills = rows
                .iter()
                .filter(|(theirs, _)| theirs.eliminated_by_player_id == Some(player_id))
                .count();
            let killed_by = rows
                .iter()
                .filter(|(theirs, mine)| {
                    mine.is_some_and(|s| s.eliminated_by_player_id == Some(theirs.player_id))
                })
                .count();
            Some(RivalPlayerHighlight {
                id: opp.id,
                name: opp.name.clone(),
                avatar_url: avatars.get(&opp.id).cloned().flatten(),
                games: rows.len(),
                wins,
                losses,
                kills,
                killed_by,
            })
        })
        .collect();

    // Nemesis: opponent who beat or eliminated you most often (weight eliminations + their wins).
    let nemesis = rivals
        .iter()
        .filter(|r| r.losses > 0 || r.killed_by > 0)
        .max_by(|a, b| {
            (a.losses + a.killed_by)
                .cmp(&(b.losses + b.killed_by))
                .then_with(|| a.killed_by.cmp(&b.killed_by))
                .then_with(|| a.losses.cmp(&b.losses))
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase()))
        })
        .cloned();

    // Favorite victim: opponent you knocked out most (or beat most when no kill attribution).
    let favorite_victim = rivals
        .iter()
        .filter(|r| r.kills > 0)
        .max_by(|a, b| {
            a.kills
                .cmp(&b.kills)
                .then_with(|| a.wins.cmp(&b.wins))
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase()))
        })
        .cloned();

    let table_buddy = rivals
        .iter()
        .max_by(|a, b| {
            a.games
                .cmp(&b.games)
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase()))
        })
        .cloned();

    // Nemesis opposing commander.
    let opp_seats: Vec<SeatInGame<'_>> = player_games
        .iter()
        .flat_map(|game| {
            game.seats
                .iter()
                .filter(move |seat| seat.player_id != player_id && seat.deck.is_some())
                .map(move |seat| SeatInGame { seat, game })
        })
        .collect();
    let won_opp_seats: Vec<SeatInGame<'_>> = player_games
        .iter()
        .filter(|game| my_seat(game, player_id).is_some_and(|s| s.result == GameResult::Win))
        .flat_map(|game| {
            game.seats
                .iter()
                .filter(move |seat| seat.player_id != player_id && seat.deck.is_some())
                .map(move |seat| SeatInGame { seat, game })
        })
        .collect();

    let faced = commanders::summarize(conn, &opp_seats).await?;
    let beaten_map: HashMap<String, usize> = commanders::summarize(conn, &won_opp_seats)
        .await?
        .into_iter()
        .map(|row| {
            let id = row
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let count = usize::try_from(
                row.get("games")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or_default(),
            )
            .unwrap_or_default();
            (id, count)
        })
        .collect();

    let nemesis_commander = faced
        .into_iter()
        .filter_map(|row| {
            let beat_me = usize::try_from(
                row.get("wins")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or_default(),
            )
            .unwrap_or_default();
            if beat_me == 0 {
                return None;
            }
            let id = row
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let faced_count = usize::try_from(
                row.get("games")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or_default(),
            )
            .unwrap_or_default();
            let beaten = beaten_map.get(&id).copied().unwrap_or_default();
            Some(RivalCommanderHighlight {
                id,
                name: row
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                art_crop_url: row
                    .get("art_crop_url")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                color_identity: row
                    .get("color_identity")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                faced: faced_count,
                beat_me,
                beaten,
            })
        })
        .max_by(|a, b| {
            a.beat_me
                .cmp(&b.beat_me)
                .then_with(|| a.faced.cmp(&b.faced))
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase()))
        });

    Ok(PoliticsRecap {
        total_kills,
        kill_games,
        nemesis,
        favorite_victim,
        table_buddy,
        nemesis_commander,
    })
}

fn build_salt(player_id: i64, player_games: &[&Game], pod_avg: Option<f64>) -> Option<SaltRecap> {
    let my_ratings = Ratings::of(
        player_games
            .iter()
            .filter_map(|g| my_seat(g, player_id))
            .map(|s| s.satisfaction),
    );
    let opp_ratings = Ratings::of(player_games.iter().flat_map(|g| {
        g.seats
            .iter()
            .filter(move |s| s.player_id != player_id)
            .map(|s| s.satisfaction)
    }));

    if my_ratings.ratings == 0 && opp_ratings.ratings == 0 {
        return None;
    }

    let mut best_vibe: Option<(&Game, f64, usize)> = None;
    let mut saltiest: Option<(&Game, f64, usize)> = None;
    for game in player_games {
        let ratings = Ratings::of(game.seats.iter().map(|s| s.satisfaction));
        let Some(avg) = ratings.average else {
            continue;
        };
        if best_vibe.is_none_or(|(_, best_avg, best_count)| match avg.total_cmp(&best_avg) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Equal => ratings.ratings > best_count,
            std::cmp::Ordering::Less => false,
        }) {
            best_vibe = Some((game, avg, ratings.ratings));
        }
        if saltiest.is_none_or(|(_, low_avg, low_count)| match avg.total_cmp(&low_avg) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Equal => ratings.ratings > low_count,
            std::cmp::Ordering::Greater => false,
        }) {
            saltiest = Some((game, avg, ratings.ratings));
        }
    }

    Some(SaltRecap {
        my_ratings: my_ratings.ratings,
        my_average: my_ratings.average,
        opponent_ratings: opp_ratings.ratings,
        opponent_average: opp_ratings.average,
        playgroup_average: pod_avg,
        best_vibe_game: best_vibe.map(|(g, _, _)| game_moment(g, Some(player_id))),
        saltiest_game: saltiest.map(|(g, _, _)| game_moment(g, Some(player_id))),
    })
}

fn build_pace(player_id: i64, detailed_games: &[&Game], detailed_seats: &[&Seat]) -> PaceRecap {
    let mut seats: Vec<SeatRecord> = group_by(detailed_seats.iter().copied(), |s| s.seat)
        .into_iter()
        .map(|(seat, rows)| {
            let rec = Record::of_seats(rows);
            SeatRecord {
                seat,
                games: rec.games,
                wins: rec.wins,
                win_rate: rec.win_rate,
            }
        })
        .collect();
    seats.sort_by_key(|s| s.seat);

    let favorite_seat = seats
        .iter()
        .max_by(|a, b| a.games.cmp(&b.games).then_with(|| b.seat.cmp(&a.seat)))
        .cloned();
    let best_seat = seats
        .iter()
        .max_by(|a, b| {
            a.win_rate
                .total_cmp(&b.win_rate)
                .then_with(|| a.games.cmp(&b.games))
                .then_with(|| b.seat.cmp(&a.seat))
        })
        .cloned();

    let fastest_win = detailed_games
        .iter()
        .copied()
        .filter(|g| {
            g.duration_minutes.is_some()
                && my_seat(g, player_id).is_some_and(|s| s.result == GameResult::Win)
        })
        .min_by_key(|g| g.duration_minutes.unwrap_or(i64::MAX))
        .map(|g| game_moment(g, Some(player_id)));

    let longest_game = detailed_games
        .iter()
        .copied()
        .filter(|g| g.duration_minutes.is_some())
        .max_by_key(|g| g.duration_minutes.unwrap_or(0))
        .map(|g| game_moment(g, Some(player_id)));

    PaceRecap {
        favorite_seat,
        best_seat,
        seats,
        fastest_win,
        longest_game,
        average_duration_minutes: average(detailed_games.iter().map(|g| g.duration_minutes)),
        average_turns: average(detailed_games.iter().map(|g| g.turns)),
    }
}

/// Derives a playful Commander table archetype from the player's year in stats.
fn classify_archetype(
    record: Record,
    distinct_decks: usize,
    win_conditions: &[ConditionCount],
    politics: &PoliticsRecap,
    salt: Option<&SaltRecap>,
    pace: &PaceRecap,
    elo: Option<&EloRecap>,
) -> TableArchetype {
    let top_win_cond = win_conditions.first();
    let combo_wins = win_conditions
        .iter()
        .find(|c| c.condition == "infinite_combo")
        .map_or(0, |c| c.games);

    if record.games >= 5 && record.win_rate >= 38.0 {
        return TableArchetype {
            title: "The Archenemy".into(),
            tagline: "Three players wasn't enough to keep you off the throne.".into(),
            reason: format!(
                "{}% win rate across {} games",
                record.win_rate, record.games
            ),
        };
    }

    if combo_wins >= 3 && top_win_cond.is_some_and(|c| c.condition == "infinite_combo") {
        return TableArchetype {
            title: "Combo Architect".into(),
            tagline: "Why turn creatures sideways when the stack does it faster?".into(),
            reason: format!("{combo_wins} infinite combo wins"),
        };
    }

    if let Some(salt_recap) = salt
        && salt_recap.opponent_ratings >= 4
        && let (Some(opp), Some(pod)) = (salt_recap.opponent_average, salt_recap.playgroup_average)
        && opp + 0.35 < pod
    {
        return TableArchetype {
            title: "The Salt Miner".into(),
            tagline: "Your decks left a lasting impression on everyone else's mood.".into(),
            reason: format!("Opponents averaged {opp}/5 at your tables"),
        };
    }

    if distinct_decks >= 5
        && (record.games == 0 || (distinct_decks * 100 / record.games.max(1)) >= 35)
    {
        return TableArchetype {
            title: "The Brewmaster".into(),
            tagline: "New sleeves, fresh commanders, never the same list twice.".into(),
            reason: format!("{distinct_decks} distinct decks piloted"),
        };
    }

    if politics.kill_games >= 4
        && politics.total_kills >= i64::try_from(politics.kill_games).unwrap_or(0)
    {
        return TableArchetype {
            title: "The Closer".into(),
            tagline: "When life totals got low, you were the one handing out exits.".into(),
            reason: format!("{} eliminations across the year", politics.total_kills),
        };
    }

    if let Some(elo_recap) = elo
        && elo_recap.delta >= 40
    {
        return TableArchetype {
            title: "Rising Threat".into(),
            tagline: "The pod is still catching up to your trajectory.".into(),
            reason: format!("+{} Elo over the year", elo_recap.delta),
        };
    }

    if let Some(avg_min) = pace.average_duration_minutes
        && avg_min <= 45.0
        && record.games >= 4
    {
        return TableArchetype {
            title: "Glass Cannon".into(),
            tagline: "Fast games, explosive turns, zero interest in turn twelve.".into(),
            reason: format!("{avg_min}m average game length"),
        };
    }

    if let Some(salt_recap) = salt
        && salt_recap.opponent_ratings >= 4
        && let Some(opp) = salt_recap.opponent_average
        && opp >= 4.2
    {
        return TableArchetype {
            title: "Table Favorite".into(),
            tagline: "Every pod is better when you pull up a chair.".into(),
            reason: format!("Opponents averaged {opp}/5 with you at the table"),
        };
    }

    if record.games >= 15 {
        return TableArchetype {
            title: "Table Regular".into(),
            tagline: "Rain or shine, mana screw or god hand, you showed up.".into(),
            reason: format!("{} games logged this year", record.games),
        };
    }

    TableArchetype {
        title: "Planeswalker in Arms".into(),
        tagline: "Always ready to shuffle up and see what the topdeck brings.".into(),
        reason: format!(
            "{} game{} in the books",
            record.games,
            if record.games == 1 { "" } else { "s" }
        ),
    }
}
