# Contributing

Thanks for wanting to help! Bug reports, new token shapes, support for another app, fixes, better words, all good.

## NEVER paste a real secret

Not in an issue, not in a pull request, not in a test. Also don't attach your chat logs. If you need to show something, change every character of the secret and keep the shape.

Tests need secrets that look real, so they get put together at run time (look at `src/demo.rs`). If you write one out in full GitHub blocks the push anyway.

## Setting up

You need [Rust](https://rustup.rs) 1.89 or newer, that's all. The Blood version in `blood/` needs [Blood](https://github.com/anomalyco/blood) 0.0.24 and a C compiler, but only if you want to work on that one.

```sh
git clone https://github.com/CLOUDWERX-DEV/secrets-slayer
cd secrets-slayer
cargo run -- --demo
```

`--demo` never touches your own logs, so use that while you're working on it.

## Before you send it

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

If you changed how logs are found or masked and you have some of the apps, run this too. It starts chats in a throwaway home folder against a pretend model, slays them, and checks that the app can continue:

```sh
cargo build --release
scripts/compat.py            # or: scripts/compat.py claude codex
```

If you changed something in `blood/`:

```sh
cd blood
blood pkg fetch
blood check
blood test --release
blood lint
```

## Two versions

The Rust one in `src/` and the one in `blood/` both get released and are supposed to do exactly the same, so when you change what the program does, or how it looks, both have to change. If you don't know Blood just say so in the pull request and I'll do that part.

## Where things are

| Path | What's in it |
| --- | --- |
| `src/apps.rs` | where each app keeps its logs |
| `src/rules/` | what a secret looks like, and what isn't one |
| `src/scan/` | finding them |
| `src/wipe/` | masking them |
| `src/art/` | the blood, the fonts and the skull |
| `src/teddy.rs` | looks for a lot of words at once |
| `src/clean.rs` | writes over memory the program is done with |
| `src/tui/` | the full screen version |
| `src/demo.rs` | the pretend home |
| `examples/shots.rs` | draws the pictures in the README |
| `art/` | draws the pixel art |
| `blood/` | the same program in Blood, [its readme](blood/README.md) says more |

## Adding a token shape

Add a line in `src/rules/tokens.rs` with its name, the pattern, and the page where people can revoke it. Only do this when the shape is specific enough that a random string won't match. Put an example in the tests, in pieces. The same line goes in `blood/tokens.blood`.

## Adding an app

1. Add its folders in `src/apps.rs`.
2. Add some made up chats for it in `src/demo.rs`, in its real format.
3. Add it to `scripts/compat.py` if it can run without a person.

Then the tests check the rest. For the Blood version that's `blood/places.blood` and `blood/demo.blood`.

## Rules that don't bend

* A mask is ALWAYS as long as what it replaces.
* Nothing gets written before it's checked that the record survives it.
* A secret is never printed, logged, saved or put in an error message.
* No network. None.
* Files stay under 600 lines. If it's getting bigger, split it. SQLite and zstd in `blood/c/` don't count, and don't edit those.

By sending something in you agree it's under the [MIT license](LICENSE). And be nice to people.
