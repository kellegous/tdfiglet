# Contributing to tdfiglet

## Running tests

Run the Go and Rust test suites from the repository root before submitting changes.

```sh
go test ./...
cargo test --manifest-path rust/Cargo.toml
```

## Releasing

The Go module and Rust crate share a version number. Go releases use Git tags
in the form `vX.Y.Z`, and Rust releases use the version in `rust/Cargo.toml`.

Start on the release branch with a clean working tree and up-to-date Git tags.
For a release from `main`, run the following commands.

```sh
git switch main
git pull --ff-only
git fetch --tags
```

Create a release with the desired version bump.

```sh
go run ./etc/make-release patch
```

The command also accepts `minor`, `major`, or an explicit version such as
`0.4.0`. Automatic bumps use the highest version across the local Git tags
and the Rust manifest.

The release command updates `rust/Cargo.toml`, runs both test suites, updates
`rust/Cargo.lock` through Cargo, commits the version changes, and creates an
annotated Git tag.

After a successful release, run the publishing commands printed by the tool.
For example, for version `0.4.0` on `main`:

```sh
git push --atomic origin main v0.4.0
cargo publish --manifest-path rust/Cargo.toml
```

Pushing the Git tag publishes the Go module version. Publishing the Rust crate
requires access to the crate on crates.io.
