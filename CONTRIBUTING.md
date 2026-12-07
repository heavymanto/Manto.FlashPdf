# Contributing to MantoFlashPdf

**English** · [Italiano](CONTRIBUTING.it.md)

Thank you for the interest. The project lives on two things: an engine whose
output is measurably comparable to LibreOffice's, and rules that were really
measured before being written. Before opening a PR, read the points below:
they are few, and all practical.

## How to build

```sh
cargo build --release
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

The `gui` crate is Windows-only and is excluded from the Linux CI; on Windows
it is part of the workspace like everything else. The quality gates that
matter most (the 78-document corpus, the golden-master comparisons, the
raster SSIM campaign) live on the maintainer's bench and are **not** part of
CI: `tools/bench/` in this repository contains the tools that drive them.

## Issues

Three doors: **bug**, **question**, **feature request**. A note on
expectations: this is a hobby project with one maintainer — no response times
are promised. Everything gets read; answers arrive when life allows.

## The rules of the game

1. **The clean-room rule is absolute.** How LibreOffice behaves was learned
   black-box: documents in, PDFs out, measurements. Do not read LibreOffice's
   source to answer a question, and never bring code (translated or
   "remembered") from it into this repository. If a behavior is not covered
   by a rule in [`docs/regole/`](docs/regole/), stop and say so: the rule
   gets written first, from measurements.
2. **Tests first, one behavior per test.** Every feature starts from a
   failing test and lands as the smallest change that makes it pass. A bug
   fix comes with the regression case that fails before it and passes after.
3. **No panics on untrusted input.** A malformed DOCX produces a typed
   error, never a panic, never a hang. Decompression is bounded (zip-bomb
   limits are enforced twice, at entry and in the streaming reader).
4. **No `unsafe`.** The codebase is at zero and intends to stay there.
5. **Deterministic output.** Same input, same bytes — no timestamps, no
   random iteration order. A change that breaks byte-determinism is a bug.
6. **The numbers in the documentation were really measured**, with a script
   in `tools/bench/` and the raw result on the bench. Say what is *not*
   measured.
7. **Code and comments in English; the method documentation
   (`docs/regole/`, `docs/adr/`) in Italian** — the language it was drafted
   and ratified in. Do not translate it in place.
8. **`cargo fmt` and `cargo clippy -- -D warnings` must be clean**; CI
   checks them.

## License of the contributions

The project is distributed under **GNU AGPLv3** (see `LICENSE`). By
contributing:

- you grant that your contribution is released under the same
  AGPL-3.0-only license as the project;
- you confirm the contribution is your original work, or material you
  have the right to submit under these terms.

No copyright assignment: the contribution stays yours. The confirmation
is needed because the project owner reserves the right to offer
commercial licenses on the code in the future (dual-licensing model),
which is only possible if contributions arrive with clear rights.
