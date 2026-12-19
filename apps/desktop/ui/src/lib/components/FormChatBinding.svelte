<script lang="ts">
  // The page's side of "chat fills the form": it hands the form to the shared chat panel on the right
  // and draws nothing itself. Same props the old per-page chat took.
  import { onMount } from 'svelte';
  import type { FormUpdate } from '$lib/formchat';
  import { registerChatForm, sendToForm } from '$lib/chat-forms.svelte';
  import { chatPane, showChatPane } from '$lib/chat-ui.svelte';

  let {
    form,
    values,
    onfill,
    intro = 'Tell me about it and I will fill in the form. You can change anything here or in the form.',
    placeholder = 'Describe it',
    start = '',
    remember = true,
    opening,
    followUp,
    handle,
    chips = []
  }: {
    form: string;
    values: () => Record<string, unknown>;
    onfill: (update: FormUpdate) => void;
    intro?: string;
    placeholder?: string;
    /** A message to send as soon as the form is on screen, such as one typed in the chat before coming here. */
    start?: string;
    remember?: boolean;
    /** Kept for the pages that still pass it: a pane size no longer matters. */
    compact?: boolean;
    opening?: () => string;
    followUp?: (update: FormUpdate) => string | null;
    handle?: (text: string) => Promise<string>;
    chips?: string[];
  } = $props();

  let id = 0;
  onMount(() => {
    const r = registerChatForm({ form, values, onfill, intro, placeholder, opening, followUp, chips, remember, handle });
    id = r.id;
    // A form that appears on its own, such as an add sheet, brings the chat with it.
    if (!remember) showChatPane();
    return r.stop;
  });

  let sent = '';
  $effect(() => {
    const m = start.trim();
    if (id && m !== '' && m !== sent) {
      sent = m;
      if (!chatPane.open) showChatPane();
      sendToForm(id, m);
    }
  });
</script>
