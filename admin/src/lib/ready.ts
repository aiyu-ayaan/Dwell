/** Custom fields that most apps can use. The app still has to send them. `example` is what a developer sends. */
export type Ready = { key: string; name: string; about: string; unit: string; example: string | number | boolean };
export const READY: Ready[] = [
  { key: 'plan', name: 'Plan', about: 'Free or paid, for example', unit: '', example: 'free' },
  { key: 'source', name: 'Where they came from', about: 'A search, an advert, a friend', unit: '', example: 'search' },
  { key: 'language', name: 'Language', about: 'The language the app is shown in', unit: '', example: 'en' },
  { key: 'screen', name: 'Screen', about: 'Where in the app it happened', unit: '', example: 'settings' },
  { key: 'button', name: 'Button', about: 'Which button was pressed', unit: '', example: 'save' },
  { key: 'format', name: 'File format', about: 'What kind of file it was', unit: '', example: 'pdf' },
  { key: 'worked', name: 'Did it work?', about: 'Yes, or no if it failed', unit: '', example: true },
  { key: 'problem', name: 'What went wrong', about: 'A short name for the fault, no personal data', unit: '', example: 'no_network' },
  { key: 'seconds', name: 'How long it took', about: 'From start to end', unit: 'seconds', example: 3.2 },
  { key: 'amount', name: 'How many', about: 'Pages, photos or results, for example', unit: '', example: 12 },
];
