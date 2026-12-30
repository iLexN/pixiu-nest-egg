---
title: "pnpm 12 keeps overrides in pnpm-workspace.yaml, and the js-beautify chain needs two of them"
author: ILexN
date: 2026-12-30
branch: main
touches:
  - Cargo.lock
  - backend/Cargo.toml
  - frontend/package.json
  - frontend/pnpm-lock.yaml
  - frontend/pnpm-workspace.yaml
---

## Decided
Close the three Dependabot advisories reached through `@vue/test-utils > js-beautify` with overrides in the new `frontend/pnpm-workspace.yaml`, not in package.json. pnpm 12 prints 'The "pnpm" field in package.json is no longer read' and ignores `pnpm.overrides`; the replacement home is the `overrides:` key of pnpm-workspace.yaml (pnpm.io/settings). frontend/ had no workspace file, so it becomes a one-package workspace root (omit `packages`, and the root package alone is included).

The chain needs two overrides because js-beautify 2.0.3, still the latest, declares glob ^13.0.6 and editorconfig ^3.0.2, while every glob >=13.0.5 and every minimatch >=7.0.0 is vulnerable:
```yaml
overrides:
  js-beautify>glob: 14.0.9
  editorconfig>minimatch: 11.0.25
  glob>minimatch: 11.0.25
```
Overriding glob past its declared major is safe here because js-beautify only imports glob in `js/lib/cli.js` (`globSync`, `hasMagic`); the beautify API that @vue/test-utils imports never touches it. `glob>minimatch` is needed on top of `editorconfig>minimatch` because glob resolves its own copy, so pinning only editorconfig leaves minimatch 11.0.22 behind for the glob path and the alert stays open.

## Tried and ruled out
`js-beautify>editorconfig>minimatch: 11.0.22`: an override key names at most one parent, so pnpm fails with 'Cannot parse the "editorconfig>minimatch" selector'. Sibling keys are the only way to scope by grandparent.
`pnpm config add` / `.npmrc`: only auth, registry, TLS, proxy and local-address settings come from .npmrc now.

## Watch out
GHSA-p9q2-3w37-w9wr (minimatch #mergeKeys CPU DoS) is only patched in >=11.0.25, published 2026-12-25, which is inside the 7-day minimum-release-age window, and it pulls @isaacs/nonrecursive-glob-match 1.1.13 from the same day. ILexN approved taking both on 2026-12-30 to close the alerts; they are listed in `minimumReleaseAgeExclude` in the same file and should be deleted once they mature. When the age rule blocks a fix it reports one too-new package at a time, so an install can pass the exclude check on the first run and fail on the next until every package in the fix is listed.
Re-run `pnpm audit` twice before declaring victory: the advisory database gained GHSA-p9q2-3w37-w9wr between two runs in this session, so 'audit clean' right after a bump can still leave a newer advisory open.
