-- Planning fields on an application: a deadline (for example an offer's answer date), a date to
-- follow up, and how excited the person is about it (1 to 5 stars). Dates are YYYY-MM-DD.
ALTER TABLE application ADD COLUMN deadline TEXT;
ALTER TABLE application ADD COLUMN follow_up_on TEXT;
ALTER TABLE application ADD COLUMN excitement INTEGER CHECK (excitement IS NULL OR excitement BETWEEN 1 AND 5);
