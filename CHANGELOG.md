# Changelog

User-facing notes, one section per release. The release workflow copies the section whose heading matches the tag (for example `## 1.0.0`).

## Unreleased

## 0.2.22

- Jobs: a new Pay column shows the pay a posting states. A + after it means the job also offers extras such as a bonus, equity or commission, and a dash means the posting states no pay.
- New: an interview guide. When an email gives an interview time, CeeVee writes a guide for that job: how their process works and where each step came from, questions to expect with the story from your own work history that fits each one, and what to ask. It lists everyone you will meet, with questions for each person, and you can add or correct names. Open it from Applications.
- The guide says what the company does: a short summary and a few facts from the posting and the company's own website, each with the page it came from. It links to their press page and to a news search. If CeeVee picked the wrong website, type the right one.
- The guide gives you news to bring up: what is new at the company, in a few lines each, with ideas for what to say or ask and links to the articles. It is there when you open the guide, and fresh the day before.
- The guide opens Google Calendar with the interview filled in, or makes a file for any other calendar, and puts the time, the people, your stories and your questions on one page to print.
- Fixed: CeeVee now waits until its database is fully closed before it restarts to restore a backup or delete your data. Before, a restore or delete could sometimes run into a file still in use.

## 0.2.21

- Fixed: newsletters, offers and account notices were attached to an application just because they came from, or named, the company. An email now has to be about your application. Ones already attached by mistake come off the next time CeeVee checks your mail; nothing changes in your mailbox.
- Fixed: a page an email linked to, such as "Interview Guide", could become the job title. Those jobs show the role as not known, so you can fill it in.
- Browser extension: after you send the jobs on a page, the button now leads to them. Review them in CeeVee opens Jobs on just those jobs, ticked and ready for Start application or Add to batch. Jobs you already sent are not offered again. Needs the updated extension.

## 0.2.20

- Batch: a box that says only "Acknowledge" or "I agree" now shows the full text you would be agreeing to. If CeeVee cannot read that text, it leaves the application to you.
- Batch: questions where you tick several boxes, such as the cities you could work in or the languages you speak, are now one question you answer in CeeVee. Before, an application with one of these had to be finished by hand.
- Fixed: a form that takes a moment to appear could be reported as missing.

## 0.2.19

- New: apply to many jobs with one approval. In Jobs, tick the ones you want and choose Add to batch. CeeVee writes a resume and cover letter for each, reads its form and drafts the answers it can. You read what would be sent, answer what is left and approve, and CeeVee sends them one at a time.
- The batch sends at most 10 applications a day and waits 30 days before applying to the same company again; you can change both. You can pause it at any time. It never sends anything you did not approve, stops if a form or document changed after you approved it, and never resends one that may have gone through unless you say it did not.
- Fixed: with several applications open in the browser at once, submitting one could close the others.
- Each job now has one tailored resume and one cover letter. Writing one again adds a version to it instead of a second copy with the same name, and Undo brings the old one back. Start application uses the ones you already have, with your edits, and only writes what is missing.
- "Tell CeeVee what you want" now works for tailored resumes too, not only for cover letters.
- Profile and Documents say plainly which changes reach which documents, and "Rebuild my base resume now" is always there on Profile.
- Help is now inside CeeVee, with 66 articles and job search guides: press Help at the top right for the article about the page you are on, a search, and every other article. It works offline. Settings and some error messages open the right article too. Chat answers questions about CeeVee from the same articles and links to the one it used.
- Tips: a short tip now and then, at the moment it helps. At most one a day, each only once, never during setup. All of them are under Help, and Settings > General turns them off.
- Restore a backup: Settings > Backups now has Restore beside each backup, and Restore from a file for one kept somewhere else, so you can also move CeeVee to a new computer. What you have now is backed up first, and your license stays as it is.
- Delete all my data: Settings > Privacy and about can now delete everything CeeVee keeps on your computer and sign you out of Gmail and job sites. Your license stays.
- Save as Word: Documents can now save a resume or letter as a Word file as well as a PDF.
- Settings > General has a switch for whether CeeVee opens when you sign in to your computer.
- Applications: CeeVee now answers more of the everyday questions. It fills in your state, country, preferred name, current job and employer from your profile, and picks your city from lists that search as you type.
- Profile, Common application questions: new ones for being 18 or older, relocating, working from the office and how you hear about jobs. You can also let CeeVee look at your work history when a form asks if you worked at that company before.
- Profile, Common application questions: you can let CeeVee accept an employer's privacy notice and confirm your answers are true. Both are off until you turn them on, and you see each one before you submit. Anything else that asks for your agreement, such as arbitration, text messages or not using AI, is always left for you.
- Browser extension: on a job you saved in CeeVee, it now attaches the resume and cover letter made for that job. Before, it always attached your base resume.
- Fixed: a tick box named "LinkedIn" or "Website" could be listed as filled in when nothing was ticked.

## 0.2.18

- Browser extension: if the CeeVee app is not on the computer yet, the extension now links to it, and installing the extension opens a short page that walks through getting the app and connecting.
- Fixed: a question about needing sponsorship "to be authorized to work" could get your work authorization answer instead of your sponsorship one, and a question about working in another country could get your answer for the United States. This also affected the browser extension. Both now get the right answer or are left for you.
- Start application now opens the form itself for Ashby and Lever jobs, and for Greenhouse jobs that a company shows on its own site. Before, it opened the job description and found nothing to fill in.
- CeeVee no longer attaches a resume tailored for a different job. If this job has no tailored resume, it uses your base resume.
- When an AI-written resume or cover letter mentions something your profile does not, CeeVee tells you before you submit, and Apply automatically leaves the form for you instead of sending it.
- Browser extension: it is now in the Chrome Web Store, so setup is one Install button instead of loading a folder yourself, and your browser keeps it up to date. If you loaded it from a folder before, remove that copy in your browser's extensions page, install the store one and connect it again.
- Setup now has the browser extension as its own step, and Home, Jobs, Applications and each job's apply buttons remind you to add it until a browser is connected. You can dismiss the reminder.

## 0.2.17

- Applications: a new "Move to Network" button on entries CeeVee found in your email puts a headhunter or search firm contact in Network and removes the entry. Older entries from search firms that name no role move there by themselves.
- New job source: USAJOBS, the US federal government's job site. It is searched for jobs that fit your job types; each job links to its official announcement and is credited to USAJOBS. Turn it on or off in Settings > Job sites.
- Turtle AI cloud now works during the free trial: 100 free credits per computer, enough for one job application (a tailored resume and a cover letter). No license is needed. CeeVee also installs the local AI in the background and uses it, with a note saying so, when the free credits run out.
- Start application now picks from Greenhouse's dropdowns instead of typing into them, and attaches your resume there. A dropdown that did not take the answer is handed back to you, not listed as filled.

## 0.2.16

- Profile: a new "Common application questions" section for work authorization, sponsorship, citizenship or visa status, military and veteran status, gender, Hispanic or Latino, race and disability. Every question is optional, with "Prefer not to answer" where it applies, and CeeVee never guesses: a question you leave unanswered is left for you on the form. These answers stay out of your resumes and out of the MCP server.
- New job sources. Gem and Oracle Recruiting job boards are now read directly (paste a jobs.gem.com link or an Oracle careers link in Companies or Add a job board). Remote OK, We Work Remotely and Himalayas are searched for jobs that fit your job types; each job is credited to its site and links back to it. Turn them on or off in Settings > Job sites.

- Browser extension: "Fill with CeeVee" now appears on every address of every job system CeeVee knows, including applications that open as a pop-up in MyGreenhouse or in place on jobs.workable.com, European Greenhouse and Lever boards, and Indeed, ZipRecruiter and Dice applications. It also attaches your resume and picks from dropdowns on new Greenhouse forms.
- Browser extension: radio buttons and Yes / No buttons are now filled from your saved answers, and ones CeeVee has no answer for are listed for you.
- Start application now fills radio buttons and Yes / No buttons too, waits for forms that appear a moment after the page (Ashby), and hands back any answer the page did not accept instead of listing it as filled.
- Saved answers about race, gender, disability, military service and visas are matched to each form's own wording, such as "Prefer not to answer" to "I don't wish to answer". When no choice clearly fits, the question is left for you.
- An answer is only picked from a list when exactly one choice fits, so "Male" can no longer match "Female".
- Browser extension: on any other site, click the CeeVee icon and press "Fill this page".
- Browser extension: the LinkedIn "Send jobs" button no longer goes missing when you reach Jobs from another LinkedIn page.
- Companies on Lever's European servers, Workday's myworkdaysite.com and boards embedded in a company's own site can now be watched from a pasted link.

## 0.2.15

- Start application no longer fails with a browser lock error; if the browser profile was left locked, CeeVee clears it or joins the open browser.
- Errors on every page are now one plain sentence with a way to fix it (Try again, Open Settings, Get Chrome), not raw backend text.

## 0.2.14

- Jobs no longer lists jobs you have applied to; they are in Applications.
- Applications opens as a list, and as the board only if the board was the last view you chose.
- Mark applied on Jobs now works and links the real job instead of failing.
- Network: headhunters and recruiting firms are identified.

## 0.2.13

- Home: click a job under Best new matches to open it, or an application under Your applications to see its details.

## 0.2.12

- The chat button now sits at the top right, beside the chat panel it opens and closes.
- Jobs list: the columns stay the same width while you scroll, instead of switching format.

## 0.2.11

- Changing a document or a reply draft is now done in the chat on the right too, so every page has one chat, beside it. Open a document or a message and tell the chat what to change.

## 0.2.10

- The chat on the right now fills in whatever form is on the page: your profile, a new job, an application, a job type or a company to watch. Open a form and just tell the chat; say Ask something else to talk about anything else. Side panels now sit beside the chat instead of on top of it, and the extra chat boxes inside pages are gone.

## 0.2.9

- Every list now has one Import button with a menu, instead of a row of import buttons: Jobs, Applications, Network and Documents.
- Network shows how many people you know and who to reach out to, and its panels match the rest of the app. Inbox and Documents got the same raised panels.

## 0.2.8

- CeeVee has a new look. Panels are raised, fields sit in soft wells, the main button is gold, and every page in the sidebar has an icon. Light and dark both follow it.
- Chat is now a panel on the right of every page. Open it with Ask CeeVee in the sidebar and keep it beside whatever you are doing. The first page is now Home, with your new jobs, applications and job types at a glance.
- You add a job, company or application by typing in the blank row at the top of the list. Details open in a panel that slides in from the right, so you never leave the page. Job types are cards.
- There are no Save buttons any more. What you type in documents, reply drafts, job types and applications is kept as you go.
- Where a message tells you what to do, such as add a company or import contacts, the words themselves are now links.
- Setup now has three stages: bring in your story, choose what to look for, start searching. Anything you skip waits under Left for later. Setup sits at the top of the sidebar until you finish or skip it, and you can run it again from Settings.
- Send feedback opens in a side panel.

## 0.2.7

- Settings > General now has a Version and updates section with a Check for updates button.
- CeeVee can now submit an application for you. After it fills a form in, ask it in chat to submit, and it asks you first. A new Applying switch in Settings lets it fill in and submit by itself, and it still stops when an answer is missing, when pay or work authorization needs a look, or when a sign-in page or CAPTCHA is in the way. You sign in to job sites yourself in the window CeeVee opens.

## 0.2.6

- CeeVee now searches Dice and ZipRecruiter through their own official connectors, using your job types. Only jobs that fit a job type show up, like everywhere else.
- CeeVee can now fill Indeed Apply and ZipRecruiter 1-Click forms like any other application. Whether it submits is up to your approval levels.
- Job sites have a new section in Settings. Turn Dice, ZipRecruiter and Indeed on or off, and sign in to Indeed on its own page (CeeVee never sees your password).

## 0.2.5

- Job type suggestions are cleaner. CeeVee no longer suggests junk job types made from email subjects or boilerplate, and each suggestion has a Dismiss button so you can wave away ones you don't want.
- Jobs found in your mail now have a Keep all button, so you can keep every one of them with a single click instead of one at a time.

## 0.2.4

- Claude and ChatGPT can now see your network contacts (names, companies and tiers only, never emails, phone numbers or notes), and can ask CeeVee to track an application, correct an application's job title or hide several jobs. Each request waits in Waiting on you until you approve it.

- Jobs only show up when they fit one of your job types. Searches of company boards (including companies found in your email) keep only postings that match a job type's titles, words, places and rules, so watching a company no longer floods Jobs. The first time you open Jobs, older board jobs that fit no job type are removed and CeeVee says how many (jobs you saved, applied to or added yourself stay). With no job type, or none that fits, CeeVee suggests job types from your job emails, applications and profile, with one click to add each; chat and outside AI apps can ask for the same suggestions.
- Jobs: Start application now tells you what it is doing. A message pinned to the window shows progress while your cover letter and resume are written, then what was saved, whether the form opened (and why not), and what to do next, with a link to Applications. The job row says "Starting…" meanwhile.
- Jobs: opening a job far down a long list no longer puts its details off-screen at the top. The details panel now stays in view as you scroll.
- Jobs: tick jobs to Start application, Save, Mark applied, Watch company, Open postings, Export CSV or Delete them together (deleting several asks first), and every job row now has a "…" menu with the same actions.
- Jobs: the buttons that remove jobs now say "Delete" and "Delete selected" instead of "Dismiss", and the one that just unticks the list says "Deselect all" instead of "Clear".
- Import jobs from a spreadsheet. On Jobs, choose Import spreadsheet and pick the .xlsx or .csv a job site exported. CeeVee checks that every link still works (progress shows in Downloads), finds the posting again on the company's own job board when a link is dead, skips closed jobs and ones you already have, and adds the rest. The companies in the file are offered for watching. You can also ask in chat, and outside AI apps can propose an import.

## 0.2.3

- Chat now remembers. Your conversation is saved on this computer, so it is still there when you change pages or restart CeeVee, and the assistant sees the last ten turns when it answers. Press New chat to start fresh; the old conversation stays saved.
- Chat knows the app. Ask "where do I put my resume" and it points to the real place (Documents, Resume tab, Upload resume; PDF, DOCX, text or Markdown) instead of inventing a page.
- Companies on hiring systems with no public job feed (iCIMS, Jobvite, Taleo, SuccessFactors, UKG, JazzHR, Paylocity, ADP, Oracle) now say so and offer "Open careers page and capture with the extension". Pasting such a careers link keeps it, the extension reads the jobs already shown on that page when you click its button, and adding the link as a job board follows the same route.
- Capturing from iCIMS lists (inside their frame), Oracle job cards and UKG results now works. ADP lists carry no job links on the page, so ADP says it cannot capture its list yet and points you to Add a job from a link.

## 0.2.2

- The Downloads button now sits in its own row above the page, so it no longer covers buttons such as New job type or Ask CeeVee while something downloads.
- Jobs lists every job it found (it stopped at 200 before), the filter bar wraps instead of cutting off Saved, and the "Start the application" option on Add job fits its box.
- Chat keeps line breaks and list items while an answer is being written, not only after it finishes.
- Settings, Browser: the connect steps read on single lines again.
- AI apps can now suggest changes to your profile: contact details, skills, jobs and schools. Nothing changes until you approve it in the approvals list.
- Profile page: add a job or school by chatting, or change an existing one by chatting, and check it before it goes on the list. Telling the main chat about a job you held or a school you attended opens the same form on the Profile page.
- New Profile page, right under Chat in the sidebar: the one place your contact details, headline, summary, work history, education, skills and links live. Every resume and cover letter is written from it, and each part says which documents use it. Fill it in as a form or by chatting (say "my phone is ..." in the main chat and it opens on the Profile page), or start from a resume you already have. The setup wizard's resume step now points you to it. AI apps can read the same profile.
- Connecting Claude and ChatGPT to CeeVee is now on by default (it only works on this computer, needs a secret and refuses web pages; turn it off in Settings, Claude & ChatGPT). The tab, formerly AI apps, now says Claude & ChatGPT, and explains what ChatGPT can and cannot reach.

- Indeed and LinkedIn: CeeVee reads the job alert emails these sites send you, so the jobs appear in your list without CeeVee ever visiting the sites. Turn on an alert for your search on the site and CeeVee picks it up the next time it checks your inbox.
- New Add a job board on the Companies page (or tell CeeVee in chat, such as "add Indeed"): paste any job site or saved search. CeeVee reads it directly when it can, reads its email alerts when it must, or tells you plainly that it cannot follow the site yet. The site's name (such as indeed.com) and how it was handled are included in the anonymous usage statistics so we know which sites to add next.
- Browser extension: on an Indeed or LinkedIn search you opened yourself, a small CeeVee button sends the jobs shown on the page to CeeVee. It only reads the page in front of you, and only when you click.
- AI apps can now ask CeeVee to set an application's deadline, follow-up date or stars. Nothing changes until you approve it in the approvals list.
- New setup wizard: the first time you open CeeVee it shows the license terms (accept to continue), then walks you through AI setup, Gmail, a job type and your resume. The additional components CeeVee needs start installing in the background as soon as you accept, so you can keep going; progress is under the download button at the top right. The home screen's Continue setup button brings you back. The download button is now a glowing pill with a progress ring and percentage while something downloads, and an arrow flies to it when a download starts.
- CeeVee no longer names the AI model; it says additional components are needed, with the size.
- Turtlebox apps now share the same components folder, so they are installed once. Components CeeVee already downloaded are moved there automatically.

## 0.2.1

- CeeVee now checks for updates on its own, also while it sits in the tray, and shows a banner with Install and restart when a new version is ready. Before, it only looked when you pressed Check for updates in Settings, About.
- Applications: press Export CSV to save every application as a spreadsheet file (company, job title, status, applied and interview dates, place, link). The file imports back into CeeVee, and into other trackers, without losing a row. AI apps can ask for the same list through the local connection.
- When CeeVee finds an update, Settings, About now shows what is new in that version before you install it.

## 0.2.0

- Claude Desktop can now connect to CeeVee: Settings, AI apps shows the settings to paste into Claude Desktop's config file.

- AI apps can now also read your documents and job types, and ask CeeVee to add a job from a link or to run a search. Each request waits in Waiting on you until you approve it.

- AI apps on this computer (optional, off by default): in Settings, AI apps, let Claude Code, Claude Desktop or another AI app read your jobs, applications, companies and profile through a local connection that needs a secret and never leaves this computer. An AI app can ask to change an application's status, but the request waits in Waiting on you until you approve it.

## 0.1.0

- Add a job from a link: on Jobs, press Add job and paste a link to any job posting (or paste the link in the main chat, or say "add this job" with a link). CeeVee reads the posting, using the site's own data for Greenhouse, Lever and most company career pages and the local AI for the rest, and fills in the company, title, place and pay beside a chat where you can correct anything. Choose Add job and apply and CeeVee also writes a cover letter and tailored resume, then opens the application form filled in for you to check and submit. In chat, adding a job and drafting its documents happen at once; opening the form waits in Waiting on you.
- Jobs now show when CeeVee found them: a Found column (Today, Yesterday, 3 days ago, or the date) and the date beside where it was found in the job detail. You can show only jobs found today, in the past 7 days or in the past 30 days, and sort by best fit, newest found or oldest found.
- Add things by chatting, starting with job types and applications (on Applications, Add application opens the same chat beside the form; saying "I applied to Acme as a product manager" in the main chat fills it in): on Job types, New job type opens the form beside a chat. Describe what you want ("product manager jobs in Denver or remote, at least 120k") and CeeVee fills in the form; change anything in the chat or by typing in the form, and the two stay in step. Fields the chat just filled are marked. Nothing is saved until you choose Create or Save. Asking "add a job type for ..." in the main chat now opens that form already filled in.
- Workday: paste a company's Workday careers link on the Companies page and CeeVee reads its jobs along with Greenhouse, Lever and Ashby. Workday lists show the job title and place; the full description is not read yet.
- Companies: a new Companies page lists the companies you care about. Add one by name or by pasting its careers link (or just tell CeeVee in chat, such as "watch Stripe and Figma"), and CeeVee finds its Greenhouse, Lever or Ashby job board by itself. Every search reads those boards, sorts the jobs against your job types, and marks jobs from your companies Watching, listed first at the same match. A search now runs with a job type or a watched company. The built-in starter list of well-known companies is now off unless you turn it on (Companies page or Settings, Job search). Boards you added by hand in Settings move to this list.
- Busy buttons are now easy to see: the button doing the work (Writing, Searching, Checking, Reading) turns gold with a spinner instead of greying out, long reads show a moving bar, and the chat shows animated dots while CeeVee thinks.
- Turtle AI cloud (optional): in setup and in Settings, AI, choose whether CeeVee's AI runs on this computer or in High Turtle's cloud, which writes noticeably stronger resumes and cover letters in seconds. Each feature can stay local or use the cloud, with its credit cost shown. A consent dialog says exactly what is sent and what never is, your phone number and home address can be hidden from anything sent, and every answer says where it came from. If the cloud is busy, offline or out of credits, CeeVee answers on this computer instead, and when the month's credits are used up it stays local until they reset.
- When you keep a job that CeeVee found in your email, its company is now added to your watchlist, so the company is followed up. A company you blocked stays blocked.
- Interview practice: on a job, press Practice for this job to get five likely questions from the posting and your profile, write an answer, and get short coaching feedback from the local AI. Keep any answer as a note with the application so it is there before the real interview.
- Interview invitations in your email now show on the application card with the time, and an Add to calendar button gives you a calendar file with a reminder an hour before and a short list of what to prepare.
- Switching from another tracker is one step: on Applications, press Import list and pick a CSV from Simplify, a spreadsheet or any job tracker. CeeVee finds the Company, Job Title, Status and link columns by name, understands plain status words like "Interviewing" or "Not selected", and never changes or doubles up what is already tracked.
- Tailored resumes open in a one-screen review: what changed from your base resume is highlighted, anything the fact check could not find in your profile or the posting is marked amber, and Accept all saves it. You can still edit the text first.
- Resume check: on a job, see which skills and tools the posting asks for and whether the resume that would be sent already shows them. Skills only in your profile are offered first, and skills you do not have are shown as questions, never added for you.
- Explained matches: each job now says Strong, Possible or Skip with one plain sentence why (for example "Strong fit: title matches product manager, remote; does not mention sql"). Job types can have two hard rules, only remote jobs and a lowest yearly pay, and a job that breaks one is always Skip.
- Companion browser extension (Chrome, Edge, Brave, Firefox), first version: fills application forms on Greenhouse, Lever, Ashby, Workday and similar sites in your own browser, using your CeeVee profile over a connection that never leaves your computer. It never submits.
- Network: a weekly goal for how many people to be in touch with, a 30 day summary of introductions asked, answered and referred, and a list of people who just changed jobs to congratulate.
- Jobs: "Find an introduction" lists the people you know at a job's company (including people who used to work there), writes a short message to start from, and remembers who you asked.
- A Downloads button at the top right shows a count while something is downloading. It opens a panel with filter, Ongoing and Completed, and progress, size, speed, time left, pause and cancel for each. The local AI download uses it, and failed downloads can be retried.
- The account button is now always at the bottom left of the window, however small. Opening it shows the license status (the trial countdown moved here from the top of the page), every settings section, feedback and the theme.

- Network: plan meetings with people, read a short prep note, add them to any calendar (.ics file) and mark them done to log them in the person's history.
- Jobs can be narrowed to one job type with a menu above the list.
- Jobs: tick several rows and dismiss them together; arrow keys or j and k move between rows, x ticks one. Applications: drag a card to another column to change its status.
- Job types can be edited and removed from the Job types screen. Removing one keeps the jobs already found.
- Chat can add a job type or switch one off when you ask (for example, "add a job type for product managers"). It tells you what it changed.
- An Ask CeeVee button on Jobs and Applications opens the chat beside the list. It knows which job you have open.
- CeeVee now opens to a chat. Ask about your jobs and applications and the local AI answers from what CeeVee has found. It can only answer for now, not make changes, and conversations are not saved yet.
- A clearer Sign in with Google button, shown in setup and in Settings under Accounts. It is optional, says it is read-only, and shows a waiting state with Cancel.
- Applications is a board with a column for each stage (Draft, Applied, Screening, Interview, Offer, Closed), the top five cards in each and "+N more". A Table view is one click away, and items waiting on you sit in a strip at the top.
- Network: reminders to get back in touch (close people after 30 days, warm after 90, weak after 180) with "I reached out" and "Not now".
- Jobs is a compact list: one line per job, filters for New and Saved plus a text filter, and a detail panel on the right with the actions for the job you click.
- Network: a people list you can search and sort into close, warm and weak, with contact import from vCard and CSV files (Google, Outlook, phone).
- Job types in the sidebar: each job type is a saved search you can turn on or off with a switch. They replace Kinds of jobs in Settings.
- Settings is now a window with tabs down the left (General, Job search, Accounts, Privacy and about), opened from the account menu.
- A tighter sidebar with an account menu at the bottom left: Settings, Send feedback and a System, Light or Dark theme choice.
- New look: Inter throughout, smaller and tighter controls, rounded corners, and matching light and dark themes.
- First internal builds.
- A 14-day trial, license key entry and a Buy button. After the trial CeeVee is read-only until a license is activated.
- Email tracking: connect Gmail, Outlook, Yahoo, iCloud or any mailbox with an app password. CeeVee reads replies from employers, links them to your applications, updates their status and drafts a reply for you to edit. The new Inbox screen shows it all.
- Optional Google sign-in for Gmail (read-only) where available.
- CeeVee now reads your mail for anything that looks like a job update or a recruiter message, whoever sends it. It starts tracking jobs it finds (for you to confirm or dismiss) and updates the ones you already have. Mail that is not about a job is not stored.

- CeeVee keeps a record of every form it fills in for you: the answers it used, the resume and cover letter it attached, and the job post as it was that day.
- Before you submit an application, CeeVee lists every field it filled, every required field it could not answer, and anything to double check, so nothing goes out blank.
- Your first search now works right away: CeeVee also looks at the job boards of about 30 well-known companies, so you see real openings before you add anything. You can turn this off.
- A new People list keeps the people you know: how you know them, how close you are, notes, and a timeline of every touch. You can bring people in from a LinkedIn export, a vCard file or a contacts CSV, and CeeVee merges duplicates and shows who changed jobs when you import a newer LinkedIn export.
