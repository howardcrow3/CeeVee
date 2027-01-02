-- Headhunters and recruiting firms. A recruiter is a person in the Network list; a recruiting firm
-- is a company that places people at other companies, so it is never itself a job or an employer.
ALTER TABLE contact ADD COLUMN is_recruiter INTEGER NOT NULL DEFAULT 0 CHECK (is_recruiter IN (0,1));
ALTER TABLE company ADD COLUMN is_recruiting_firm INTEGER NOT NULL DEFAULT 0 CHECK (is_recruiting_firm IN (0,1));
