# Chrome Web Store listing for the CeeVee extension

Paste these into the developer dashboard: Google has no way to send listing text or pictures automatically. The extension itself is uploaded by the Release workflow (`docs/RELEASE_SETUP.md`, "Chrome Web Store").

**Never list job systems or job boards at length in the name, summary or description.** Google rejected 0.2.17 and
0.2.17.1 on 2026-12-27 for "Keyword Spam" (Yellow Argon) and quoted the long "Works on Greenhouse, ..." list. Name three
at most and give a count. The full list belongs only in the permission justifications, which reviewers read and shoppers do not see.

## Name
CeeVee

## Summary (max 132 characters)
CeeVee fills out job applications for you. Works with the CeeVee app for Windows and Mac: get it at ceevee.jobs

(The store takes this from the description in `extension/manifest.json`.)

## Category
Productivity

## Website (homepage URL field)
https://ceevee.jobs/

## Support URL
https://ceevee.jobs/support.html#extension

## Description
CeeVee fills out job applications for you, automagically.

You need the CeeVee app. This extension works together with the CeeVee app on your computer.
Get it here: https://ceevee.jobs/#download
For Windows 11 and Macs with Apple silicon. Free for 14 days with every feature, no sign-up and no card. Then a one-time purchase.

Open a job application, press "Fill with CeeVee", and the form is filled out from your CeeVee profile, with your resume attached. You look it over and press Submit.

How to start
1. Get the CeeVee app at https://ceevee.jobs/#download and add your resume.
2. Add this extension. Press Connect on the page that opens, and approve this browser in the CeeVee app.
3. Open a job application and press "Fill with CeeVee" at the bottom right.

It works with more than 20 job application systems, including Greenhouse, Lever and Workday. On any other site, click the CeeVee icon and press "Fill this page".

Save jobs you find: on supported job boards and company careers pages, a button lets you send the listings you are looking at to CeeVee. It only reads the page you opened, and only sends when you click.

Private by design
- It talks only to the CeeVee app on your computer. It makes no requests to any server, and has no analytics. The "Get CeeVee" link opens our website only when you click it.
- It stores one pairing token, and nothing about you. Your profile, resume and answers stay in CeeVee.
- It never presses Submit.

## Privacy policy URL
https://turtlebox.studio/ceevee/privacy/

## Single purpose
Fill in job application forms in the user's browser with data from the CeeVee desktop app running on the same computer, and send job listings the user is viewing to that app when they click.

## Permission justifications
- **storage**: keeps the one pairing token the user approved in the CeeVee app, so they do not have to pair again.
- **Host access to http://127.0.0.1/* and http://localhost/***: lets the extension talk to the CeeVee desktop app on the same computer. This is the only place it sends or receives data.
- **activeTab and scripting**: when the user clicks the CeeVee icon and presses "Fill this page", the same form filler is added to that one tab, so it also works on company career sites that are not on the list below. Nothing runs on those sites otherwise.
- **Content script on the supported application sites** (boards.greenhouse.io, job-boards.greenhouse.io, boards.eu.greenhouse.io, job-boards.eu.greenhouse.io, my.greenhouse.io, jobs.lever.co, jobs.eu.lever.co, jobs.ashbyhq.com, *.myworkdayjobs.com, *.myworkdaysite.com, jobs.smartrecruiters.com, careers.smartrecruiters.com, apply.workable.com, jobs.workable.com, *.bamboohr.com, *.recruitee.com, *.breezy.hr, *.pinpointhq.com, ats.rippling.com, ats.us1.rippling.com, ats.eu1.rippling.com, *.teamtailor.com, *.jobs.personio.de, *.jobs.personio.com, smartapply.indeed.com, apply.indeed.com, www.ziprecruiter.com, www.dice.com, *.icims.com, jobs.jobvite.com, *.taleo.net, *.successfactors.com, *.successfactors.eu, *.sapsf.com, *.sapsf.eu, recruiting.ultipro.com, recruiting2.ultipro.com, recruiting.ultipro.ca, *.rec.pro.ukg.net, *.applytojob.com, recruiting.paylocity.com, myjobs.adp.com, recruiting.adp.com, workforcenow.adp.com/mascsr, *.oraclecloud.com/hcmUI/CandidateExperience): reads the form fields on the page so it knows what to fill, and fills them when the user presses "Fill with CeeVee". Several of these sites open the application as a pop-up or in place on a search page, and company sites embed them in a frame, so the script runs on the whole host and in frames; the button shows only while an application is on the page. It never signs in, creates accounts or submits.
- **Content script on job search and careers pages** (www.indeed.com, www.linkedin.com, *.icims.com, jobs.jobvite.com, *.taleo.net, *.successfactors.com, *.successfactors.eu, *.sapsf.com, *.sapsf.eu, recruiting.ultipro.com, recruiting2.ultipro.com, recruiting.ultipro.ca, *.rec.pro.ukg.net, *.applytojob.com, recruiting.paylocity.com, workforcenow.adp.com, myjobs.adp.com, recruiting.adp.com, *.oraclecloud.com/hcmUI/CandidateExperience): reads the job listings already shown on the page and, only when the user clicks the button, sends them to the CeeVee app on the same computer. LinkedIn moves to its Jobs pages without loading a new page, so the script is present on the whole site but reads only addresses under /jobs. It never loads other pages, scrolls, signs in or clicks for the user.
- **Remote code**: none. All code ships in the package.

## Data usage disclosure (Privacy practices tab)
- Collects: "Personally identifiable information" and "Website content" are handled on the user's computer only, to fill the form the user asked it to fill. Tick only what the dashboard requires, and state that nothing is transmitted off the user's computer.
- Certify: not sold or transferred to third parties; not used for purposes unrelated to the single purpose; not used for creditworthiness or lending.

## Assets
- Icon 128x128: extension/icons/128.png
- Small promo tile 440x280: extension/store/promo-440x280.png
- Screenshots 1280x800 (1 to 5): ready in this folder (`screenshot-1` to `screenshot-4`), captured from the real app and extension with a sample profile.

## Screenshots to capture (1280x800)
1. A Greenhouse or Lever application page with the "Fill with CeeVee" button visible.
2. The same page after filling, with the fields completed.
3. The extension popup showing "Connected".
4. CeeVee's Settings, Browser tab showing "Connected".
Use a sample profile, not a real person's data.
