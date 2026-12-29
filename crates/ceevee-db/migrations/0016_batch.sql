-- Applications the person sends as a batch: CeeVee reads each form first, shows what it would send,
-- and sends only what the person approved.
CREATE TABLE batch_item (
  id INTEGER PRIMARY KEY,
  posting_id INTEGER NOT NULL UNIQUE REFERENCES posting(id) ON DELETE CASCADE,
  state TEXT NOT NULL DEFAULT 'queued'
    CHECK (state IN ('queued','checking','review','approved','sending','sent','needs_you','failed')),
  -- JSON: every question on the form that is not plainly the person's name or contact details, with
  -- the answer to give and who wrote it.
  questions TEXT NOT NULL DEFAULT '[]',
  -- Why it stopped, or something to read before approving, in plain words.
  note TEXT,
  -- The exact documents the person approved. Versions are never edited.
  resume_version_id INTEGER REFERENCES document_version(id) ON DELETE SET NULL,
  cover_letter_version_id INTEGER REFERENCES document_version(id) ON DELETE SET NULL,
  tries INTEGER NOT NULL DEFAULT 0,
  added_at TEXT NOT NULL,
  approved_at TEXT,
  -- When sending started. Kept if it stops half way, because the employer may have received it.
  attempted_at TEXT
);
CREATE INDEX batch_item_state ON batch_item(state, id);
