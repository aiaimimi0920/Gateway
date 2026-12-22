-- Isolated SQLite database, never run against runtime.sqlite3 or PostgreSQL.
CREATE TABLE IF NOT EXISTS debug_control (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    settings BLOB, cleared INTEGER
);
INSERT OR IGNORE INTO debug_control(singleton) VALUES(1);
CREATE TABLE IF NOT EXISTS debug_traces (
    id TEXT PRIMARY KEY NOT NULL, started INTEGER NOT NULL,
    scope TEXT, metadata BLOB NOT NULL, body BLOB NOT NULL,
    size INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS debug_history ON debug_traces(scope,started,id);
CREATE INDEX IF NOT EXISTS debug_rotation ON debug_traces(started);
CREATE INDEX IF NOT EXISTS debug_size ON debug_traces(size);
-- Status only, no link to an object or session. No body or diagnostic data.
CREATE TABLE IF NOT EXISTS debug_removed(id TEXT PRIMARY KEY NOT NULL, reason TEXT NOT NULL);
PRAGMA application_id = 1195655745;
PRAGMA user_version = 1;
