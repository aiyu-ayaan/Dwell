import assert from 'node:assert';
import { test } from 'node:test';
import { CLIENTS } from './agents.ts';

test('every agent gets the address, and a token or a way to ask for it', () => {
  for (const { id, setup } of CLIENTS) {
    const text = setup('https://d.example/mcp', 'dwell_agent_t');
    assert.ok(text.includes('https://d.example/mcp'), id);
    // VS Code keeps the file in the project, so the token must not be in it.
    assert.equal(text.includes('dwell_agent_t'), id !== 'vscode', id);
    if (text.startsWith('{')) JSON.parse(text);
  }
});
