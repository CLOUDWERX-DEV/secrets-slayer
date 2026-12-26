# Settings

They're in `~/.config/secrets-slayer/config.toml`, and `slayer config` prints the exact path. Press `,` to change the common ones, or open the file. You don't need one, everything has a default.

```toml
# Apps that are switched off: claude, codex, agy, opencode, hermes, pi
off = ["pi"]

# 0 is a clean blade, 3 is a massacre
gore = 2

# false keeps the screen still
motion = true

# What opens a log. Empty uses $VISUAL, then $EDITOR, then your desktop
editor = "nvim"
```

It knows how to go to the right line in vim, nvim, nano, micro, helix, emacs, VS Code, Cursor, Zed, Sublime and a few more.

## Your own rules

If your company has its own kind of token, add it. If there's a group in the pattern only that part gets masked.

```toml
[[rule]]
name = "Acme token"
pattern = 'acme_[a-z0-9]{32}'
```

## Your own apps

Any folder with text, JSON or SQLite files works.

```toml
[[app]]
name = "My tool"
paths = ["~/.mytool/chats/**/*.jsonl", "~/.mytool/state.db"]
```

It gets the same checks as the others, but I obviously can't promise your tool is happy with it. Try it on a copy first.

## Moved folders

It follows the variables the apps use themselves: `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `HERMES_HOME`, `PI_CODING_AGENT_DIR`, `XDG_DATA_HOME` and `XDG_STATE_HOME`.

## Colours

It wants a terminal with full colour. With 256 colours it uses the closest ones, and `NO_COLOR` turns them off. If everything looks a bit off, check that `COLORTERM=truecolor` is set.
