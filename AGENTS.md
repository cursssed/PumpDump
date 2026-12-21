# Working on Pump & Dump

## Start with the goal

- Check the current branch, user edits and scope. Preserve unrelated work. Read AGENTS.local.md if present and keep it private.
- Use Bash via the Windows profile. Keep commits local unless the owner explicitly requests publication. Keep the upstream CONTRIBUTING.md copy intact. Its VODKA-specific release and PR instructions concern upstream work.
- Assign independent implementation and verification tasks only when authorized. Keep the black-box tester on the compiled sandbox and public command description. The coordinator reviews diffs and owns integration.
- Trace a change from the provider through the quote cache, order state, persistence and rendered result. Include the smallest regression test that reproduces a failure.

## Protect players

- Keep trading fictional. Never collect keys, sign transactions, edit game saves, patch the host or send wallet state to providers. Use a disposable fixture for tests. Never replace a running installation.
- Preserve the one-DLL deployment and system-only imports. Keep network calls off the render and game threads. Do not fetch a list while a coin is in focus. Respect provider cooldowns and freshness checks.
- Keep DLL startup minimal. Only VISE script callbacks may touch native phone resources. Hot unload is unsupported.
- Avoid personal paths, credentials, local caches, saves, binaries and game content in Git.

## Command map

Run from the project root using GNU MinGW-w64 and Rust on PATH.

- bash build.sh builds both plugin variants.
- bash build.sh dev builds only PumpDump.dev.dll with bounded local diagnostics. Do not ship both variants in the same plugins folder.
- bash build.sh test checks arithmetic, DLL startup, rendering, keys, persistence and the dump scenario. It runs each ASI through an isolated VISE fixture.
- bash build.sh live checks public endpoints. Record which provider paths ran.
- llvm-objdump -p build/PumpDump.dll checks imports.
- Compare build/preview.png to the intended layout. A test host cannot establish in-game focus, display mode or input behavior.

## Review

Report observed results, unverified hardware and pending in-game tests. For PRs, credit upstream authors and disclose implementation and review tools accurately, following CONTRIBUTING.md. Do not open a PR without permission.
