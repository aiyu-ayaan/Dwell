# Location

Status: country, region and city were decided by the owner on 2026-12-21. The code is in [server/src/location](../../server/src/location), and `server/scripts/test.sh` tests it. The rest is proposed.

## How it works

1. An app connects. The server finds the visitor's own address. The X-Forwarded-For header can be faked, so it is trusted only as far as the company's own proxies wrote it.
2. The server looks the address up in a database file on the same machine. Nothing is sent to another company.
3. It keeps the country, region and city, and throws the address away. The address is not written to a table, a log or the queue.
4. Without a clear answer the place is "not known". Dwell never guesses.

The library does not ask for the GPS position and never needs the location permission.

## How exact it is

Measured on 2026-12-21 with DB-IP City Lite and 22 public addresses of universities and network offices:

| | Right |
| --- | --- |
| Country | 22 of 22 |
| Region | 19 of 21 |
| City | 14 of 21. Five more named a district of the right city, two were wrong |

The sample is small, and home and mobile connections were not tested. They are usually harder. So the admin app writes "near Munich" and says that a city can be wrong. Someone with a VPN appears where the VPN is.

**Offline events** get the place from which they were sent, not where they happened. The report cannot know the difference.

## Rules

- Each app has its own setting: off, country, region or city.
- A place with fewer than 10 people is not named. If only one place would be hidden, the next smallest is hidden with it, because the missing number would give it away.
- **Names on request** (owner, 2027-01-02): a button on the page names the countries with fewer than 10 people and marks them on the map. They stand in the order of the alphabet, without a number for each. Cities and regions stay hidden.
- A person counts in one country: the one used on most days. So countries add up to all people.
- Place never links two devices to one person.
- Places are part of a person's data. They are exported and deleted with it.
- Location rules for controls use the country only.

City is more personal than country. Whether a setting needs consent depends on the country the company works in and is not checked here. France's exemption for audience measurement has its own conditions, see [01-research.md](01-research.md).

## Database and map

- **DB-IP City Lite**, CC BY 4.0, a new file every month. Pages that show places must link to [DB-IP](https://db-ip.com). It is not part of Dwell's code: the server downloads it at setup, and a company can use another file in the same format, for example from MaxMind.
- **Map shapes** from Natural Earth, public domain, through `world-atlas` (ISC). Very small countries such as Singapore and Malta are not drawn at this size, so the list beside the map always shows every country.
