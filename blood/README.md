# Secrets Slayer in Blood

This is the same program as the one in `src/`, written in [Blood](https://github.com/anomalyco/blood) instead of Rust. Same commands, same screens, same exit codes, and the files it wipes come out the same down to the byte. The Rust one is still what you get from a release.

## Build it

You need Blood 0.0.24 and a C compiler, because SQLite and zstd come along as C code in `c/`.

```sh
cd blood
blood build slayer.main -o slayer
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

I couldn't get everything exactly the same, so here's what isn't:

* It's slower. About 14 seconds for 3 GB of logs on my computer, where the Rust one takes 8.
* It doesn't wipe secrets from memory, because Blood has nothing that runs by itself when something is thrown away. So a secret can stay in this program's memory until it closes. The Rust one overwrites it.
* A really huge repetition in a rule of your own, like `x{5000}`, works in Rust but gets refused here.
* If your settings file has a broken line in it, the message can point at another spot in some rare cases.

Blood itself is still really new and changes a lot, so I'd stick with the Rust one for anything serious.
