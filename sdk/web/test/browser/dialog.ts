// Gives the test a page with a dialog and writes down what the dialog hands over.
import { type FeedbackOptions, openFeedback } from '../../src/feedback.ts';

const GERMAN = {
  title: 'Rückmeldung zur Anwendung senden', close: 'Schließen', send: 'Rückmeldung absenden', optional: '(freiwillig)', kind: 'Worum geht es Ihnen?', problem: 'Fehlermeldung', idea: 'Verbesserungsvorschlag', rating: 'Gesamtbewertung', other: 'Sonstiges',
  askProblem: 'Was hat nicht funktioniert?', askIdea: 'Was wünschen Sie sich?', askRating: 'Was ist der Grund?', askOther: 'Was möchten Sie uns sagen?', score: 'Wie zufrieden sind Sie?', scoreLow: 'Überhaupt nicht zufrieden', scoreHigh: 'Außerordentlich zufrieden', scoreClear: 'Entfernen',
  privacy: 'Bitte nennen Sie keine Namen, Adressen und Passwörter.', lettersLeft: 'Verbleibende Zeichen: {count}', lettersOver: 'Zeichen zu viel: {count}', needScore: 'Wählen Sie eine Zahl von 1 bis 5.', needMessage: 'Schreiben Sie zuerst ein paar Worte.',
};
const sent: unknown[][] = [], told: unknown[] = [], keys: string[] = [], problems: string[] = [];
const dwell = { saves: true, feedback(...what: unknown[]) { if (dwell.saves) sent.push(what); return dwell.saves; } };
document.addEventListener('keydown', event => keys.push(event.key));
Object.assign(globalThis, {
  dwell, sent, told, keys, problems, GERMAN,
  /** A form that the page draws itself. */
  own() {
    openFeedback(dwell, { render(form) {
      const box = Object.assign(document.createElement('div'), { id: 'own' }), text = Object.assign(document.createElement('textarea'), { id: 'own-text', value: form.message });
      const send = Object.assign(document.createElement('button'), { id: 'own-send', type: 'button', textContent: 'Go' });
      text.addEventListener('input', () => form.setMessage(text.value));
      send.addEventListener('click', () => problems.splice(0, problems.length, ...form.send()));
      box.append(text, send);
      return box;
    } });
  },
  start(options: FeedbackOptions = {}) {
    document.getElementById('opener')!.focus();
    return void Object.assign(globalThis, { stop: openFeedback(dwell, { ...options, onSent: f => told.push(f), onClose: () => told.push('closed') }) });
  },
});
Object.defineProperty(globalThis, 'at', { get: () => document.querySelector('dwell-feedback')?.shadowRoot });
