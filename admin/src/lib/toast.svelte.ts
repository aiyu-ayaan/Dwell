export const toast = $state({ text: '' });
let timer: ReturnType<typeof setTimeout>;
/** A short note at the bottom of the page. */
export function note(text: string) { toast.text = text; clearTimeout(timer); timer = setTimeout(() => (toast.text = ''), 4000); }
export function copy(text: string) { navigator.clipboard.writeText(text).then(() => note('Copied'), () => note('Your browser did not allow copying. Select the text instead')); }
