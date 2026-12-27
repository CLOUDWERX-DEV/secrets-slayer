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

It started out slower than the Rust one. Now it's the other way around. Same 3 GB of logs, exactly the same finds, on my laptop (i9-14900HX, files already cached):

| | Rust | Blood |
| --- | --- | --- |
| scan everything | 5.6 s | 1.4 s |
| hunt one secret | 1.9 s | 0.5 s |
| start up | 1.8 ms | 1.4 ms |
| size of the program | 8.0 MB | 5.5 MB |
| most memory it used | 637 MB | 757 MB |

`scripts/bench.py` measures all of that, try it on yours.

To be fair to Rust: most of that speed comes from smarter matching and not from the language. The first version in here did it exactly like the Rust one and took 10.8 seconds. The tricks that made it fast (`quick.blood`, `flat.blood` and `skip.blood`) would work in Rust too.

The memory is higher on purpose. This version writes over everything it lets go of, and when I looked through its memory after a kill in a pretend home on Linux, none of the tokens I searched for were left. Blood has a switch for that but only looks at it when a program starts, so `scan`, `slay`, `hunt` and the full screen version start themselves over once with it on. On a Mac that covers Blood's own memory but not what SQLite and zstd use.

Two small things aren't the same:

* If you press Ctrl+D when `hunt` asks for a secret, you get one more line break.
* A repetition in a rule of your own can go up to 100,000, like `x{100000}`, and a group that captures something can't go over 4096.

Blood itself is still really new and changes a lot. This is made with 0.0.24, a newer one might need changes.
