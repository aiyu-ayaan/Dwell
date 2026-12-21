/** Shown at the top of the page: when the numbers were read, and if they stopped coming. */
export const live = $state({ at: '', off: false });
/** What to do first when a link would throw a change away. Empty: nothing is open. */
export const unsaved = $state({ text: '' });
