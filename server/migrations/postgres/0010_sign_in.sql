-- Signs the tokens with which an app says who signed in. Encrypted. Empty: the app cannot link anybody.
ALTER TABLE app ADD sign_in_key bytea;
-- Stands for the person in reports, where a visitor stands for everybody who is not signed in.
-- Apps that share their accounts use the same key for the same account.
ALTER TABLE person ADD key uuid NOT NULL DEFAULT gen_random_uuid(), ADD UNIQUE (app_id, key);
