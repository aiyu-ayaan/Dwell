// How each AI agent is told about /mcp. Every one of them takes the address and a token; only the file differs.
export type AgentClient = { id: string; name: string; where: string; setup: (url: string, token: string) => string };

const json = (value: unknown): string => JSON.stringify(value, null, 2);
const bearer = (token: string) => ({ Authorization: `Bearer ${token}` });

export const CLIENTS: AgentClient[] = [
  { id: 'claude', name: 'Claude Code', where: 'Run this command.',
    setup: (url, token) => `claude mcp add --transport http dwell ${url} --header "Authorization: Bearer ${token}"` },
  // This file sits in the project, so the token is asked for and not written into it.
  { id: 'vscode', name: 'GitHub Copilot in VS Code', where: 'Put this in .vscode/mcp.json of your project. VS Code asks for the token.',
    setup: (url) => json({ inputs: [{ type: 'promptString', id: 'dwell-token', description: 'Dwell agent token', password: true }], servers: { dwell: { type: 'http', url, headers: bearer('${input:dwell-token}') } } }) },
  { id: 'copilot', name: 'GitHub Copilot CLI', where: 'Put this in ~/.copilot/mcp-config.json.',
    setup: (url, token) => json({ mcpServers: { dwell: { type: 'http', url, headers: bearer(token), tools: ['*'] } } }) },
  { id: 'antigravity', name: 'Antigravity', where: 'Put this in ~/.gemini/config/mcp_config.json.',
    setup: (url, token) => json({ mcpServers: { dwell: { serverUrl: url, headers: bearer(token) } } }) },
  { id: 'cursor', name: 'Cursor', where: 'Put this in ~/.cursor/mcp.json.',
    setup: (url, token) => json({ mcpServers: { dwell: { url, headers: bearer(token) } } }) },
  { id: 'codex', name: 'Codex', where: 'Add this to ~/.codex/config.toml.',
    setup: (url, token) => `[mcp_servers.dwell]\nurl = "${url}"\nhttp_headers = { Authorization = "Bearer ${token}" }` },
  { id: 'other', name: 'Another agent', where: 'Use a server of the type “streamable HTTP” with this address and this header.',
    setup: (url, token) => `${url}\nAuthorization: Bearer ${token}` },
];
