# How it works

## Finding them

It reads everything twice.

The first time it looks for things that look like a secret. That's either an exact shape, like `ghp_` with 36 characters after it, or the words around it, like `password: ` or "the pass is". Then a bunch of checks throw out stuff that isn't one: version numbers, `your-key-here`, `getPassword()`, paths, names of hash functions and so on.

The second time it looks for the values it found, everywhere. That's how it gets the copies where nothing around it gives it away. A password with a quote in it is written differently inside JSON, and differently again inside JSON inside JSON, so it looks for all of those.

If something it only guessed at turns up all over normal text it's probably just a word. Then it keeps the places where it looked like a secret and tells you how many it left out.

### How sure it is

| Level | Means |
| --- | --- |
| sure | it has the exact shape of a real key |
| likely | the words around it say it's a secret |
| maybe | could be anything, hidden until you press `c` |

## Slaying them

A secret turns into X's, one for every byte. Real line ends inside of it stay, like in a private key.

**Text logs** (`.jsonl`, `.json`, `.txt`, `.md`, `.log`) are changed in place. Only the bytes of the secret get written, nothing else in the file moves. Before that it checks that the secret is still exactly there, and that the line still reads as the same JSON with the X's in it. If not, it skips it. Then the file gets its old date back.

**Compressed Codex chats** (`.jsonl.zst`) are unpacked, masked, packed again and swapped in.

**Databases** are changed in one go, all or nothing:

1. Every cell gets the same checks as a line in a text log.
2. The database checks itself. If anything is off, everything is rolled back.
3. The search indexes are rebuilt, because they keep their own copy of the words.
4. The file is compacted and the write ahead log is emptied. SQLite doesn't really erase things when it changes or deletes them, so without this the old text is still in the file.

That last one is also how it finds **ghosts**, copies in the free space of a database from messages the app deleted a while ago.

After all that it searches the logs again for every value it killed.

## What it leaves alone

* Login files like `auth.json` and `.credentials.json`, and the tables opencode keeps its logins in. You stay signed in.
* Columns a database finds its rows by. If a secret is in one of those you'll see it in the list, but it can't be changed.
* Chats that are open, or were used in the last two minutes. `--live` or `l` in the last question overrides that.
* Cursed copies: signed reasoning, file snapshots and shell snapshots. `--cursed` or `c` overrides that.
* opencode's `snapshot` folder. That's a git repo with copies of your project, not a chat.

## What it writes

Just its [settings](SETTINGS.md). There's no log, no cache and no list of what it found. If you say something isn't a secret it remembers a salted fingerprint of it, never the value.

Values are wiped from memory when it's done with them, and everything else it lets go of gets written over too. That's as far as a program can go: what the system itself keeps, like files it has cached, isn't up to it.
