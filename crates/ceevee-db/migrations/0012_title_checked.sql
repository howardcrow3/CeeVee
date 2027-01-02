-- Set once CeeVee has tried to read a better title for an email-found job from the job link in
-- the message, so a link that does not work is not fetched again on every launch.
ALTER TABLE posting ADD COLUMN title_checked INTEGER NOT NULL DEFAULT 0;
