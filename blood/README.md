# Secrets Slayer in Blood

This is the same program as the one in `src/`, written in [Blood](https://github.com/anomalyco/blood) instead of Rust. Same commands, same screens, same exit codes, and the files it wipes come out the same down to the byte. The Rust one is in every release too.

## Build it

You need Blood 0.0.24 and a C compiler, because SQLite and zstd come along as C code in `c/`.

```sh
cd blood
blood pkg fetch
blood build slayer.main --lto full -o slayer
./slayer --demo
```

`--demo` uses a pretend home folder, so you can slay whatever you want in there and nothing real gets touched.

## Work on it

```sh
blood check
blood test --release
blood lint
```

There are a few small programs in `dev/` to hold it next to the Rust one:

* `slayer.dev.hits` prints every hit in a file.
* `slayer.dev.stage` builds the demo's home in a folder.
* `slayer.dev.frames` plays a list of keys and clicks and writes down every cell of the screen.

The help texts and the shell completions (`help.blood` and `completions/`) are just what the Rust one prints, so if you change a command over there you have to change them here too. Same for the version, it's in `main.blood` and `package.blood`, and a test complains when it isn't the same as the one in `Cargo.toml`.

## What's different

Same 3 GB of logs, exactly the same finds, the x86_64 Linux downloads on my laptop (i9-14900HX, files already cached):

| | Rust | Blood |
| --- | --- | --- |
| Scan 3 GB | **0.54 s** | 0.64 s |
| Hunt one secret | **0.23 s** | 0.24 s |
| Start up | 1.8 ms | **1.3 ms** |
| Size of the program | **5.5 MB** | 5.7 MB |
| Zipped | **2.5 MB** | 2.7 MB |
| Most memory | **200 MB** | 233 MB |

`scripts/bench.py` measures all of that, try it on yours.

Both find things the same way. The first version in here asked a regex about everything and took 10.8 seconds. What makes it fast now:

* `teddy.blood` looks for all keywords at once, 32 letters at a time.
* `quick.blood` looks at what's around a keyword by hand, so the slow regexes only run when there's a reason to.
* `net.blood` and `skip.blood` look for values that are known already. For long ones they jump over most of the text.
* `work.blood` and `feed.blood` cut big logs into pieces of 1 MB, and every core takes the next one when it's done.

Shortcuts like that are how you miss a password, so `tests/quick_tests.blood` holds each one next to the slow way.

Everything it lets go of gets written over, and when I looked through its memory after a kill in a pretend home on Linux, none of the tokens I searched for were left. On Linux that's done in `c/wipe.c`, for Blood, SQLite and zstd together, and it needs a setting that Blood only looks at when a program starts. So `scan`, `slay`, `hunt` and the full screen version start themselves over once. On a Mac it's Blood's own switch for it plus SQLite's memory, zstd isn't covered there.

Two small things aren't the same:

* If you press Ctrl+D when `hunt` asks for a secret, you get one more line break.
* A repetition in a rule of your own can go up to 100,000, like `x{100000}`, and a group that captures something can't go over 4096.

Blood itself is still really new and changes a lot. This is made with 0.0.24, a newer one might need changes.
