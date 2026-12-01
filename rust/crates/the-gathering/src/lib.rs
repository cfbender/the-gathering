//! The Gathering's server: the JSON API, realtime webcam tables, the Discord bot, and
//! background jobs, on a SQLite database.

pub mod accounts;
pub mod ai;
pub mod audit;
pub mod card_id;
pub mod catalog;
pub mod cloudflare_turn;
pub mod config;
pub mod crypto;
pub mod db;
pub mod decklists;
pub mod discord;
pub mod end_step;
pub mod error;
pub mod games;
pub mod imports;
pub mod legacy;
pub mod local_time;
pub mod logs;
pub mod patch;
pub mod playgroups;
pub mod rate_limit;
pub mod regex;
pub mod rules;
pub mod seed;
pub mod self_update;
pub mod state;
pub mod stats;
pub mod validation;
pub mod web;
pub mod webcam;

/// Creates the administrator named by
/// `THE_GATHERING_ADMIN_USERNAME`/`THE_GATHERING_ADMIN_PASSWORD` unless it exists.
pub async fn bootstrap_admin(state: &state::AppState) -> anyhow::Result<()> {
    let username = std::env::var("THE_GATHERING_ADMIN_USERNAME")?;
    let password = std::env::var("THE_GATHERING_ADMIN_PASSWORD")?;
    match state.accounts.get_user_by_username(&username).await? {
        Some(user) if user.is_admin() => Ok(()),
        Some(_) => anyhow::bail!("bootstrap username already belongs to a non-admin account"),
        None => state
            .accounts
            .create_admin(&username, &password)
            .await
            .map(|_| ())
            .map_err(|error| anyhow::anyhow!("could not create bootstrap admin: {error:?}")),
    }
}
