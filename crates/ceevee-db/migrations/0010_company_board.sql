-- A watched company can have a job board CeeVee reads (ats = greenhouse | lever | ashby).
ALTER TABLE company ADD COLUMN board_token TEXT;

-- Boards added by hand in Settings become watched companies.
UPDATE company SET
  ats = (SELECT json_extract(j.value, '$.kind') FROM setting s, json_each(s.value) j
         WHERE s.key = 'search.boards' AND lower(json_extract(j.value, '$.company')) = lower(company.name) LIMIT 1),
  board_token = (SELECT json_extract(j.value, '$.token') FROM setting s, json_each(s.value) j
         WHERE s.key = 'search.boards' AND lower(json_extract(j.value, '$.company')) = lower(company.name) LIMIT 1),
  status = CASE WHEN status = 'blocked' THEN status ELSE 'watchlist' END
WHERE EXISTS (SELECT 1 FROM setting s, json_each(s.value) j
         WHERE s.key = 'search.boards' AND lower(json_extract(j.value, '$.company')) = lower(company.name));

INSERT INTO company (name, status, ats, board_token)
SELECT json_extract(j.value, '$.company'), 'watchlist', json_extract(j.value, '$.kind'), json_extract(j.value, '$.token')
FROM setting s, json_each(s.value) j
WHERE s.key = 'search.boards'
  AND NOT EXISTS (SELECT 1 FROM company c WHERE lower(c.name) = lower(json_extract(j.value, '$.company')));

DELETE FROM setting WHERE key = 'search.boards';
