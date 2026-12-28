# CeeVee's help articles

Every article lives here once. The app's Help panel, chat and ceevee.jobs/help all read these files.
Howard's rule: **when a feature is added or changed, its article changes in the same pull request.**

## When you change a feature

1. Look it up in `coverage.json`, which says which article covers each page, Settings tab and app command.
2. Update that article. For something new, write an article, or add a line to one that fits, and record it in
   `coverage.json`: `{"articles": ["slug"]}`, `{"todo": "Title of the planned article"}` or
   `{"exempt": "why a person never needs help with this"}`.
3. If the change needs no help update, add this line to a commit message in the pull request:
   `Help: not needed, <why>`

Checks that fail otherwise: `apps/desktop/ui/src/lib/help.test.ts` (new commands, pages and tabs; names that are no
longer in the app; dead links) and `scripts/help-current.mjs` (screens changed, help not).

## Writing an article

- One file per article, `slug.md`. The slug is its web address, so do not rename it.
- Front matter: `title`, `summary` (one sentence), `group`, `order` (place in its group). Optional `asked`: words people type
  that the title and summary do not have, such as "price" for the trial article. Search and chat use it to find the article.
- Chat reads the first part of an article to answer questions, so put the answer near the top.
- Put the steps first, then "Good to know". Write for someone who has never seen CeeVee. Short, plain sentences.
- **Bold is for words a person sees in CeeVee**, exactly as written there. The test looks each one up in the app's
  source. Put words from other apps and websites in "quotes", and use *italics* for the lead-in of a list item.
- Tables, numbered steps, bullets, links, bold, italics and `code` for paths. Nothing else, so every place that shows it can.
- Never name the AI model. Say "additional components".
- Files named `guide-*.md` are the job search guides: general advice first, ending with "In CeeVee". No statistics without a source.
- Say only what the app does today. Describe a feature when it is merged, not before.
