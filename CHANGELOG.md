# Changelog

Versions follow [semantic versioning](https://semver.org).

## 0.3.0 (2026-12-27)

Faster, smaller, and one bug that hid a token.

* Scanning is a lot faster in both versions. 3 GB of logs take 0.54 s with the Rust one and 0.64 s with the Blood one, looking for one secret takes 0.23 s and 0.24 s.
* Both need a lot less memory for that, 200 MB and 233 MB. It was over 600.
* The Rust program is over a quarter smaller.
* The Rust version writes over all memory it's done with now, like the Blood one already did.
* Fixed: a bearer token could lose its end when it was at a certain place in a long line. Then the rest of it stayed in the log. If you've used an older version, scan again.

## 0.2.0 (2026-12-27)

Pick your poison.

* The whole program again, written in [Blood](https://github.com/anomalyco/blood). It's in `blood/` and it has the same commands, the same screens and the same results as the Rust one.
* It's about 4 times as fast at scanning (1.4 s for 3 GB of logs, the Rust one takes 5.6 s) and the program is 30% smaller.
* The Blood version writes over all memory it's done with, so secrets don't stay in there after a kill.
* Every release has both versions now. On Linux there's an AppImage and a .deb too.
* `scripts/bench.py` holds the two next to each other on your own logs.
* New pictures, a lot of them. `art/make.py` draws them.

## 0.1.0 (2026-12-26)

The first one.

* Finds passwords, API keys, tokens and private keys in the chat logs of Claude Code, Codex, Antigravity, opencode, Hermes and Pi.
* Finds every copy of them, also escaped ones and ones left behind in the free space of a database.
* Turns them into X's of the same length, so the chats keep working. Checks each record before writing and searches again afterwards.
* Full screen version with a mouse, a filter, a look at the words around a secret, opening logs in your editor or file manager, and links to where you can revoke a key.
* Commands for scripts: `scan`, `slay`, `hunt`, `apps`, `rules`.
* Your own rules and your own folders.
* A demo with a pretend home folder, `slayer --demo`.
* A lot of blood.
