//! End Step year-in-review generation, snapshot stability, expiration, playgroup scoping,
//! and share-card PNG rendering.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::assert_is_empty
)]

use crate::support;

use serde_json::{Value, json};
use support::TestApp;

#[tokio::test]
async fn end_step_lifecycle_generation_expiry_and_share_card() {
    let app = TestApp::new().await;
    let admin = app.unique_admin().await;
    app.log_in_sudo(&admin).await;

    // Cards for art / game-changer resolution.
    app.card(
        "muldrotha",
        "Muldrotha, the Gravetide",
        &["U", "B", "G"],
        json!({"art_crop": "https://cards.scryfall.io/art_crop/front/a/b/ab000000-0000-0000-0000-000000000001.jpg"}),
        true,
    )
    .await;
    app.card(
        "krenko",
        "Krenko, Mob Boss",
        &["R"],
        json!({"art_crop": "https://cards.scryfall.io/art_crop/front/a/b/ab000000-0000-0000-0000-000000000002.jpg"}),
        true,
    )
    .await;
    app.card("rhystic", "Rhystic Study", &["U"], json!({}), false)
        .await;

    let alice = app
        .player_with(json!({"name": "Alice"}), Some(admin.id))
        .await;
    let bob = app.player("Bob").await;
    let carol = app.player("Carol").await;

    let alice_deck = app
        .deck_with(json!({
            "player_id": alice.id,
            "name": "Graveyard Value",
            "commander_card_id": "muldrotha",
            "commander_name": "Muldrotha, the Gravetide",
            "color_identity": "UBG"
        }))
        .await;
    let bob_deck = app
        .deck_with(json!({
            "player_id": bob.id,
            "name": "Goblin Swarm",
            "commander_card_id": "krenko",
            "commander_name": "Krenko, Mob Boss",
            "color_identity": "R"
        }))
        .await;

    // Seed 3 games in 2026 and 1 in 2025 (2025 should carry Elo in, not count as a 2026 game).
    app.game(
        json!({
            "played_at": "2025-11-15T20:00:00Z",
            "duration_minutes": 50,
            "turns": 8,
            "win_condition": "combat_damage",
            "seats": [
                {"player_id": alice.id, "deck_id": alice_deck.id, "seat": 1, "result": "win", "kills": 2, "satisfaction": 5},
                {"player_id": bob.id, "deck_id": bob_deck.id, "seat": 2, "result": "loss", "eliminated_by_player_id": alice.id, "satisfaction": 3},
                {"player_id": carol.id, "seat": 3, "result": "loss", "eliminated_by_player_id": alice.id, "satisfaction": 4}
            ]
        }),
        None,
    )
    .await;

    for (played_at, winner, dur, turns, cond, sat_a, sat_b) in [
        (
            "2026-03-10T20:00:00Z",
            "alice",
            45,
            7,
            "infinite_combo",
            5,
            2,
        ),
        (
            "2026-03-18T20:00:00Z",
            "alice",
            70,
            10,
            "combat_damage",
            4,
            4,
        ),
        ("2026-06-05T20:00:00Z", "bob", 90, 12, "combat_damage", 3, 5),
    ] {
        let (res_a, res_b, elim_a, elim_b, kills_a, kills_b) = if winner == "alice" {
            ("win", "loss", Value::Null, json!(alice.id), 2, 0)
        } else {
            ("loss", "win", json!(bob.id), Value::Null, 0, 2)
        };
        app.game(
            json!({
                "played_at": played_at,
                "duration_minutes": dur,
                "turns": turns,
                "win_condition": cond,
                "seats": [
                    {
                        "player_id": alice.id,
                        "deck_id": alice_deck.id,
                        "seat": 1,
                        "result": res_a,
                        "kills": kills_a,
                        "eliminated_by_player_id": elim_a,
                        "mvp_card_id": "rhystic",
                        "mvp_card_name": "Rhystic Study",
                        "satisfaction": sat_a
                    },
                    {
                        "player_id": bob.id,
                        "deck_id": bob_deck.id,
                        "seat": 2,
                        "result": res_b,
                        "kills": kills_b,
                        "eliminated_by_player_id": elim_b,
                        "satisfaction": sat_b
                    },
                    {
                        "player_id": carol.id,
                        "seat": 3,
                        "result": "loss",
                        "satisfaction": 4
                    }
                ]
            }),
            None,
        )
        .await;
    }

    // Before generation, status is inactive and /api/end-step returns 404.
    let status = app.get("/api/end-step/status").await.assert_json(200);
    assert_eq!(status["data"]["active"], false);
    app.get("/api/end-step").await.assert_json(404);
    app.get("/api/end-step/card").await.assert_json(404);

    // Non-admin cannot run generation.
    let member = app.unique_member().await;
    app.log_in(&member).await;
    app.post("/api/admin/end-step", json!({"year": 2026}))
        .await
        .assert_json(403);

    // Admin generates End Step 2026 with a far-future expiration.
    app.log_in_sudo(&admin).await;
    let created = app
        .post(
            "/api/admin/end-step",
            json!({"year": 2026, "expires_at": "2099-01-15"}),
        )
        .await
        .assert_json(201);
    assert_eq!(created["data"]["year"], 2026);
    assert_eq!(created["data"]["recaps"].as_array().unwrap().len(), 1);
    let recap_id = created["data"]["recaps"][0]["id"].as_i64().unwrap();
    assert_eq!(created["data"]["recaps"][0]["games_count"], 3);
    assert_eq!(created["data"]["recaps"][0]["players_count"], 3);
    assert_eq!(created["data"]["recaps"][0]["active"], true);

    // Status is now active with personal recap.
    let status = app.get("/api/end-step/status").await.assert_json(200);
    assert_eq!(status["data"]["active"], true);
    assert_eq!(status["data"]["year"], 2026);
    assert_eq!(status["data"]["has_personal"], true);

    // Full recap payload contains all sections for Alice.
    let recap = app.get("/api/end-step").await.assert_json(200);
    let data = &recap["data"];
    assert_eq!(data["year"], 2026);
    assert_eq!(data["playgroup"]["games_count"], 3);
    assert_eq!(data["playgroup"]["active_players"], 3);
    assert_eq!(data["player"]["player_name"], "Alice");
    assert_eq!(data["player"]["record"]["games"], 3);
    assert_eq!(data["player"]["record"]["wins"], 2);
    assert_eq!(data["player"]["total_minutes"], 205);
    assert_eq!(data["player"]["total_turns"], 29);
    assert_eq!(data["player"]["longest_win_streak"], 2);
    assert_eq!(data["player"]["busiest_month"]["month"], "2026-03");
    assert_eq!(
        data["player"]["signature_deck"]["commander_name"],
        "Muldrotha, the Gravetide"
    );
    assert_eq!(data["player"]["signature_identity"]["name"], "Sultai");
    assert_eq!(data["player"]["mvp_cards"][0]["name"], "Rhystic Study");
    assert_eq!(data["player"]["mvp_cards"][0]["mentions"], 3);
    // Elo carried in from 2025 win (> 1000).
    assert!(data["player"]["elo"]["start"].as_i64().unwrap() > 1000);
    assert_eq!(data["player"]["politics"]["total_kills"], 4);
    assert_eq!(data["player"]["politics"]["nemesis"]["name"], "Bob");
    assert_eq!(data["player"]["politics"]["favorite_victim"]["name"], "Bob");
    assert_eq!(
        data["player"]["politics"]["nemesis_commander"]["name"],
        "Krenko, Mob Boss"
    );
    assert!(data["player"]["salt"]["my_average"].as_f64().is_some());
    assert!(
        data["player"]["salt"]["opponent_average"]
            .as_f64()
            .is_some()
    );
    assert_eq!(data["player"]["pace"]["favorite_seat"]["seat"], 1);
    assert_eq!(
        data["player"]["pace"]["fastest_win"]["duration_minutes"],
        45
    );
    assert_eq!(
        data["player"]["pace"]["longest_game"]["duration_minutes"],
        90
    );
    assert!(data["player"]["archetype"]["title"].as_str().is_some());

    // Can also view another player's snapshot inside the same playgroup.
    let bob_recap = app
        .get(&format!("/api/end-step?player_id={}", bob.id))
        .await
        .assert_json(200);
    assert_eq!(bob_recap["data"]["player"]["player_name"], "Bob");
    assert_eq!(bob_recap["data"]["player"]["record"]["wins"], 1);

    // Share card returns a valid PNG.
    let card = app.get("/api/end-step/card").await;
    assert_eq!(card.status, 200);
    assert_eq!(card.header("content-type"), Some("image/png"));
    assert!(card.body.starts_with(&[0x89, b'P', b'N', b'G']));

    // Snapshot is frozen: adding a later game in 2026 does not change the saved recap until
    // an admin re-runs generation.
    app.game(
        json!({
            "played_at": "2026-12-20T20:00:00Z",
            "seats": [
                {"player_id": alice.id, "seat": 1, "result": "loss"},
                {"player_id": bob.id, "seat": 2, "result": "win"}
            ]
        }),
        None,
    )
    .await;
    let frozen = app.get("/api/end-step").await.assert_json(200);
    assert_eq!(frozen["data"]["playgroup"]["games_count"], 3);

    // Expire immediately via admin PATCH -> disappears for members right away.
    let expired = app
        .patch(
            &format!("/api/admin/end-step/{recap_id}"),
            json!({"expire_now": true}),
        )
        .await
        .assert_json(200);
    assert_eq!(expired["data"]["active"], false);

    let after_expire = app.get("/api/end-step/status").await.assert_json(200);
    assert_eq!(after_expire["data"]["active"], false);
    app.get("/api/end-step").await.assert_json(404);
    app.get("/api/end-step/card").await.assert_json(404);

    // Admin list still shows the expired snapshot, and deleting removes it.
    let listed = app.get("/api/admin/end-step").await.assert_json(200);
    assert_eq!(listed["data"].as_array().unwrap().len(), 1);
    let deleted = app.delete(&format!("/api/admin/end-step/{recap_id}")).await;
    assert_eq!(deleted.status, 204);
    let empty = app.get("/api/admin/end-step").await.assert_json(200);
    assert_eq!(empty["data"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn end_step_validation_and_multi_playgroup_isolation() {
    let app = TestApp::new().await;
    let admin = app.unique_admin().await;
    app.log_in_sudo(&admin).await;

    // Invalid year and invalid date return 422.
    app.post("/api/admin/end-step", json!({"year": 1995}))
        .await
        .assert_json(422);
    app.post(
        "/api/admin/end-step",
        json!({"year": 2026, "expires_at": "not-a-date"}),
    )
    .await
    .assert_json(422);

    // Create a second playgroup; generating only for playgroup 2 leaves playgroup 1 inactive.
    let pg2 = app
        .post("/api/admin/playgroups", json!({"name": "Sunday Pod"}))
        .await
        .assert_json(201);
    let pg2_id = pg2["data"]["id"].as_i64().unwrap();

    app.post(
        "/api/admin/end-step",
        json!({"year": 2026, "expires_at": "2099-01-15", "playgroup_id": pg2_id}),
    )
    .await
    .assert_json(201);

    let status_pg1 = app.get("/api/end-step/status").await.assert_json(200);
    assert_eq!(status_pg1["data"]["active"], false);
}
