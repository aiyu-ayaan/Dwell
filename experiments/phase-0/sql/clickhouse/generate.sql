-- 200,000 people. Everyone starts on one platform, about half add a second, and 60% sign in.
INSERT INTO links
SELECT reinterpretAsUUID(sipHash128(p, pl)), p + 1 FROM (SELECT number AS p, arrayJoin([0,1,2]) AS pl FROM numbers(200000))
WHERE cityHash64(p, 'signed') % 100 < 60 AND (pl = 0 OR cityHash64(p, pl, 'has') % 100 < 45);

INSERT INTO events
WITH ['app_open','screen_view','button_click','search','item_view','item_save','document_open','document_exported','settings_change','share','checkout_start','purchase_completed'] AS names
SELECT 1, names[1 + toUInt8(least(11, floor(12 * pow(cityHash64(p,pl,d,i,'n') / 18446744073709551615., 1.6))))] AS name,
  toDateTime64('2026-09-22 00:00:00', 3, 'UTC') + toIntervalDay(d) + toIntervalMillisecond((cityHash64(p,pl,d,'h') % 72000) * 1000 + i * 9000 + cityHash64(p,pl,d,i,'ms') % 9000) AS ts, ts,
  reinterpretAsUUID(sipHash128(p, pl, d, i)), reinterpretAsUUID(sipHash128(p, pl)),
  ['web','desktop','android'][pl + 1], concat('2.', toString(intDiv(d, 15)), '.', toString(cityHash64(p,pl,'v') % 3)),
  ['IN','US','DE','GB','BR','FR','JP','NG'][1 + cityHash64(p,'c') % 8], cityHash64(p, pl, d), 9000,
  concat('{"format":"', ['pdf','docx','csv','png'][1 + cityHash64(p,i,'f') % 4], '","size":', toString(cityHash64(p,d,i) % 5000), ',"source":"menu"}')
FROM (
  SELECT p, pl, d, arrayJoin(range(1 + cityHash64(p,pl,d,'e') % __MAX__)) AS i FROM (
    SELECT p, pl, arrayJoin(range(90)) AS d, d - (cityHash64(p,'d0') % 90 + if(pl = 0, 0, cityHash64(p,pl,'late') % 20)) AS k
    FROM (SELECT number AS p, arrayJoin([0,1,2]) AS pl FROM numbers(__FROM__, 20000))
    WHERE pl = 0 OR cityHash64(p, pl, 'has') % 100 < 45
  ) WHERE k = 0 OR (k > 0 AND cityHash64(p,pl,d,'a') / 18446744073709551615. < 0.45 / (1 + k * 0.05))
);
