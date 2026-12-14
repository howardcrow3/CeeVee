-- Chat memory (the older chat_message table was never used): every turn of the conversations with the assistant, so a talk survives leaving the
-- page and restarting the app. `conversation` groups the turns of one talk; "New chat" starts the next.
CREATE TABLE chat_turn (
  id INTEGER PRIMARY KEY,
  conversation INTEGER NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
  text TEXT NOT NULL,
  -- JSON array of short notes shown under an assistant turn (what it did).
  notes TEXT NOT NULL DEFAULT '[]',
  -- Where the answer came from, such as a cloud receipt. Empty for local answers.
  source TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX chat_turn_conversation ON chat_turn(conversation, id);
