<script lang="ts">
  import { resolve } from '$app/paths';
  import { onDestroy, onMount } from 'svelte';
  import { commands, type InterviewGuide } from '$lib/bindings';
  import { agoText } from '$lib/applications';
  import { Autosave } from '$lib/autosave.svelte';
  import { saveInterviewFile } from '$lib/calendar';
  import { plainError } from '$lib/errors';
  import { answered, dateText, daysText, FACTS, fitsText, giveIds, namesText, newsSearch, partsMissing, peopleValues, rowsFor, rowsFromChat, siteText, SOURCES, whenText, withBlank, type Row } from '$lib/guide';
  import { localDay } from '$lib/tips';
  import Busy from '$lib/components/Busy.svelte';
  import ChatLayout from '$lib/components/ChatLayout.svelte';
  import EmptyState from '$lib/components/EmptyState.svelte';
  import FormChatBinding from '$lib/components/FormChatBinding.svelte';
  import IntroPanel from '$lib/components/IntroPanel.svelte';
  import SaveStatus from '$lib/components/SaveStatus.svelte';
  import Toggle from '$lib/components/Toggle.svelte';
  import TbIcon from '$lib/turtlebox/TbIcon.svelte';
  import TbSheet from '$lib/turtlebox/TbSheet.svelte';

  const REFRESH_MS = 3000;
  const params = new globalThis.URLSearchParams(globalThis.location?.search ?? '');
  const id = Number(params.get('id'));

  let data = $state<InterviewGuide | null>(null);
  let error = $state('');
  let making = $state(false);
  let looking = $state(false);
  let openQuestion = $state(-1);
  /** Answers typed and not kept yet, by question. */
  let edits = $state<Record<string, string>>({});
  let reading = $state('');
  let rows = $state<Row[]>([]);
  /** The website as it is being corrected, or null while the kept one shows. */
  let address = $state<string | null>(null);
  let day = $state(false);
  let a4 = $state(false);
  let pdf = $state('');
  let timer: number | undefined;

  const g = $derived(data?.guide ?? null);
  const today = localDay();
  const now = new Date();
  const working = $derived(making || (data?.making ?? false));
  const done = $derived(g ? answered(g.questions) : 0);
  const focus = $derived(g ? `Interview guide for ${g.title}${g.company ? ` at ${g.company}` : ''}` : '');

  async function load() {
    try {
      const r = await commands.interviewGuide(id);
      if (r.status !== 'ok') {
        error = plainError(r.error).text;
        return;
      }
      data = r.data;
      if (people.state === 'idle' || people.state === 'saved') rows = rowsFor(r.data.guide.people, rows);
    } catch (e) {
      error = `Running outside the desktop app: ${String(e)}`;
    }
  }

  async function make(fresh: boolean) {
    if (working) return;
    await answers.flush();
    making = true;
    error = '';
    try {
      const r = await commands.interviewGuideMake(id, fresh);
      if (r.status !== 'ok') error = plainError(r.error).text;
    } finally {
      making = false;
      await load();
    }
  }

  async function news() {
    looking = true;
    error = '';
    const r = await commands.interviewGuideNews(id);
    if (r.status !== 'ok') error = plainError(r.error).text;
    looking = false;
    await load();
  }
  async function newsAlways(on: boolean) {
    const r = await commands.companyNewsAlways(on);
    if (r.status !== 'ok') error = plainError(r.error).text;
    await load();
  }

  const answers = new Autosave(async () => {
    for (const [question, answer] of Object.entries(edits)) {
      const r = await commands.interviewGuideAnswer(id, question, answer);
      if (r.status !== 'ok') return plainError(r.error).text;
      await load();
      if (edits[question] === answer) delete edits[question];
    }
    return null;
  });
  function type(question: string, value: string) {
    edits[question] = value;
    answers.touch();
  }

  const people = new Autosave(async () => {
    const sent = rows.map((r) => ({ ...r }));
    const list = sent.filter((r) => r.name.trim() !== '').map((r) => ({ id: r.id, name: r.name, role: r.role }));
    const r = await commands.interviewGuidePeople(id, list);
    if (r.status !== 'ok') return plainError(r.error).text;
    rows = giveIds(rows, sent, r.data);
    return null;
  });
  const site = new Autosave(async () => {
    const typed = address;
    if (typed === null) return null;
    const r = await commands.interviewGuideSite(id, typed);
    if (r.status !== 'ok') return plainError(r.error).text;
    await load();
    return null;
  });
  // The new address shows as typed until CeeVee has read the website.
  $effect(() => {
    if (address !== null && site.state === 'saved' && g && g.about.site !== '' && siteText(g.about.site) === siteText(address.trim())) address = null;
  });

  function edited() {
    rows = withBlank(rows);
    people.touch();
  }
  function remove(key: number) {
    rows = withBlank(rows.filter((r) => r.key !== key));
    people.touch();
  }

  async function feedback(question: string, answer: string) {
    await answers.flush();
    if (answers.state === 'error') return;
    reading = question;
    error = '';
    const r = await commands.interviewGuideFeedback(id, question, answer);
    if (r.status !== 'ok') error = plainError(r.error).text;
    reading = '';
    await load();
  }

  async function google() {
    const r = await commands.interviewGoogleCalendar(id);
    error = r.status === 'ok' ? '' : plainError(r.error).text;
  }
  async function makePdf() {
    pdf = '';
    const r = await commands.interviewDayPdf(id, a4);
    if (r.status === 'ok') pdf = r.data;
    else error = plainError(r.error).text;
  }

  onMount(() => {
    if (!id) return;
    void load().then(() => {
      if (params.get('make') && g && !g.ready) void make(false);
    });
    timer = window.setInterval(() => void load(), REFRESH_MS);
  });
  onDestroy(() => {
    window.clearInterval(timer);
    void answers.flush();
    void people.flush();
    void site.flush();
  });
</script>

{#snippet bar()}
  <div class="titles">
    <span class="label">Interview guide</span>
    <a href={resolve('/applications')}>Back to Applications</a>
  </div>
  <span class="spacer"></span>
  {#if g?.interview_at}
    <button class="ghost" title="Opens Google Calendar with the interview filled in. You save it there." onclick={google}>Add to Google Calendar</button>
    <button class="ghost" title="Makes a file that your calendar app opens" onclick={async () => (error = await saveInterviewFile(id))}>Other calendar</button>
  {/if}
  {#if g?.ready}<button class="ghost" onclick={() => (day = true)}>One page for the day</button>{/if}
{/snippet}

<ChatLayout {bar} {focus}>
{#if error}<p role="alert">{error}</p>{/if}
{#if !id}
  <EmptyState title="Which interview?"><p>Open a guide from <a href={resolve('/applications')}>Applications</a>, on a job that is at the interview stage.</p></EmptyState>
{:else if g}
  <header>
    <h1>{g.title}</h1>
    {#if g.company}<p>{g.company}</p>{/if}
  </header>

  {#if working}<Busy bar>{g.ready ? 'Bringing the guide up to date' : 'Writing your guide. This can take a few minutes on this computer, and you can leave this page.'}</Busy>{/if}

  {#if !g.ready && !working}
    <EmptyState title="No guide yet">
      <p>CeeVee reads the posting, the employer's emails and their website, and picks stories from your resume. You get what the company does, their process, likely questions and what to ask each person.</p>
      <div><button class="primary" onclick={() => make(false)}>Make the guide</button></div>
    </EmptyState>
  {/if}

  <section class="panel facts" aria-label="The interview">
    <div>
      {#if g.interview_at}
        <b class="big">{whenText(g.interview_at)}</b>
        <span>{[daysText(g.interview_at, today), g.format].filter(Boolean).join('. ')}</span>
        <span class="note">This is the time as the email gave it. Check the time zone with them.</span>
      {:else}
        <b class="big">No time yet</b>
        <span>{g.format || 'When an email gives a time, it shows here.'}</span>
      {/if}
    </div>
    {#if g.people.length > 0}
      <div><b>You will meet {namesText(g.people.map((p) => p.name))}</b><span class="note">What to ask each of them is below.</span></div>
    {/if}
    {#if g.questions.length > 0}
      <div>
        <b>{done} of {g.questions.length} answers practiced</b>
        <div class="tb-progress" role="progressbar" aria-label="Answers practiced" aria-valuemin="0" aria-valuemax={g.questions.length} aria-valuenow={done}><i style:width={`${(100 * done) / g.questions.length}%`}></i></div>
      </div>
    {/if}
  </section>

  {#if g.ready && g.company}
    <section class="panel" aria-labelledby="h-about">
      <div class="head"><h2 id="h-about">About {g.company}</h2><SaveStatus save={site} /></div>
      {#if g.about.summary}
        <p>{g.about.summary}</p>
      {:else}
        <p class="note">{working ? 'CeeVee is reading about them.' : 'CeeVee found nothing it could check. Add their website below and it reads that.'}</p>
      {/if}
      {#if g.about.facts.length > 0}
        <ul class="known">
          {#each g.about.facts as f (f.kind)}
            <li>
              <b>{FACTS[f.kind]}</b>
              <span>{f.text}</span>
              {#if f.url}<button class="link" title={`“${f.quote}”`} aria-label={`${FACTS[f.kind]}: open the page this is from`} onclick={() => commands.openPosting(f.url)}>From their website</button>{:else}<span class="note" title={`“${f.quote}”`}>From the posting</span>{/if}
            </li>
          {/each}
        </ul>
      {/if}
      <div class="links">
        {#if g.about.site}<button class="ghost" onclick={() => commands.openPosting(g.about.site)}>Open their website</button>{/if}
        {#if g.about.press}<button class="ghost" onclick={() => commands.openPosting(g.about.press)}>Their press page</button>{/if}
        <button class="ghost" title="Opens Google News in your browser with the company's name" onclick={() => commands.openPosting(newsSearch(g.company))}>Search the news</button>
      </div>
      <label class="site">Their website
        <input type="text" inputmode="url" maxlength="200" placeholder="acme.com" value={address ?? siteText(g.about.site)} oninput={(e) => (address = e.currentTarget.value)} onchange={() => { site.touch(); void site.flush(); }} />
      </label>
      {#if g.about.guessed}<p class="note">CeeVee found this website by the company's name. If it is not theirs, correct it here.</p>{/if}
    </section>
  {/if}

  {#if g.ready && g.company}
    <section class="panel" aria-labelledby="h-news">
      <h2 id="h-news">News to bring up</h2>
      {#if g.news.items.length > 0}
        <ul class="plain">
          {#each g.news.items as n, i (i)}
            <li>
              <b>{n.story.headline}</b>
              <span>{n.story.summary}</span>
              {#if n.say}<span class="say"><b>In the interview:</b> {n.say}</span>{/if}
              <span class="from note">{dateText(n.story.date)}
                {#each n.story.sources as a, k (k)}<button class="link" title={a.title} aria-label={`${n.story.headline}: read it at ${a.outlet || siteText(a.url).split('/')[0]}`} onclick={() => commands.openPosting(a.url)}>{a.outlet || siteText(a.url).split('/')[0]}</button>{/each}
              </span>
            </li>
          {/each}
        </ul>
        <p class="note">Written from the articles by AI. Open one before you bring it up.</p>
      {:else if g.news.looked_on}
        <p class="note">No recent news found. Their website and press page above still give you something to ask about.</p>
      {:else}
        <p>Walk in knowing what is new at {g.company}. You get the recent stories in a few lines each, with ideas for what to say or ask, so it shows you did your homework.</p>
      {/if}
      {#if g.news.always === null}
        <p class="note">After that, CeeVee gets the news before every interview. It sends us the company's name and website. <button class="link" onclick={() => commands.openInfoPage('privacy')}>Privacy notice</button></p>
      {/if}
      <div class="links">
        <button class={g.news.looked_on ? 'ghost' : 'primary'} disabled={looking || working} aria-busy={looking} title={looking ? 'CeeVee is looking now' : working ? 'CeeVee is writing the guide. Try again when it is done.' : ''} onclick={news}>{looking ? 'Looking for news' : g.news.looked_on ? 'Look again' : 'Get the news'}</button>
        {#if g.news.looked_on}<span class="note">Last looked {dateText(g.news.looked_on)}</span>{/if}
      </div>
      {#if g.news.always !== null}
        <div class="switch"><Toggle checked={g.news.always} label="Get fresh news before every interview" onchange={newsAlways} /><span>Get fresh news before every interview</span></div>
      {/if}
    </section>
  {/if}

  {#if g.steps.length > 0}
    <section class="panel" aria-labelledby="h-process">
      <h2 id="h-process">How their process works</h2>
      <ol class="steps">
        {#each g.steps as s, i (i)}
          <li>
            <span class={`mark ${s.stage}`} aria-hidden="true"></span>
            <b>{s.name}</b>
            <span class="when">{s.stage === 'done' ? 'Done' : s.stage === 'next' ? `Next${g.interview_at ? `, ${whenText(g.interview_at)}` : ''}` : 'Later'}</span>
            {#if s.detail}<span>{s.detail}</span>{/if}
            <span class="note" title={s.quote ? `“${s.quote}”` : ''}>{SOURCES[s.source]}</span>
          </li>
        {/each}
      </ol>
      {#if g.website}<button class="link" onclick={() => commands.openPosting(g.website)}>Read how they hire on their website</button>{/if}
    </section>
  {/if}

  <section class="panel" aria-labelledby="h-people">
    <div class="head"><h2 id="h-people">Who you will meet</h2><SaveStatus save={people} /></div>
    <p class="note">CeeVee adds the names it finds in their emails. Add or correct anyone, and it writes questions for you to ask them.</p>
    <ul class="people">
      {#each rows as r (r.key)}
        <li>
          <input aria-label={r.name ? `Name of ${r.name}` : 'Name of someone else you will meet'} placeholder="Add a name" maxlength="80" bind:value={r.name} oninput={edited} />
          <input aria-label={r.name ? `Job title of ${r.name}` : 'Their job title'} placeholder="Job title, if you know it" maxlength="80" bind:value={r.role} oninput={edited} />
          {#if r.name.trim() !== '' || r.id !== null}<button class="ghost" aria-label={`Remove ${r.name || 'this person'}`} onclick={() => remove(r.key)}>Remove</button>{/if}
        </li>
      {/each}
    </ul>
    <FormChatBinding
      form="interviewers"
      values={() => peopleValues(rows)}
      onfill={(u) => { rows = rowsFromChat(u.values, rows); people.touch(); }}
      intro="Tell me who you will meet, such as: Dana Reed, their director of product, and Luis from engineering. I add them to the guide."
      placeholder="Who will you meet?" />
  </section>

  {#if g.ready}
    <div class="cols">
      <div class="wide">
        <section class="panel" aria-labelledby="h-questions">
          <div class="head"><h2 id="h-questions">Questions to expect</h2><SaveStatus save={answers} /></div>
          <p class="note">Guesses from the posting and your resume. The real ones will differ.</p>
          {#each g.questions as q, i (q.question)}
            {@const answer = edits[q.question] ?? q.answer}
            <div class="q">
              <button class="ask" aria-expanded={openQuestion === i} onclick={() => (openQuestion = openQuestion === i ? -1 : i)}>
                <span>{i + 1}. {q.question}</span>
                {#if answer.trim() !== ''}<span class="ok"><TbIcon name="check" size={14} /> Practiced</span>{/if}
                <TbIcon name={openQuestion === i ? 'caret-up' : 'caret-down'} size={14} />
              </button>
              {#if openQuestion === i}
                <div class="open">
                  <div class="pair">
                    {#if q.why}<div><b>Why they may ask</b><p>{q.why}</p></div>{/if}
                    {#if q.fact}<div><b>Your story to use</b><p>{q.story ? `${q.story}: ${q.fact.text}` : q.fact.text}</p><span class="note">{[q.fact.job, q.fact.years].filter(Boolean).join(', ')}</span></div>{/if}
                  </div>
                  <label>Your answer
                    <textarea rows="5" placeholder="Write it the way you would say it" value={answer} oninput={(e) => type(q.question, e.currentTarget.value)}></textarea>
                  </label>
                  <div><button class="ghost" disabled={answer.trim() === '' || reading !== ''} aria-busy={reading === q.question} title={answer.trim() === '' ? 'Write your answer first' : reading !== '' ? 'CeeVee is reading an answer' : ''} onclick={() => feedback(q.question, answer)}>{reading === q.question ? 'Reading' : 'Get feedback'}</button></div>
                  {#if q.feedback}<div class="fb"><b>Feedback</b><p>{q.feedback}</p></div>{/if}
                </div>
              {/if}
            </div>
          {/each}
        </section>
        {#if g.job}
          <section class="panel" aria-labelledby="h-known">
            <h2 id="h-known">Do you know someone there?</h2>
            <IntroPanel job={g.job} />
          </section>
        {/if}
      </div>
      <div class="side">
        {#if g.opening}
          <section class="panel" aria-labelledby="h-opening"><h2 id="h-opening">Say this early</h2><p>{g.opening}</p></section>
        {/if}
        <section class="panel" aria-labelledby="h-stories">
          <h2 id="h-stories">Your stories</h2>
          {#if g.stories.length === 0}
            <p class="note">These come from the work history on your <a href={resolve('/profile')}>Profile</a>. Add what you did in each job, then make the guide again.</p>
          {:else}
            <ul class="plain">
              {#each g.stories as s, i (i)}
                <li><b>{s.title}</b><span>{s.fact.text}</span>{#if s.tell}<span>{s.tell}</span>{/if}<span class="note">{[[s.fact.job, s.fact.years].filter(Boolean).join(', '), fitsText(s, g.questions)].filter(Boolean).join('. ')}</span></li>
              {/each}
            </ul>
          {/if}
        </section>
        {#each g.people as p (p.id)}
          <section class="panel" aria-labelledby={`h-ask-${p.id}`}>
            <h2 id={`h-ask-${p.id}`}>What to ask {p.name}</h2>
            {#if p.role}<p class="note">{p.role}</p>{/if}
            {#if p.asks.length === 0}<p class="note">{working ? 'CeeVee is writing these.' : 'Nothing just for them yet. The questions for anyone fit too.'}</p>{/if}
            <ul class="plain">{#each p.asks as a, i (i)}<li><b>{a.question}</b><span class="note">{a.why}</span></li>{/each}</ul>
          </section>
        {/each}
        {#if g.asks.length > 0}
          <section class="panel" aria-labelledby="h-anyone">
            <h2 id="h-anyone">What to ask anyone</h2>
            <ul class="plain">{#each g.asks as a, i (i)}<li><b>{a.question}</b><span class="note">{a.why}</span></li>{/each}</ul>
          </section>
        {/if}
      </div>
    </div>
    <p class="note foot">Last changed {agoText(g.made_at, now)}. {#if partsMissing(g) && !working}Some of it is still missing. {/if}<button class="link" disabled={working} title={working ? 'CeeVee is writing it now' : ''} onclick={() => make(true)}>Make it again</button> Your answers and the people you added stay.</p>
  {/if}
{:else if !error}
  <Busy>Opening the guide</Busy>
{/if}

{#if day && g}
  <TbSheet title="One page for the day" sub={[g.company || g.title, whenText(g.interview_at)].filter(Boolean).join(', ')} icon="file-text" onclose={() => (day = false)} testid="day-sheet">
    {#each g.day as s, i (i)}
      <section class="day">
        <h3>{s.title}</h3>
        <ul class="plain">{#each s.lines as l, n (n)}<li><b>{l.main}</b>{#if l.note}<span class="note">{l.note}</span>{/if}</li>{/each}</ul>
      </section>
    {/each}
    {#if pdf}<p role="status" class="note">It is in {pdf} <button class="link" onclick={() => commands.showInFolder(pdf)}>Show in folder</button></p>{/if}
    {#snippet footer()}
      <button class="primary" onclick={makePdf}>Make a PDF to print</button>
      <label class="paper"><input type="checkbox" bind:checked={a4} /> A4 paper</label>
    {/snippet}
  </TbSheet>
{/if}
</ChatLayout>

<style>
  .spacer { flex: 1; }
  .titles { display: flex; flex-direction: column; gap: 2px; font-size: 12.5px; }
  h1 { font-size: 22px; line-height: 1.25; letter-spacing: -0.02em; margin: 0; }
  h2 { font-size: 15px; margin: 0; }
  h3 { font-size: 13px; margin: 0 0 6px; }
  p { margin: 0; }
  b { color: var(--ink); font-weight: 600; }
  .note { font-size: 12.5px; color: var(--muted); }
  .panel { display: flex; flex-direction: column; gap: 10px; min-width: 0; padding: 16px 20px; border-radius: 16px; background: var(--surface); box-shadow: var(--sheen), var(--elev-1); }
  .facts { flex-direction: row; flex-wrap: wrap; gap: 16px 32px; align-items: center; }
  .facts > div { flex: 1 1 220px; display: flex; flex-direction: column; gap: 4px; }
  .big { font-size: 24px; letter-spacing: -0.02em; line-height: 1.25; }
  .head { display: flex; align-items: baseline; gap: 12px; flex-wrap: wrap; }
  .steps { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 16px; }
  .steps li { display: flex; flex-direction: column; gap: 4px; min-width: 0; font-size: 12.5px; }
  .steps b { font-size: 13px; }
  .when { color: var(--ink); }
  .mark { height: 6px; border-radius: 6px; margin-bottom: 6px; background: var(--sunken); box-shadow: var(--well); }
  .mark.done { background: var(--ok); }
  .mark.next { background: var(--accent); }
  .known { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 16px; }
  .known li { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; min-width: 0; }
  .known .link { font-size: 12.5px; }
  .say { color: var(--ink); }
  .plain li .say b { font-weight: 600; }
  .from { display: flex; flex-wrap: wrap; gap: 4px 10px; }
  .from .link { font-size: 12.5px; }
  .switch { display: flex; align-items: center; gap: 8px; font-size: 12.5px; }
  .links { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .site { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; font-size: 12.5px; }
  .site input { flex: 0 1 260px; min-width: 0; }
  .people { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .people li { display: flex; gap: 8px; flex-wrap: wrap; }
  .people input { flex: 1 1 160px; min-width: 0; }
  .cols { display: flex; flex-wrap: wrap; gap: 12px; align-items: flex-start; }
  .wide { flex: 3 1 400px; min-width: 0; display: flex; flex-direction: column; gap: 12px; }
  .side { flex: 2 1 280px; min-width: 0; display: flex; flex-direction: column; gap: 12px; }
  .q { box-shadow: 0 -1px 0 color-mix(in srgb, var(--grid) 70%, transparent); }
  .ask { all: unset; box-sizing: border-box; display: flex; align-items: flex-start; gap: 12px; width: 100%; padding: 12px 0; cursor: pointer; color: var(--ink); font-weight: 500; }
  .ask:hover { background: none; box-shadow: none; color: var(--ink); }
  .ask > span:first-child { flex: 1; min-width: 0; }
  .ask:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; border-radius: 6px; }
  .ok { flex: none; display: inline-flex; gap: 4px; align-items: center; color: var(--ok); font-size: 12px; font-weight: 600; }
  .open { display: flex; flex-direction: column; gap: 12px; padding: 0 0 16px; }
  .pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 12px 20px; }
  .open label { display: flex; flex-direction: column; gap: 4px; color: var(--ink); font-weight: 500; }
  textarea { font: inherit; font-weight: 400; background: var(--paper); color: var(--ink); border: 0; box-shadow: var(--sheen), var(--elev-1); border-radius: 10px; padding: 8px 12px; }
  .fb { background: var(--sunken); box-shadow: var(--well); border-radius: 12px; padding: 12px 14px; white-space: pre-wrap; }
  .plain { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 12px; }
  .plain li { display: flex; flex-direction: column; gap: 3px; }
  .plain li b { font-weight: 500; }
  .day + .day { margin-top: 16px; }
  .paper { display: inline-flex; gap: 6px; align-items: center; font-size: 12.5px; }
</style>
