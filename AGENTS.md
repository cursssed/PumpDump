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

## Source layout

Follow the [code map](docs/architecture.md). Keep trading math in domain, navigation and order state in app, screen drawing in ui, and VISE calls in platform. Place new features in focused modules. Preserve the story save contract and test compatibility when changing storage.

## Command map

Run from the project root using GNU MinGW-w64 and Rust on PATH.

- bash build.sh builds one plugin, build/PumpDump.asi, with bounded local logging.
- bash build.sh test checks arithmetic, DLL startup, rendering, keys, persistence and the dump scenario. It runs the ASI through an isolated VISE fixture.
- bash build.sh live checks public endpoints. Record which provider paths ran.
- llvm-objdump -p build/PumpDump.asi checks imports.
- Compare build/preview.png to the intended layout. A test host cannot establish in-game focus, display mode or input behavior.

## Review

Report observed results, unverified hardware and pending in-game tests. For PRs, credit upstream authors and disclose implementation and review tools accurately, following CONTRIBUTING.md. Do not open a PR without permission.
