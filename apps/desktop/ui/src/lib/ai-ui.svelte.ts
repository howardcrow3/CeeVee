import { commands, type AiSettings_Serialize as AiSettings, type AiView_Serialize as AiView, type LastAnswer_Serialize as LastAnswer } from '$lib/bindings';

/** The AI choice and cloud status, shared by setup, Settings and chat. */
export const ai = $state<{ view: AiView | null; error: string; last: LastAnswer | null }>({ view: null, error: '', last: null });

export async function loadAi(): Promise<void> {
  try {
    const r = await commands.aiSettings();
    if (r.status === 'ok') {
      ai.view = r.data;
      ai.error = '';
    } else ai.error = r.error;
  } catch (e) {
    ai.error = `Running outside the desktop app: ${String(e)}`;
  }
}

/** Save the choice. Setup and Settings both use this, so they always show the same thing. */
export async function saveAi(settings: AiSettings): Promise<boolean> {
  try {
    const r = await commands.setAiSettings(settings);
    if (r.status === 'ok') {
      ai.view = r.data;
      ai.error = '';
      return true;
    }
    ai.error = r.error;
  } catch (e) {
    ai.error = String(e);
  }
  return false;
}

/** Who answered the last chat message, for the line under the reply. */
export async function loadLastAnswer(): Promise<LastAnswer | null> {
  try {
    const r = await commands.aiStatus();
    if (r.status === 'ok') {
      ai.last = r.data.last_chat;
      if (ai.view) ai.view.status = r.data;
      return r.data.last_chat;
    }
  } catch {
    // Outside the app there is no status.
  }
  return null;
}
