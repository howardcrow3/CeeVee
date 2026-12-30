-- The interview guide of one application: how the process works, likely questions, stories from the
-- resume and what to ask. Answers the person writes stay in practice_note.
CREATE TABLE interview_guide (
  application_id INTEGER PRIMARY KEY REFERENCES application(id) ON DELETE CASCADE,
  -- JSON: the guide itself.
  content TEXT NOT NULL,
  -- JSON: what each part was made from, so that only the part that is out of date is made again.
  inputs TEXT NOT NULL,
  made_at TEXT NOT NULL
);
-- Everyone the person will meet. The names come from the employer's emails or from the person.
CREATE TABLE interviewer (
  id INTEGER PRIMARY KEY,
  application_id INTEGER NOT NULL REFERENCES application(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT '',
  -- 1 when the name came from an email.
  from_email INTEGER NOT NULL DEFAULT 0,
  -- 1 when the person took them off the list, so that the same email does not put them back.
  removed INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX interviewer_app ON interviewer(application_id, id);
