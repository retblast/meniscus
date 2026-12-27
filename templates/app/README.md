# R-suite app template

Minimal starter template for an R-suite app using `meniscus-ui` and `gpui`.

## Quick start

1. Copy `templates/app/` to your new repository directory.
2. Rename the package in `Cargo.toml` and update the app id/title in `src/main.rs`.
3. Pin the `meniscus-ui` git revision in `Cargo.toml` to a commit on `retblast/meniscus` `main`, and copy the matching `gpui` revision from its `Cargo.lock`.
4. Run `direnv allow` to load the Nix dev shell with `sccache` and `mold`.
5. Run `direnv exec . cargo check` and `direnv exec . cargo test` while iterating.
6. Run `nix build` when you are ready to verify the packaged build.
