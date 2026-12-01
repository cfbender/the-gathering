//! End Step: the seasonal year-in-review ("Spotify Wrapped" style) snapshot feature.
//!
//! Administrators manually trigger a generation run (typically in December) with a target
//! year and expiration timestamp (defaulting to mid-January of the next year). Snapshots are
//! computed once per playgroup and frozen in `end_step_recaps` / `end_step_player_recaps` so
//! viewing is instant and numbers do not drift when January games begin. Once `expires_at`
//! passes, the recap automatically disappears for members.

pub mod card;
pub mod compute;
pub mod model;

use serde_json::Value;
use sqlx::SqliteConnection;

use crate::db::{Pool, UtcDateTime, begin};
use crate::error::ApiError;
use crate::games::summary_image::{ArtFetcher, RenderError};
use crate::playgroups;
use crate::state::AppState;
use crate::validation::Validator;

pub use model::{
    AdminRecapRow, GenerateInput, GenerateOutcome, PlayerRecap, PlaygroupRecap, RecapPayload,
    RecapStatus, UpdateInput,
};

const SHARE_CARDS_LIMIT: crate::config::WindowLimit = crate::config::WindowLimit {
    limit: 30,
    scale: std::time::Duration::from_secs(60),
};

/// Default expiration for a recap of `year`: January 15 of `year + 1` at 23:59:59 UTC.
pub fn default_expires_at(year: i32) -> UtcDateTime {
    let next = year.saturating_add(1);
    UtcDateTime::parse(&format!("{next:04}-01-15T23:59:59Z")).unwrap_or_else(UtcDateTime::now)
}

/// Validates and parses `GenerateInput`.
fn validate_generate(input: &GenerateInput) -> Result<(i32, UtcDateTime, Option<i64>), ApiError> {
    let mut v = Validator::new();
    if !(2000..=2100).contains(&input.year) {
        v.add_error("year", "must be between 2000 and 2100");
    }
    let expires_at = match input.expires_at.as_deref().map(str::trim) {
        None | Some("") => default_expires_at(input.year),
        Some(raw) => match parse_expiry(raw) {
            Some(ts) => ts,
            None => {
                v.add_error("expires_at", "must be a valid ISO date or timestamp");
                default_expires_at(input.year)
            }
        },
    };
    v.finish()?;
    Ok((input.year, expires_at, input.playgroup_id))
}

/// Parses either a full timestamp (`2027-01-15T23:59:59Z`) or a calendar date (`2027-01-15`,
/// treated as end-of-day UTC so the entire chosen day remains active).
fn parse_expiry(raw: &str) -> Option<UtcDateTime> {
    if raw.len() == 10 && crate::db::IsoDate::parse(raw).is_some() {
        return UtcDateTime::parse(&format!("{raw}T23:59:59Z"));
    }
    UtcDateTime::parse(raw)
}

/// Generates (or refreshes) End Step snapshots for one playgroup or every playgroup.
pub async fn generate(
    pool: &Pool,
    actor_user_id: i64,
    input: &GenerateInput,
) -> Result<GenerateOutcome, ApiError> {
    let (year, expires_at, scoped_playgroup) = validate_generate(input)?;
    let mut conn = pool.acquire().await?;
    let target_playgroups = match scoped_playgroup {
        Some(id) => match playgroups::get(&mut conn, id).await? {
            Some(pg) => vec![pg],
            None => return Err(ApiError::NotFound),
        },
        None => playgroups::list(&mut conn).await?,
    };
    drop(conn);

    let now = UtcDateTime::now();
    let mut generated = Vec::with_capacity(target_playgroups.len());

    for playgroup in &target_playgroups {
        let mut read_conn = pool.acquire().await?;
        let computed = compute::compute_playgroup(&mut read_conn, playgroup, year).await?;
        drop(read_conn);

        let playgroup_json = serde_json::to_string(&computed.playgroup)
            .map_err(|error| ApiError::Internal(error.into()))?;
        let games_count = i64::try_from(computed.playgroup.games_count).unwrap_or(i64::MAX);
        let players_count = i64::try_from(computed.players.len()).unwrap_or(i64::MAX);

        let mut tx = begin(pool).await?;
        let existing_id = sqlx::query_scalar!(
            r#"SELECT id AS "id!: i64" FROM end_step_recaps WHERE playgroup_id = ? AND year = ?"#,
            playgroup.id,
            year
        )
        .fetch_optional(&mut *tx)
        .await?;

        let recap_id = if let Some(id) = existing_id {
            sqlx::query!(
                r#"UPDATE end_step_recaps
                   SET published_at = ?, expires_at = ?, generated_by_user_id = ?,
                       games_count = ?, players_count = ?, playgroup_payload = ?, updated_at = ?
                   WHERE id = ?"#,
                now,
                expires_at,
                actor_user_id,
                games_count,
                players_count,
                playgroup_json,
                now,
                id
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query!("DELETE FROM end_step_player_recaps WHERE recap_id = ?", id)
                .execute(&mut *tx)
                .await?;
            id
        } else {
            let inserted = sqlx::query!(
                r#"INSERT INTO end_step_recaps (
                       playgroup_id, year, published_at, expires_at, generated_by_user_id,
                       games_count, players_count, playgroup_payload, inserted_at, updated_at
                   ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                playgroup.id,
                year,
                now,
                expires_at,
                actor_user_id,
                games_count,
                players_count,
                playgroup_json,
                now,
                now
            )
            .execute(&mut *tx)
            .await?;
            inserted.last_insert_rowid()
        };

        for (player_id, player_recap) in &computed.players {
            let payload_json = serde_json::to_string(player_recap)
                .map_err(|error| ApiError::Internal(error.into()))?;
            let player_games = i64::try_from(player_recap.record.games).unwrap_or(i64::MAX);
            sqlx::query!(
                r#"INSERT INTO end_step_player_recaps (
                       recap_id, player_id, games_count, payload, inserted_at, updated_at
                   ) VALUES (?, ?, ?, ?, ?, ?)"#,
                recap_id,
                player_id,
                player_games,
                payload_json,
                now,
                now
            )
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        generated.push(AdminRecapRow {
            id: recap_id,
            playgroup_id: playgroup.id,
            playgroup_name: playgroup.name.clone(),
            year,
            published_at: now,
            expires_at,
            active: now < expires_at,
            games_count: computed.playgroup.games_count,
            players_count: computed.players.len(),
            generated_by_name: None,
            updated_at: now,
        });
    }

    Ok(GenerateOutcome {
        year,
        expires_at,
        recaps: generated,
    })
}

/// Lists every generated End Step recap across playgroups (newest year first) for admins.
pub async fn list_admin(pool: &Pool) -> Result<Vec<AdminRecapRow>, sqlx::Error> {
    let now = UtcDateTime::now();
    let rows = sqlx::query!(
        r#"SELECT r.id AS "id!: i64", r.playgroup_id, p.name AS playgroup_name,
                  r.year AS "year!: i32",
                  r.published_at AS "published_at: UtcDateTime",
                  r.expires_at AS "expires_at: UtcDateTime",
                  r.games_count, r.players_count,
                  u.display_name AS "generated_by_name?: String",
                  r.updated_at AS "updated_at: UtcDateTime"
           FROM end_step_recaps r
           JOIN playgroups p ON p.id = r.playgroup_id
           LEFT JOIN users u ON u.id = r.generated_by_user_id
           ORDER BY r.year DESC, p.name COLLATE NOCASE ASC"#
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| AdminRecapRow {
            id: row.id,
            playgroup_id: row.playgroup_id,
            playgroup_name: row.playgroup_name,
            year: row.year,
            published_at: row.published_at,
            expires_at: row.expires_at,
            active: row.published_at <= now && now < row.expires_at,
            games_count: usize::try_from(row.games_count).unwrap_or_default(),
            players_count: usize::try_from(row.players_count).unwrap_or_default(),
            generated_by_name: row.generated_by_name,
            updated_at: row.updated_at,
        })
        .collect())
}

/// Updates a recap's `expires_at` (to extend or expire early).
pub async fn update_expiry(
    pool: &Pool,
    id: i64,
    input: &UpdateInput,
) -> Result<AdminRecapRow, ApiError> {
    let expires_at = if input.expire_now.unwrap_or(false) {
        UtcDateTime::now().plus(time::Duration::seconds(-1))
    } else {
        let raw = input.expires_at.as_deref().map_or("", str::trim);
        let mut v = Validator::new();
        let parsed = parse_expiry(raw);
        if parsed.is_none() {
            v.add_error("expires_at", "must be a valid ISO date or timestamp");
        }
        v.finish()?;
        parsed.unwrap_or_else(UtcDateTime::now)
    };

    let now = UtcDateTime::now();
    let mut tx = begin(pool).await?;
    let updated = sqlx::query!(
        "UPDATE end_step_recaps SET expires_at = ?, updated_at = ? WHERE id = ?",
        expires_at,
        now,
        id
    )
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;

    let all = list_admin(pool).await?;
    all.into_iter()
        .find(|row| row.id == id)
        .ok_or(ApiError::NotFound)
}

/// Deletes a recap snapshot and all its per-player snapshots.
pub async fn delete(pool: &Pool, id: i64) -> Result<(), ApiError> {
    let mut tx = begin(pool).await?;
    let deleted = sqlx::query!("DELETE FROM end_step_recaps WHERE id = ?", id)
        .execute(&mut *tx)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(())
}

/// Whether the user's active playgroup currently has a live (unexpired) End Step recap.
pub async fn active_status(
    pool: &Pool,
    playgroup_id: i64,
    user_id: i64,
) -> Result<RecapStatus, sqlx::Error> {
    let now = UtcDateTime::now();
    let mut conn = pool.acquire().await?;
    let row = sqlx::query!(
        r#"SELECT id AS "id!: i64", year AS "year!: i32",
                  published_at AS "published_at: UtcDateTime",
                  expires_at AS "expires_at: UtcDateTime",
                  games_count
           FROM end_step_recaps
           WHERE playgroup_id = ? AND published_at <= ? AND expires_at > ?
           ORDER BY year DESC
           LIMIT 1"#,
        playgroup_id,
        now,
        now
    )
    .fetch_optional(&mut *conn)
    .await?;

    let Some(row) = row else {
        return Ok(RecapStatus::inactive());
    };

    let linked_player =
        crate::games::player::get_player_for_user(&mut conn, playgroup_id, user_id).await?;
    let has_personal = match linked_player {
        Some(player) => sqlx::query_scalar!(
            r#"SELECT games_count AS "games_count!: i64"
                   FROM end_step_player_recaps
                   WHERE recap_id = ? AND player_id = ?"#,
            row.id,
            player.id
        )
        .fetch_optional(&mut *conn)
        .await?
        .is_some_and(|count| count > 0),
        None => false,
    };

    Ok(RecapStatus {
        active: true,
        year: Some(row.year),
        published_at: Some(row.published_at),
        expires_at: Some(row.expires_at),
        games_count: Some(usize::try_from(row.games_count).unwrap_or_default()),
        has_personal,
    })
}

/// Fetches the active End Step recap payload for `playgroup_id` and `user_id` (optionally
/// overridden to a specific `player_id` when viewing another player's recap or for admins).
/// Returns `None` when no unexpired recap exists for the playgroup.
pub async fn active_recap(
    pool: &Pool,
    playgroup_id: i64,
    user_id: i64,
    requested_player_id: Option<i64>,
) -> Result<Option<RecapPayload>, ApiError> {
    let now = UtcDateTime::now();
    let mut conn = pool.acquire().await?;
    let row = sqlx::query!(
        r#"SELECT r.id AS "id!: i64", r.year AS "year!: i32",
                  r.published_at AS "published_at: UtcDateTime",
                  r.expires_at AS "expires_at: UtcDateTime",
                  r.playgroup_payload,
                  p.name AS playgroup_name
           FROM end_step_recaps r
           JOIN playgroups p ON p.id = r.playgroup_id
           WHERE r.playgroup_id = ? AND r.published_at <= ? AND r.expires_at > ?
           ORDER BY r.year DESC
           LIMIT 1"#,
        playgroup_id,
        now,
        now
    )
    .fetch_optional(&mut *conn)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    load_recap_payload(
        &mut conn,
        row.id,
        playgroup_id,
        row.playgroup_name,
        row.year,
        row.published_at,
        row.expires_at,
        &row.playgroup_payload,
        user_id,
        requested_player_id,
    )
    .await
    .map(Some)
}

#[allow(clippy::too_many_arguments)]
async fn load_recap_payload(
    conn: &mut SqliteConnection,
    recap_id: i64,
    playgroup_id: i64,
    playgroup_name: String,
    year: i32,
    published_at: UtcDateTime,
    expires_at: UtcDateTime,
    playgroup_payload: &str,
    user_id: i64,
    requested_player_id: Option<i64>,
) -> Result<RecapPayload, ApiError> {
    let playgroup: PlaygroupRecap = serde_json::from_str(playgroup_payload)
        .map_err(|error| ApiError::Internal(error.into()))?;

    let linked_player =
        crate::games::player::get_player_for_user(conn, playgroup_id, user_id).await?;
    let target_player_id = requested_player_id.or_else(|| linked_player.as_ref().map(|p| p.id));

    let player_recap = match target_player_id {
        Some(player_id) => {
            let row = sqlx::query_scalar!(
                "SELECT payload FROM end_step_player_recaps WHERE recap_id = ? AND player_id = ?",
                recap_id,
                player_id
            )
            .fetch_optional(&mut *conn)
            .await?;
            match row {
                Some(json_str) => Some(
                    serde_json::from_str::<PlayerRecap>(&json_str)
                        .map_err(|error| ApiError::Internal(error.into()))?,
                ),
                None => None,
            }
        }
        None => None,
    };

    let available_players = sqlx::query!(
        r#"SELECT pr.player_id AS "id!: i64", p.name, pr.games_count AS "games_count!: i64"
           FROM end_step_player_recaps pr
           JOIN players p ON p.id = pr.player_id
           WHERE pr.recap_id = ? AND pr.games_count > 0
           ORDER BY pr.games_count DESC, p.name COLLATE NOCASE ASC"#,
        recap_id
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|row| model::RecapPlayerOption {
        id: row.id,
        name: row.name,
        games: usize::try_from(row.games_count).unwrap_or_default(),
    })
    .collect();

    Ok(RecapPayload {
        year,
        playgroup_id,
        playgroup_name,
        published_at,
        expires_at,
        linked_player_id: linked_player.map(|p| p.id),
        player: player_recap,
        playgroup,
        players: available_players,
    })
}

/// Renders the active End Step share card PNG for the user's player (or a requested player in
/// their playgroup, or the playgroup summary when no player recap exists).
pub async fn render_share_card(
    state: &AppState,
    playgroup_id: i64,
    user_id: i64,
    requested_player_id: Option<i64>,
) -> Result<Option<Vec<u8>>, RenderError> {
    match state.rate_limiter.hit("end_step_cards", SHARE_CARDS_LIMIT) {
        crate::rate_limit::Decision::Deny(_) => return Err(RenderError::RateLimited),
        crate::rate_limit::Decision::Allow(_) => {}
    }

    let payload = match active_recap(&state.pool, playgroup_id, user_id, requested_player_id).await
    {
        Ok(Some(payload)) => payload,
        Err(ApiError::Internal(error)) => return Err(RenderError::Failed(error.to_string())),
        Ok(None) | Err(_) => return Ok(None),
    };

    let fetcher = ArtFetcher::new(state.http.clone());
    let png = card::render(&fetcher, &payload).await?;
    Ok(Some(png))
}

/// Converts any serializable payload into `serde_json::Value`.
pub fn to_json<T: serde::Serialize>(value: &T) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|error| ApiError::Internal(error.into()))
}
