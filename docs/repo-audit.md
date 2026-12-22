# ori-studio audit — 2026-12-22

Repo: /Users/griffin/Projects/github/ori-studio (fork: ataraxiat/ori-studio; upstream: zacharyfmarion/ori-studio)
Scope: working tree only, read/search. No code was run.

## Verdict
RUN ONLY IN AN ISOLATED CONTAINER.
Nothing malicious found in code reviewed. Verdict rests on unchecked surface, not findings.

## Cautions
1. Native binary download at build: `ort` (=2.0.0-rc.13) fetches prebuilt ONNX Runtime
   during `cargo build`/`cargo test --workspace` on macOS arm64 & Windows
   (apps/tauri/src-tauri/Cargo.toml:59-76). Download/verification logic not reviewed.
2. Build-time fetch: scripts/build-reference-finder.mjs:337-367 downloads ref.js/ref.wasm
   from raw.githubusercontent.com when em++ is absent. SHA-256 pinned
   (scripts/reference-finder-emsdk.json) and enforced.
3. Every `npm run dev|build|test|typecheck` (web) runs pre-hooks that build all wasm
   and run a workspace binary (apps/web/package.json:15-21).
4. Dev server proxies /api/explori/* to https://225.designorigami.net
   (apps/web/vite.config.ts:439, 551-565).
5. `share:dev` runs unpinned `npx -y wrangler@4` (apps/web/package.json:35).
6. npm install scripts (registry deps): esbuild, @sentry/cli, core-js, protobufjs, fsevents.
7. AI agent skills (.agents/skills/) instruct agents to open draft PRs/issues via `gh`
   without asking, and to run tools/oracle/build_oracle.sh. .git/config marks the
   `upstream` remote `gh-resolved = base`, so gh likely targets zacharyfmarion/ori-studio
   — an agent could publish your branch to someone else's repo.
8. Repo docker setup shares node_modules/caches across all ori-studio checkouts via
   external volumes and writes into the host checkout (compose.yaml:31-42).

## Recommended changes
- Install with `npm ci --ignore-scripts` first; enable scripts only after review.
- Run builds/tests in a disposable container or VM without host credentials
  (no ~/.ssh, ~/.aws, gh/npm tokens mounted). If using docker/compose.sh, set
  ORI_PRIVATE_NODE_MODULES=1.
- Set REFERENCE_FINDER_FORCE_SOURCE=1 (or install Emscripten) to avoid the binary fallback.
- Pin wrangler in package.json or avoid `share:dev`.
- Before using any AI agent here: check `gh repo set-default --view`, or remove
  `gh-resolved = base` from the upstream remote in .git/config; consider deleting or
  editing .agents/skills/* to require confirmation before `gh pr create`/issues.
- Diff the fork against upstream: `git fetch upstream && git diff upstream/main origin/main`.

## Read before running
- AGENTS.md, apps/web/CLAUDE.md, .claude/, .cursor/ (blocked during audit — unreviewed)
- tools/oracle/build_oracle.sh, tools/oriedita-oracle/*.sh (referenced by agent skills)
- apps/web/package.json, apps/web/vite.config.ts, scripts/build-reference-finder.mjs
- apps/tauri/src-tauri/Cargo.toml, tauri.conf.json
- compose.yaml, docker/Dockerfile, docker/compose.sh (if using Docker)

## Not checked
npm (~713) and crate (~714) dependency source; ort-sys download logic; binaries/git pack;
most of third_party/ (sampled step-folder and flat-folder only); non-automatic scripts
under scripts/ and tools/; CI workflow bodies (skimmed).

## Clean
Lockfiles: all npm.org / crates.io, no git or URL deps. No preinstall/postinstall in repo
manifests. Git hooks are samples only. No .envrc/.devcontainer/.mcp.json/.cargo config.
No credential-path reads. No obfuscated code in first-party files. Unit tests block network
(apps/web/src/test/setup.ts). Rust oracle tests are gated by env vars. No hidden-character
tricks or reviewer-directed injection found.