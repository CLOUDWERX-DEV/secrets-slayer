# Changelog

Versions follow [semantic versioning](https://semver.org).

## Unreleased (2026-12-27)

* The whole thing again, written in [Blood](https://github.com/anomalyco/blood). It's in `blood/`, and it has the same commands, the same screens and the same results as the Rust one. The Rust one didn't change and is still what a release gives you.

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
