import { describe, expect, it } from 'vitest';
import type { AiSettings_Serialize as AiSettings, CloudStatus_Serialize as CloudStatus, LastAnswer_Serialize as LastAnswer } from '$lib/bindings';
import {
  aiStepDone,
  answerNote,
  costNote,
  costText,
  creditWarning,
  engineLabel,
  meterPercent,
  meterText,
  offerAddOn,
  planName,
  setFeature,
  shortDate,
  usesCloud
} from './ai';

const local: AiSettings = { engine: 'local', consented: false, hide_contact: true, cloud_features: ['tailor', 'chat'], chosen: true };
const cloud: AiSettings = { ...local, engine: 'cloud', consented: true };
const status: CloudStatus = { plan: null, credits: null, out_until: null, no_plan: false, last: null, last_chat: null };
const credits = (used: number, limit = 1000) => ({ used, limit, resetsAt: '2026-12-01T00:00:00Z' });

describe('credits', () => {
  it('reads like the mockup', () => {
    expect(shortDate('2026-12-01T00:00:00Z')).toBe('1 Dec');
    expect(shortDate('nope')).toBe('');
    expect(meterText(credits(312))).toBe('312 of 1,000 used · resets 1 Dec');
    expect(meterPercent(credits(312))).toBe(31);
    expect(meterPercent(credits(5000))).toBe(100);
    expect(costText({ credits: 40, per: 'resume' })).toBe('about 40 credits a resume');
    expect(costText({ credits: 1, per: 'turn' })).toBe('about 1 credit a turn');
    expect(costText({ credits: 1, per: 'email' })).toBe('about 1 credit an email');
  });
  it('warns at 80% and when used up', () => {
    expect(creditWarning(credits(799))).toBe('');
    expect(creditWarning(credits(800))).toBe(
      "You've used 800 of 1,000 cloud credits. When they run out, AI uses this computer until they reset on 1 Dec."
    );
    expect(creditWarning(credits(1000))).toBe('Cloud credits are used up until 1 Dec. AI uses this computer until then.');
    expect(creditWarning(null)).toBe('');
  });
});

describe('plans', () => {
  it('names plans and offers the add-on without one', () => {
    expect(planName('turtle-ai')).toBe('Turtle AI');
    expect(planName('turtle-ai-ceevee')).toBe('Turtle AI for CeeVee');
    expect(planName(null)).toBe('');
    expect(offerAddOn(status)).toBe(false);
    expect(offerAddOn({ ...status, plan: 'trial' })).toBe(true);
    expect(offerAddOn({ ...status, plan: 'trial-install' })).toBe(true);
    expect(planName('trial-install')).toBe('Free trial credits');
    expect(offerAddOn({ ...status, no_plan: true })).toBe(true);
    expect(offerAddOn({ ...status, plan: 'turtle-ai' })).toBe(false);
  });
});

describe('settings', () => {
  it('switches one feature at a time', () => {
    expect(setFeature(local, 'score', true).cloud_features).toEqual(['tailor', 'chat', 'score']);
    expect(setFeature(local, 'tailor', false).cloud_features).toEqual(['chat']);
    expect(setFeature(local, 'tailor', true).cloud_features).toEqual(['chat', 'tailor']);
  });
  it('uses the cloud only when chosen and agreed to', () => {
    expect(usesCloud(local, 'tailor')).toBe(false);
    expect(usesCloud(cloud, 'tailor')).toBe(true);
    expect(usesCloud(cloud, 'score')).toBe(false);
    expect(usesCloud({ ...cloud, consented: false }, 'tailor')).toBe(false);
    expect(engineLabel(cloud)).toBe('Turtle AI cloud');
    expect(engineLabel(local)).toBe('On this computer');
    expect(engineLabel(null)).toBe('On this computer');
  });
  it('shows the cost before big cloud requests only', () => {
    const tailor = { feature: 'tailor' as const, label: 'Tailor', sends: 'x', credits: 40, per: 'resume' };
    const chat = { feature: 'chat' as const, label: 'Chat', sends: 'x', credits: 2, per: 'message' };
    expect(costNote(cloud, tailor)).toBe('Uses about 40 Turtle AI cloud credits.');
    expect(costNote(cloud, chat)).toBe('');
    expect(costNote(local, tailor)).toBe('');
    expect(costNote(null, tailor)).toBe('');
  });
  it('counts the setup step done for cloud or an installed model', () => {
    expect(aiStepDone(cloud, false)).toBe(true);
    expect(aiStepDone(cloud, true)).toBe(true);
    expect(aiStepDone(local, false)).toBe(false);
    expect(aiStepDone(local, true)).toBe(true);
    expect(aiStepDone(null, false)).toBe(false);
  });
});

describe('answer notes', () => {
  const last: LastAnswer = { cloud: true, feature: 'chat', fallback: null, message: '', credits: 2, sent: 'Your message and the document', at: '' };
  it('gives a receipt for cloud answers and the reason for fallbacks', () => {
    expect(answerNote(last)).toBe('Turtle AI cloud · 2 credits · Sent: your message and the document');
    expect(answerNote({ ...last, cloud: false, fallback: 'unreachable', message: "Turtle AI cloud isn't reachable. Answered on this computer instead." })).toBe(
      "Turtle AI cloud isn't reachable. Answered on this computer instead."
    );
    expect(answerNote({ ...last, cloud: false })).toBe('');
    expect(answerNote(null)).toBe('');
  });
});
