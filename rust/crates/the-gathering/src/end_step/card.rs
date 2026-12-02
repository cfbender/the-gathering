//! Renders a shareable End Step summary card PNG using `resvg`.
//!
//! Fetches commander art from Scryfall's CDN via [`ArtFetcher`] and embeds it as a `data:` URI
//! so the renderer never makes outbound requests itself.

use std::fmt::Write;
use std::sync::LazyLock;

use crate::catalog::images;
use crate::games::summary_image::{ArtFetcher, RenderError, rasterize};
use crate::regex::{Regex, compile};

use super::model::{PlayerRecap, RecapPayload};

static CONTROL: LazyLock<Regex> = LazyLock::new(|| compile(r"[\x00-\x08\x0B\x0C\x0E-\x1F]"));

fn escape(text: &str) -> String {
    let cleaned = CONTROL.replace_all(text, "");
    let mut out = String::with_capacity(cleaned.len());
    for c in cleaned.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() > limit {
        let mut out: String = text.chars().take(limit.saturating_sub(1)).collect();
        out.push('…');
        out
    } else {
        text.to_owned()
    }
}

fn color_hex(code: &str) -> (&'static str, &'static str) {
    match code {
        "W" => ("#f8f3dc", "#2c281c"),
        "U" => ("#4f95e8", "#0c1e36"),
        "B" => ("#5b4b72", "#f0edf8"),
        "R" => ("#e0604c", "#1e0d0a"),
        "G" => ("#49a16d", "#0c2216"),
        _ => ("#8b849e", "#131620"),
    }
}

fn format_delta(delta: i64) -> String {
    if delta >= 0 {
        format!("+{delta}")
    } else {
        delta.to_string()
    }
}

/// Builds the 1200x675 share card SVG for `payload`, embedding `hero_art` if downloaded.
pub fn svg(payload: &RecapPayload, hero_art: Option<&str>) -> String {
    match &payload.player {
        Some(player) => player_svg(payload, player, hero_art),
        None => playgroup_svg(payload, hero_art),
    }
}

fn player_svg(payload: &RecapPayload, player: &PlayerRecap, hero_art: Option<&str>) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="675" viewBox="0 0 1200 675">"#
    );
    out.push_str(
        r##"  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#17131e"/>
      <stop offset="0.55" stop-color="#1d1825"/>
      <stop offset="1" stop-color="#12141f"/>
    </linearGradient>
    <linearGradient id="art-shade" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#12141f" stop-opacity="0.12"/>
      <stop offset="0.55" stop-color="#12141f" stop-opacity="0.38"/>
      <stop offset="1" stop-color="#12141f" stop-opacity="0.96"/>
    </linearGradient>
    <clipPath id="hero-clip">
      <rect x="40" y="106" width="470" height="529" rx="22"/>
    </clipPath>
  </defs>
  <rect width="1200" height="675" fill="url(#bg)"/>
"##,
    );

    // Header
    out.push_str(r##"  <g font-family="DejaVu Sans, sans-serif" fill="#f3eff8">"##);
    out.push('\n');
    let _ = writeln!(
        out,
        r##"    <text x="40" y="52" font-size="18" font-weight="bold" letter-spacing="4" fill="#d95b7a">END STEP {year}</text>"##,
        year = payload.year
    );
    let _ = writeln!(
        out,
        r##"    <text x="40" y="80" font-size="15" fill="#aaa3b8">THE GATHERING · {}</text>"##,
        escape(&truncate(&payload.playgroup_name, 46))
    );
    let _ = writeln!(
        out,
        r#"    <text x="1160" y="64" text-anchor="end" font-size="24" font-weight="bold">{}</text>"#,
        escape(&truncate(&player.player_name, 26))
    );

    // Left hero card (signature commander art + archetype badge)
    out.push_str(
        r##"    <rect x="40" y="106" width="470" height="529" rx="22" fill="#272135" stroke="#3c3450" stroke-width="1.5"/>"##,
    );
    out.push('\n');
    if let Some(art) = hero_art {
        let _ = writeln!(
            out,
            r#"    <image x="40" y="106" width="470" height="529" preserveAspectRatio="xMidYMid slice" clip-path="url(#hero-clip)" xlink:href="{art}"/>"#
        );
    }
    out.push_str(
        r#"    <rect x="40" y="106" width="470" height="529" rx="22" fill="url(#art-shade)"/>"#,
    );
    out.push('\n');

    // Archetype pill at top of hero
    out.push_str(
        r##"    <rect x="62" y="128" width="426" height="40" rx="20" fill="#17131e" fill-opacity="0.88" stroke="#e8c67e" stroke-opacity="0.55" stroke-width="1"/>"##,
    );
    out.push('\n');
    let _ = writeln!(
        out,
        r##"    <text x="82" y="154" font-size="16" font-weight="bold" fill="#e8c67e">{}</text>"##,
        escape(&truncate(&player.archetype.title, 34))
    );

    // Signature commander footer inside hero
    if let Some(deck) = &player.signature_deck {
        out.push_str(
            r##"    <text x="64" y="486" font-size="13" font-weight="bold" letter-spacing="3" fill="#e8c67e">SIGNATURE COMMANDER</text>"##,
        );
        out.push('\n');
        let commander_title = match &deck.partner_name {
            Some(partner) => format!("{} / {}", deck.commander_name, partner),
            None => deck.commander_name.clone(),
        };
        let _ = writeln!(
            out,
            r#"    <text x="64" y="524" font-size="26" font-weight="bold">{}</text>"#,
            escape(&truncate(&commander_title, 26))
        );
        let _ = writeln!(
            out,
            r##"    <text x="64" y="556" font-size="16" fill="#cfc8de">{}</text>"##,
            escape(&truncate(&deck.name, 36))
        );
        let _ = writeln!(
            out,
            r##"    <text x="64" y="596" font-family="DejaVu Sans Mono" font-size="16" fill="#9fd18b">{games} GAMES · {wins}W–{losses}L ({rate}%)</text>"##,
            games = deck.record.games,
            wins = deck.record.wins,
            losses = deck.record.losses,
            rate = deck.record.win_rate,
        );
    } else {
        out.push_str(
            r##"    <text x="64" y="520" font-size="13" font-weight="bold" letter-spacing="3" fill="#e8c67e">YEAR AT THE TABLE</text>"##,
        );
        out.push('\n');
        let _ = writeln!(
            out,
            r#"    <text x="64" y="560" font-size="28" font-weight="bold">{}</text>"#,
            escape(&truncate(&player.archetype.title, 24))
        );
        let _ = writeln!(
            out,
            r##"    <text x="64" y="596" font-size="15" fill="#cfc8de">{}</text>"##,
            escape(&truncate(&player.archetype.reason, 40))
        );
    }

    // Right side stat grid (4 cards: 2x2)
    // Card 1: Record
    draw_tile(
        &mut out,
        540,
        106,
        300,
        158,
        "RECORD",
        &format!("{}%", player.record.win_rate),
        &format!(
            "{}W – {}L – {}D · {} games",
            player.record.wins, player.record.losses, player.record.draws, player.record.games
        ),
        "#9fd18b",
    );

    // Card 2: Elo or Streak
    if let Some(elo) = &player.elo {
        let rank_text = elo.rank.map_or_else(
            || format!("Peak {}", elo.peak),
            |r| format!("Rank #{r} of {}", elo.ranked_players),
        );
        draw_tile(
            &mut out,
            860,
            106,
            300,
            158,
            "ELO RATING",
            &format!("{}", elo.end),
            &format!("{} net · {rank_text}", format_delta(elo.delta)),
            if elo.delta >= 0 { "#e8c67e" } else { "#e0604c" },
        );
    } else {
        draw_tile(
            &mut out,
            860,
            106,
            300,
            158,
            "BEST STREAK",
            &format!("{}W", player.longest_win_streak),
            &format!("{} game nights", player.game_nights),
            "#e8c67e",
        );
    }

    // Card 3: Color identity
    let identity_name = player
        .signature_identity
        .as_ref()
        .map_or("Unaligned", |ci| ci.name.as_str());
    let identity_sub = player.signature_identity.as_ref().map_or_else(
        || format!("{} distinct decks", player.distinct_decks),
        |ci| format!("{} games · {}% win rate", ci.games, ci.win_rate),
    );
    draw_tile(
        &mut out,
        540,
        284,
        300,
        158,
        "COLOR IDENTITY",
        &truncate(identity_name, 14),
        &identity_sub,
        "#f3eff8",
    );
    // Color pips right-aligned on the header row of Card 3 so they never collide with the label.
    if let Some(ci) = &player.signature_identity {
        let codes: Vec<char> = ci.id.chars().take(5).collect();
        let right_edge = 540 + 300 - 24;
        let step = 24_i64;
        let count = i64::try_from(codes.len()).unwrap_or(0);
        let start_x = right_edge - (count.saturating_sub(1)) * step - 10;
        for (idx, ch) in codes.iter().enumerate() {
            let x = start_x + i64::try_from(idx).unwrap_or(0) * step;
            let code = ch.to_string();
            let (fill, ink) = color_hex(&code);
            let _ = writeln!(
                out,
                r#"    <circle cx="{x}" cy="318" r="10" fill="{fill}"/>
    <text x="{x}" y="322" text-anchor="middle" font-size="11" font-weight="bold" fill="{ink}">{code}</text>"#,
            );
        }
    }

    // Card 4: Signature finish / MVP / Kills
    let (label4, val4, sub4) = if let Some(cond) = player.win_conditions.first() {
        (
            "TOP WIN CONDITION",
            cond.label.clone(),
            format!(
                "{} win{}",
                cond.games,
                if cond.games == 1 { "" } else { "s" }
            ),
        )
    } else if let Some(mvp) = player.mvp_cards.first() {
        (
            "MVP CARD",
            mvp.name.clone(),
            format!("Named MVP {}×", mvp.mentions),
        )
    } else if player.total_minutes > 0 {
        let hours = player.total_minutes / 60;
        let mins = player.total_minutes % 60;
        (
            "TIME AT TABLE",
            if hours > 0 {
                format!("{hours}h {mins}m")
            } else {
                format!("{mins}m")
            },
            format!("{} timed games", player.timed_games),
        )
    } else {
        (
            "COMMANDERS",
            player.distinct_commanders.to_string(),
            format!("Across {} distinct decks", player.distinct_decks),
        )
    };
    draw_tile(
        &mut out, 860, 284, 300, 158, label4, &val4, &sub4, "#d95b7a",
    );

    // Bottom wide panel: Archetype tagline + rivalries / highlights strip
    out.push_str(
        r##"    <rect x="540" y="462" width="620" height="173" rx="18" fill="#211d2c" stroke="#373049" stroke-width="1.5"/>"##,
    );
    out.push('\n');
    let _ = writeln!(
        out,
        r##"    <text x="566" y="496" font-size="12" font-weight="bold" letter-spacing="3" fill="#e8c67e">TABLE ARCHETYPE · {}</text>"##,
        escape(&truncate(&player.archetype.title.to_uppercase(), 30))
    );
    let _ = writeln!(
        out,
        r##"    <text x="566" y="530" font-size="17" fill="#f3eff8">{}</text>"##,
        escape(&truncate(&player.archetype.tagline, 56))
    );

    // Divider
    out.push_str(r##"    <line x1="566" x2="1134" y1="554" y2="554" stroke="#373049"/>"##);
    out.push('\n');

    // Bottom 3 mini-facts
    let mut facts: Vec<(&str, String)> = Vec::new();
    if let Some(nemesis) = &player.politics.nemesis {
        facts.push(("NEMESIS", truncate(&nemesis.name, 16)));
    }
    if let Some(buddy) = &player.politics.table_buddy {
        facts.push((
            "TABLE BUDDY",
            format!("{} ({})", truncate(&buddy.name, 12), buddy.games),
        ));
    }
    if let Some(mvp) = player.mvp_cards.first() {
        facts.push(("MVP CARD", truncate(&mvp.name, 16)));
    } else if let Some(month) = &player.busiest_month {
        facts.push((
            "BUSIEST MONTH",
            format!("{} ({})", month.label, month.games),
        ));
    } else if player.politics.total_kills > 0 {
        facts.push(("TOTAL KILLS", player.politics.total_kills.to_string()));
    }
    facts.truncate(3);

    for (idx, (label, value)) in facts.iter().enumerate() {
        let x = 566 + i64::try_from(idx).unwrap_or(0) * 192;
        let _ = writeln!(
            out,
            r##"    <text x="{x}" y="582" font-size="11" font-weight="bold" letter-spacing="2" fill="#9c95ad">{label}</text>"##,
        );
        let _ = writeln!(
            out,
            r##"    <text x="{x}" y="610" font-size="17" font-weight="bold" fill="#f3eff8">{}</text>"##,
            escape(value)
        );
    }

    out.push_str("  </g>\n</svg>\n");
    out
}

fn playgroup_svg(payload: &RecapPayload, hero_art: Option<&str>) -> String {
    let pod = &payload.playgroup;
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="675" viewBox="0 0 1200 675">"#
    );
    out.push_str(
        r##"  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#17131e"/>
      <stop offset="1" stop-color="#12141f"/>
    </linearGradient>
    <linearGradient id="art-shade" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#12141f" stop-opacity="0.15"/>
      <stop offset="1" stop-color="#12141f" stop-opacity="0.95"/>
    </linearGradient>
    <clipPath id="hero-clip">
      <rect x="40" y="106" width="470" height="529" rx="22"/>
    </clipPath>
  </defs>
  <rect width="1200" height="675" fill="url(#bg)"/>
  <g font-family="DejaVu Sans, sans-serif" fill="#f3eff8">
"##,
    );
    let _ = writeln!(
        out,
        r##"    <text x="40" y="52" font-size="18" font-weight="bold" letter-spacing="4" fill="#d95b7a">END STEP {year}</text>"##,
        year = payload.year
    );
    let _ = writeln!(
        out,
        r##"    <text x="40" y="80" font-size="15" fill="#aaa3b8">THE GATHERING · PLAYGROUP EDITION</text>"##
    );
    let _ = writeln!(
        out,
        r#"    <text x="1160" y="64" text-anchor="end" font-size="24" font-weight="bold">{}</text>"#,
        escape(&truncate(&payload.playgroup_name, 26))
    );
    out.push_str(
        r##"    <rect x="40" y="106" width="470" height="529" rx="22" fill="#272135" stroke="#3c3450" stroke-width="1.5"/>"##,
    );
    out.push('\n');
    if let Some(art) = hero_art {
        let _ = writeln!(
            out,
            r#"    <image x="40" y="106" width="470" height="529" preserveAspectRatio="xMidYMid slice" clip-path="url(#hero-clip)" xlink:href="{art}"/>"#
        );
    }
    out.push_str(
        r#"    <rect x="40" y="106" width="470" height="529" rx="22" fill="url(#art-shade)"/>"#,
    );
    out.push('\n');
    if let Some(cmd) = &pod.top_commander {
        out.push_str(
            r##"    <text x="64" y="510" font-size="13" font-weight="bold" letter-spacing="3" fill="#e8c67e">POD'S TOP COMMANDER</text>"##,
        );
        out.push('\n');
        let _ = writeln!(
            out,
            r#"    <text x="64" y="550" font-size="28" font-weight="bold">{}</text>"#,
            escape(&truncate(&cmd.name, 24))
        );
        let _ = writeln!(
            out,
            r##"    <text x="64" y="590" font-family="DejaVu Sans Mono" font-size="16" fill="#9fd18b">{} GAMES · {}% WIN RATE</text>"##,
            cmd.games, cmd.win_rate
        );
    }

    draw_tile(
        &mut out,
        540,
        106,
        300,
        158,
        "GAMES PLAYED",
        &pod.games_count.to_string(),
        &format!("{} active players", pod.active_players),
        "#9fd18b",
    );
    draw_tile(
        &mut out,
        860,
        106,
        300,
        158,
        "COMMANDERS SEEN",
        &pod.distinct_commanders.to_string(),
        &format!("{} total seats", pod.seats_count),
        "#e8c67e",
    );
    if let Some(winner) = &pod.top_winner {
        draw_tile(
            &mut out,
            540,
            284,
            300,
            158,
            "TOP WIN RATE",
            &truncate(&winner.name, 14),
            &format!(
                "{}% ({} games)",
                winner.record.win_rate, winner.record.games
            ),
            "#f3eff8",
        );
    }
    if let Some(climber) = &pod.biggest_climber {
        draw_tile(
            &mut out,
            860,
            284,
            300,
            158,
            "BIGGEST CLIMB",
            &truncate(&climber.name, 14),
            &format!(
                "+{} Elo ({} → {})",
                climber.delta, climber.start, climber.end
            ),
            "#d95b7a",
        );
    }
    out.push_str("  </g>\n</svg>\n");
    out
}

/// Word-wraps `text` into at most `max_lines` lines of `max_chars` characters, ellipsizing if needed.
fn wrap_lines(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    for (idx, word) in words.iter().enumerate() {
        let candidate = if current.is_empty() {
            (*word).to_owned()
        } else {
            format!("{current} {word}")
        };
        if candidate.chars().count() <= max_chars {
            current = candidate;
        } else if current.is_empty() {
            out.push(truncate(word, max_chars));
            if out.len() == max_lines {
                return out;
            }
        } else {
            out.push(std::mem::take(&mut current));
            if out.len() == max_lines {
                if let Some(last) = out.last_mut() {
                    let remaining = words.get(idx..).unwrap_or_default().join(" ");
                    if !remaining.is_empty() {
                        *last = truncate(&format!("{last} {remaining}"), max_chars);
                    }
                }
                return out;
            }
            current = if word.chars().count() > max_chars {
                truncate(word, max_chars)
            } else {
                (*word).to_owned()
            };
        }
    }
    if !current.is_empty() && out.len() < max_lines {
        out.push(current);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_tile(
    out: &mut String,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    label: &str,
    value: &str,
    sub: &str,
    accent: &str,
) {
    let _ = writeln!(
        out,
        r##"    <rect x="{x}" y="{y}" width="{width}" height="{height}" rx="18" fill="#211d2c" stroke="#373049" stroke-width="1.5"/>"##,
    );
    let _ = writeln!(
        out,
        r##"    <text x="{}" y="{}" font-size="12" font-weight="bold" letter-spacing="2.5" fill="#9c95ad">{}</text>"##,
        x + 24,
        y + 38,
        escape(label)
    );

    // Fit `value` inside `width - 48` px (~252 px on a 300 px tile) by scaling down for medium
    // labels ("Combat Damage", "Infinite Combo") and wrapping to 2 lines for longer ones
    // ("Commander Damage", "On-card Alternate Win Con") so text never overflows the tile.
    let chars = value.chars().count();
    if chars <= 10 {
        let _ = writeln!(
            out,
            r#"    <text x="{}" y="{}" font-size="36" font-weight="bold" fill="{accent}">{}</text>"#,
            x + 24,
            y + 98,
            escape(value)
        );
    } else if chars <= 15 {
        let font_size = if chars <= 12 {
            28
        } else if chars <= 14 {
            25
        } else {
            23
        };
        let _ = writeln!(
            out,
            r#"    <text x="{}" y="{}" font-size="{font_size}" font-weight="bold" fill="{accent}">{}</text>"#,
            x + 24,
            y + 94,
            escape(value)
        );
    } else {
        let wrapped = wrap_lines(value, 17, 2);
        if let [only] = wrapped.as_slice() {
            let _ = writeln!(
                out,
                r#"    <text x="{}" y="{}" font-size="22" font-weight="bold" fill="{accent}">{}</text>"#,
                x + 24,
                y + 94,
                escape(only)
            );
        } else {
            for (idx, line) in wrapped.iter().enumerate() {
                let line_y = y + 76 + i64::try_from(idx).unwrap_or(0) * 26;
                let _ = writeln!(
                    out,
                    r#"    <text x="{}" y="{line_y}" font-size="22" font-weight="bold" fill="{accent}">{}</text>"#,
                    x + 24,
                    escape(line)
                );
            }
        }
    }

    let _ = writeln!(
        out,
        r##"    <text x="{}" y="{}" font-size="14" fill="#cfc8de">{}</text>"##,
        x + 24,
        y + 132,
        escape(&truncate(sub, 34))
    );
}

/// Downloads the signature commander art (if any) and rasterizes the End Step share card to PNG.
pub async fn render(fetcher: &ArtFetcher, payload: &RecapPayload) -> Result<Vec<u8>, RenderError> {
    let art_url = payload
        .player
        .as_ref()
        .and_then(|p| p.signature_deck.as_ref())
        .and_then(|d| d.art_crop_url.as_deref())
        .or_else(|| {
            payload
                .playgroup
                .top_commander
                .as_ref()
                .and_then(|c| c.art_crop_url.as_deref())
        });
    let source = art_url.and_then(images::source);
    let hero_art = match source.as_deref() {
        Some(url) => tokio::time::timeout(
            std::time::Duration::from_secs(6),
            fetcher.fetch_art(Some(url)),
        )
        .await
        .ok()
        .flatten(),
        None => None,
    };
    let document = svg(payload, hero_art.as_deref());
    tokio::task::spawn_blocking(move || rasterize(&document))
        .await
        .map_err(|error| RenderError::Failed(error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::UtcDateTime;
    use crate::end_step::model::{
        ConditionCount, PaceRecap, PlaygroupRecap, PoliticsRecap, RecordSummary, TableArchetype,
    };

    #[test]
    fn renders_player_share_card_png() {
        let mut payload = RecapPayload {
            year: 2026,
            playgroup_id: 1,
            playgroup_name: "Friday Pod".into(),
            published_at: UtcDateTime::now(),
            expires_at: UtcDateTime::now(),
            linked_player_id: Some(1),
            player: Some(PlayerRecap {
                player_id: 1,
                player_name: "Cody".into(),
                avatar_url: None,
                record: RecordSummary {
                    games: 20,
                    wins: 8,
                    losses: 11,
                    draws: 1,
                    win_rate: 40.0,
                },
                total_minutes: 1200,
                timed_games: 20,
                total_turns: 160,
                turn_games: 20,
                game_nights: 10,
                longest_win_streak: 3,
                longest_active_weeks: 4,
                busiest_month: None,
                games_by_month: vec![],
                signature_deck: None,
                top_decks: vec![],
                distinct_commanders: 3,
                distinct_decks: 4,
                color_exposure: vec![],
                signature_identity: None,
                untouched_colors: vec![],
                cursed_color: None,
                win_conditions: vec![ConditionCount {
                    condition: "combat_damage".into(),
                    label: "Combat Damage".into(),
                    games: 7,
                }],
                loss_conditions: vec![],
                mvp_cards: vec![],
                elo: None,
                politics: PoliticsRecap::default(),
                salt: None,
                pace: PaceRecap {
                    favorite_seat: None,
                    best_seat: None,
                    seats: vec![],
                    fastest_win: None,
                    longest_game: None,
                    average_duration_minutes: Some(60.0),
                    average_turns: Some(8.0),
                },
                archetype: TableArchetype {
                    title: "The Archenemy".into(),
                    tagline: "Three players wasn't enough.".into(),
                    reason: "40% win rate".into(),
                },
            }),
            playgroup: PlaygroupRecap {
                games_count: 20,
                seats_count: 80,
                active_players: 5,
                distinct_commanders: 10,
                total_minutes: 1200,
                total_turns: 160,
                busiest_month: None,
                top_commander: None,
                top_winner: None,
                ironman: None,
                biggest_climber: None,
                top_win_condition: None,
                average_satisfaction: None,
                saltiest_game: None,
            },
            players: vec![],
        };

        let document = svg(&payload, None);
        assert!(document.contains(
            r##"font-size="25" font-weight="bold" fill="#d95b7a">Combat Damage</text>"##
        ));
        let png = rasterize(&document).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

        // Multi-line wrap for longer labels like "On-card Alternate Win Con".
        payload.player.as_mut().unwrap().win_conditions = vec![ConditionCount {
            condition: "alternate_win_con".into(),
            label: "On-card Alternate Win Con".into(),
            games: 4,
        }];
        let long_doc = svg(&payload, None);
        assert!(long_doc.contains("On-card Alternate"));
        assert!(long_doc.contains("Win Con"));
        assert!(
            rasterize(&long_doc)
                .unwrap()
                .starts_with(&[0x89, b'P', b'N', b'G'])
        );
    }
}
