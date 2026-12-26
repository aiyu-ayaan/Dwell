-- A token with which an AI agent reaches /mcp for one member. It can never do more than that member.
CREATE TABLE agent_token (
  id int GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  member_id int NOT NULL REFERENCES team_member ON DELETE CASCADE,
  name text NOT NULL,
  token_hash bytea NOT NULL UNIQUE,
  can_change boolean NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  last_used timestamptz
);
CREATE INDEX ON agent_token (member_id);
