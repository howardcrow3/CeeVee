/**
 * The Help panel. It takes the right-hand column while it is open, in place of chat; closing it
 * brings chat back if chat was open.
 */
export const helpPanel = $state<{ open: boolean; slug: string | null }>({ open: false, slug: null });

/** Open Help at an article, at the list of tips (`tips`), or at the list of articles when there is none. */
export function openHelp(slug: string | null = null): void {
  helpPanel.slug = slug;
  helpPanel.open = true;
}
export function closeHelp(): void {
  helpPanel.open = false;
}
