-- Seasonal year-in-review ("End Step") snapshots, generated per playgroup by an
-- administrator in December and automatically hidden from members once `expires_at` passes.
CREATE TABLE end_step_recaps (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  playgroup_id INTEGER NOT NULL,
  year INTEGER NOT NULL,
  published_at TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  generated_by_user_id INTEGER,
  games_count INTEGER NOT NULL DEFAULT 0,
  players_count INTEGER NOT NULL DEFAULT 0,
  playgroup_payload TEXT NOT NULL,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  CONSTRAINT end_step_recaps_playgroup_id_fkey FOREIGN KEY (playgroup_id) REFERENCES playgroups(id) ON DELETE CASCADE,
  CONSTRAINT end_step_recaps_generated_by_user_id_fkey FOREIGN KEY (generated_by_user_id) REFERENCES users(id) ON DELETE SET NULL
);

CREATE UNIQUE INDEX end_step_recaps_playgroup_year_index ON end_step_recaps (playgroup_id, year);
CREATE INDEX end_step_recaps_playgroup_expires_index ON end_step_recaps (playgroup_id, expires_at);

CREATE TABLE end_step_player_recaps (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  recap_id INTEGER NOT NULL,
  player_id INTEGER NOT NULL,
  games_count INTEGER NOT NULL DEFAULT 0,
  payload TEXT NOT NULL,
  inserted_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  CONSTRAINT end_step_player_recaps_recap_id_fkey FOREIGN KEY (recap_id) REFERENCES end_step_recaps(id) ON DELETE CASCADE,
  CONSTRAINT end_step_player_recaps_player_id_fkey FOREIGN KEY (player_id) REFERENCES players(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX end_step_player_recaps_recap_player_index ON end_step_player_recaps (recap_id, player_id);
CREATE INDEX end_step_player_recaps_player_id_index ON end_step_player_recaps (player_id);

CREATE TRIGGER audit_end_step_recaps_insert AFTER INSERT ON end_step_recaps
BEGIN
  INSERT INTO audit_changes (operation_id, entity, entity_id, before_json, after_json, inserted_at)
  VALUES (
    (SELECT operation_id FROM audit_context WHERE id = 1),
    'end_step_recaps',
    CAST(NEW.id AS TEXT),
    NULL,
    json_object(
      'id', NEW.id,
      'playgroup_id', NEW.playgroup_id,
      'year', NEW.year,
      'published_at', NEW.published_at,
      'expires_at', NEW.expires_at,
      'generated_by_user_id', NEW.generated_by_user_id,
      'games_count', NEW.games_count,
      'players_count', NEW.players_count,
      'inserted_at', NEW.inserted_at,
      'updated_at', NEW.updated_at
    ),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  );
END;

CREATE TRIGGER audit_end_step_recaps_update AFTER UPDATE ON end_step_recaps
WHEN OLD.id IS NOT NEW.id
  OR OLD.playgroup_id IS NOT NEW.playgroup_id
  OR OLD.year IS NOT NEW.year
  OR OLD.published_at IS NOT NEW.published_at
  OR OLD.expires_at IS NOT NEW.expires_at
  OR OLD.generated_by_user_id IS NOT NEW.generated_by_user_id
  OR OLD.games_count IS NOT NEW.games_count
  OR OLD.players_count IS NOT NEW.players_count
  OR OLD.inserted_at IS NOT NEW.inserted_at
BEGIN
  INSERT INTO audit_changes (operation_id, entity, entity_id, before_json, after_json, inserted_at)
  VALUES (
    (SELECT operation_id FROM audit_context WHERE id = 1),
    'end_step_recaps',
    CAST(NEW.id AS TEXT),
    json_object(
      'id', OLD.id,
      'playgroup_id', OLD.playgroup_id,
      'year', OLD.year,
      'published_at', OLD.published_at,
      'expires_at', OLD.expires_at,
      'generated_by_user_id', OLD.generated_by_user_id,
      'games_count', OLD.games_count,
      'players_count', OLD.players_count,
      'inserted_at', OLD.inserted_at,
      'updated_at', OLD.updated_at
    ),
    json_object(
      'id', NEW.id,
      'playgroup_id', NEW.playgroup_id,
      'year', NEW.year,
      'published_at', NEW.published_at,
      'expires_at', NEW.expires_at,
      'generated_by_user_id', NEW.generated_by_user_id,
      'games_count', NEW.games_count,
      'players_count', NEW.players_count,
      'inserted_at', NEW.inserted_at,
      'updated_at', NEW.updated_at
    ),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  );
END;

CREATE TRIGGER audit_end_step_recaps_delete AFTER DELETE ON end_step_recaps
BEGIN
  INSERT INTO audit_changes (operation_id, entity, entity_id, before_json, after_json, inserted_at)
  VALUES (
    (SELECT operation_id FROM audit_context WHERE id = 1),
    'end_step_recaps',
    CAST(OLD.id AS TEXT),
    json_object(
      'id', OLD.id,
      'playgroup_id', OLD.playgroup_id,
      'year', OLD.year,
      'published_at', OLD.published_at,
      'expires_at', OLD.expires_at,
      'generated_by_user_id', OLD.generated_by_user_id,
      'games_count', OLD.games_count,
      'players_count', OLD.players_count,
      'inserted_at', OLD.inserted_at,
      'updated_at', OLD.updated_at
    ),
    NULL,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  );
END;
