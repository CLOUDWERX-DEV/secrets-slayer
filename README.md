<p align="center">
  <img src="assets/cover.gif" width="930" alt="Secrets Slayer in dripping red pixel letters between two skulls with key shaped swords through them, over a lake of blood">
</p>

<h1 align="center">Secrets Slayer</h1>

<p align="center">
  <b>Your AI coding chats are full of passwords. This kills them.</b><br>
  Finds every password, API key and token in your chat logs and turns them into X's, without breaking the chats.
</p>

<p align="center">
  <a href="https://github.com/CLOUDWERX-DEV/secrets-slayer/actions/workflows/ci.yml"><img src="https://github.com/CLOUDWERX-DEV/secrets-slayer/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/CLOUDWERX-DEV/secrets-slayer/releases"><img src="https://img.shields.io/github/v/release/CLOUDWERX-DEV/secrets-slayer?color=8b0f1b&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8b0f1b" alt="MIT license"></a>
</p>

<p align="center">
  <img src="assets/demo.gif" width="930" alt="Secrets Slayer finding 9 secrets in 27 places, slashing them and showing which keys to change">
</p>

<p align="center">
  <a href="https://digitalfood.dev/post/secrets-slayer-rewritten-in-blood"><img src="assets/year.gif" width="930" alt="2027, year of the Blood rewrite. Click to read the whole story"></a>
</p>

<h3 align="center">
  🩸 <a href="https://digitalfood.dev/post/secrets-slayer-rewritten-in-blood">READ THE STORY: I had the whole thing rewritten in Blood, and it scans 3 GB in under a second</a> 🩸
</h3>

## Pick your poison

There are two of them. Same commands, same screens, same results, and the files they wipe come out the same down to the byte. One is written in Rust, the other one in [Blood](https://github.com/anomalyco/blood), which is a really new language and yeah, the name fits.

<p align="center">
  <img src="assets/poison.gif" width="930" alt="Two bottles. Rust: 0.54 seconds, 5.5 MB, battle tested. Blood: 0.64 seconds, 5.7 MB, fresh and wild">
</p>

| | 🦀 Rust | 🩸 Blood |
| --- | --- | --- |
| **Scan 3 GB of logs** | **0.54 s** | 0.64 s |
| **Hunt one secret** | **0.23 s** | 0.24 s |
| **Start up** | 1.8 ms | **1.3 ms** |
| **Size of the program** | **5.5 MB** | 5.7 MB |
| **Zipped** | **2.5 MB** | 2.7 MB |
| **Most memory** | **200 MB** | 233 MB |
| **Leaves secrets in its own memory** | none that I could find | none that I could find |
| **How grown up the language is** | **very** | pre-alpha, changes all the time |
| **Runs on** | Linux, Apple and Intel Macs | Linux, Apple Macs |

**Take Rust** if you want the safe choice, the language is grown up and it wins most of that table. **Take Blood** if you like living a little and want to run something made in a language that's days old. You can't really go wrong, they check their own work the same way.

That's the x86_64 Linux downloads on my laptop (i9-14900HX, files already cached). [`scripts/bench.py`](scripts/bench.py) measures it on yours, and [the Blood readme](blood/README.md) has the details.

## Why

You know how it goes. You're deep in something, the agent needs the database password, and you just paste it in because it's quicker. Or it runs `cat .env` and there goes everything.

All of that gets written to disk in plain text and it stays there. Not once either. The chat, the prompt history, the search index, a copy of the file, the tool output... I pasted ONE password and found it in over a hundred places.

So I made this.

## What it does

* **Finds them.** About 60 kinds of keys and tokens by their exact shape, plus passwords in settings (`DB_PASSWORD=...`) and passwords you just told it in a sentence ("the router pass is ...").
* **Finds every copy.** Once it knows a secret it goes back and looks for that exact value everywhere else, even where it's escaped three levels deep inside a JSON string in a shell command.
* **Slays them.** Every copy turns into X's, exactly as long as what was there. That part matters, more on that below.
* **Checks its work.** It scans again afterwards and tells you if anything survived.
* **Tells you what to change.** With links to the page where you can revoke each key.

It's fast too. Both of them go through 3 GB of my logs in under a second.

And nothing leaves your computer. There's no network code in it at all.

## The apps

| App | Chats | What else it cleans |
| --- | --- | --- |
| **Claude Code** | JSONL | prompt history, pasted text, tasks, plans, subagents, tool output, file snapshots |
| **Codex** | JSONL, compressed JSONL, SQLite | prompt history, archived chats, logs, memories |
| **Antigravity** (`agy`) | SQLite with protobuf inside | transcripts, the chat list and its search index, logs |
| **opencode** | SQLite | prompt history, tool output, older JSON chats, logs |
| **Hermes** | SQLite | its search indexes, memories, boards, scheduled tasks, logs |
| **Pi** | JSONL | |

It figures out which ones you have. Turn any of them on or off, or [add your own folders](docs/SETTINGS.md#your-own-apps).

## Get it

Everything is on the [releases page](https://github.com/CLOUDWERX-DEV/secrets-slayer/releases/latest). The files with `rust` in the name are the Rust one, the ones with `blood` are the Blood one.

| Your computer | 🦀 Rust | 🩸 Blood |
| --- | --- | --- |
| Any Linux, no installing | `rust-...-x86_64.AppImage` | `blood-...-x86_64.AppImage` |
| Debian, Ubuntu, Mint | `rust-...-x86_64.deb` | `blood-...-x86_64.deb` |
| Linux, just the program | `rust-...-x86_64.tar.gz` | `blood-...-x86_64.tar.gz` |
| Linux on ARM | the same, with `aarch64` | the same, with `aarch64` |
| Mac with Apple silicon | `rust-...-macos-aarch64.tar.gz` | `blood-...-macos-aarch64.tar.gz` |
| Mac with Intel | `rust-...-macos-x86_64.tar.gz` | sorry, Blood doesn't do those |

The AppImage is one file, make it executable and run it:

```sh
chmod +x secrets-slayer-blood-*.AppImage
./secrets-slayer-blood-*.AppImage --demo
```

The Blood one needs a CPU from the last ten years or so (AVX2 on Intel and AMD).

Or build it yourself, with [Rust](https://rustup.rs):

```sh
cargo install --git https://github.com/CLOUDWERX-DEV/secrets-slayer
```

or with [Blood](https://github.com/anomalyco/blood) 0.0.24:

```sh
git clone https://github.com/CLOUDWERX-DEV/secrets-slayer
cd secrets-slayer/blood
blood pkg fetch
blood build slayer.main --lto full -o slayer
```

Windows isn't tested. It might work, I honestly don't know.

## Try it without touching anything

```sh
slayer --demo
```

This makes a pretend home folder full of made up secrets for all six apps, and throws it away when you're done. Go nuts in there.

## Use it

```sh
slayer
```

That's it really. It scans, you look, you press `s`.

![The kill list](assets/main.png)

There's a setting for how much blood you want. This is the most you can get:

![A whole kill at the highest blood setting: nine secrets get slashed and 27 copies turn into X's](assets/massacre.gif)

| Key | What it does |
| --- | --- |
| `s` | slay everything that's marked |
| `space` | mark or spare the row you're on, `a` for all of them |
| `v` | look at the words around it, still covered |
| `e` | open the log in your editor, at that line |
| `f` | show it in your file manager |
| `o` | open the page where you can revoke it |
| `h` | hunt one secret you know |
| `i` | not a secret, never show it again |
| `1` to `9` | switch an app on or off |
| `c` | how sure it has to be |
| `/` | filter |
| `,` | settings, like how much blood you want |

The mouse works for everything too. Click, right click to mark, scroll.

## From scripts

```sh
slayer scan                        # just look
slayer scan --app codex --places   # one app, and list every place
slayer scan --json                 # for machines, never has the values in it
slayer scan --check                # exits with 1 when it finds something

slayer slay --dry-run              # what would happen
slayer slay --yes                  # do it

slayer hunt                        # asks for one secret, hidden, and kills every copy
slayer hunt --env .env --yes       # every value in a .env file
```

Never put the secret itself on the command line, it'd end up in your shell history. That's why `hunt` doesn't take one.

## Will it break my chats?

No, and I went pretty far to be sure.

These logs are picky. Codex remembers at which byte each record starts, Antigravity stores text with its length in front of it, and most of them sort your chats by the date on the file. So the X's are always the exact same length, text logs are changed in place, and the file keeps its date. If masking something would break the record it's in, it gets left alone and you get told.

There's a [script](scripts/compat.py) that starts a real chat in the real app, slays the secret in it, and makes the app continue that chat. These all pass:

| App | Version | Continues after a slaying |
| --- | --- | --- |
| Claude Code | 2.1.358 | yes |
| Codex | 0.172.0 | yes |
| opencode | 2.6.7 | yes |
| Hermes | 1.0.3 | yes |
| Pi | 1.11.0 | yes |
| Antigravity | 1.6.4 | not tried in the app, it needs a Google login. The database and every length in it are checked in the tests |

Two kinds of copies are riskier so they're called **cursed**, and it leaves them alone until you say so:

* **Signed reasoning.** Some models sign their thinking. Change a letter and the app might refuse to continue that chat, it still opens fine though.
* **Copies of your files and your shell.** Claude Code keeps old versions of files so you can rewind. X's in there would end up in your real file.

Chats that are open right now are skipped too, unless you say otherwise. The app could just write the secret right back.

[How it works](docs/HOW-IT-WORKS.md) has all the details.

## Read this part

* **Change the secret anyway.** It was sitting in plain text and it went to a model provider. X's clean up your computer, that's all they do.
* **There's no undo.** `--backup FOLDER` copies the logs first, but then that folder has your secrets in it. Delete it after.
* **Snapshots and backups still have the old version.** Same for btrfs or Timeshift snapshots, Time Machine, and whatever your SSD hasn't cleared yet.
* **It can miss things.** Something like `hunter2` in the middle of a sentence looks like a word. If you know you pasted it, use `hunt`.
* **Old Antigravity chats are encrypted** (the `.pb` ones), so it can't look in those. It tells you how many there are.
* **Your logins are left alone.** It never touches the file or table an app signs in with.

## Help out

Bugs, new token shapes, another app, all welcome. [CONTRIBUTING.md](CONTRIBUTING.md) has what you need. If you found a security problem, [tell me privately](SECURITY.md).

If it saved your ass, you can [buy me a coffee](https://buymeacoffee.com/cloudwerxl3) or [sponsor me](https://github.com/sponsors/CLOUDWERX-DEV). There's also a [Discord](https://discord.gg/CKMYu6hMW).

<p align="center">
  <img src="assets/drip.gif" width="930" alt="">
</p>

## License

[MIT](LICENSE). Made by [CLOUDWERX LAB](https://cloudwerxlab.com), Digital Food for the Analog Soul.
