# Security

This thing reads your most private files, so I take this seriously.

If you found a problem, like a secret showing up somewhere it shouldn't, or a way to make it write to the wrong file, please don't open an issue. Use [GitHub's private report form](https://github.com/CLOUDWERX-DEV/secrets-slayer/security/advisories/new) or mail mail@cloudwerxlab.com. I'll get back to you as fast as I can.

Don't send real secrets or your logs. Change them first and keep the shape.

A secret it didn't find isn't a security problem, just open a normal issue for that (again, not with the real one in it).

This goes for both versions, the Rust one and the one in `blood/`. One thing I already know about the Blood one: a secret can stay in its memory until it closes, because Blood doesn't clean up memory by itself. The Rust one overwrites it.

Only the latest version gets fixes.
