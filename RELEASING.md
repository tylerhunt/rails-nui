# Releasing

Pushing a `vX.Y.Z` tag runs `.github/workflows/release.yml`, which builds the
binaries and publishes a GitHub Release. Everything before the push is manual.

1. Pick the version, following [Semantic Versioning](https://semver.org).

2. Set `version` in `Cargo.toml`, then run `cargo build` so `Cargo.lock`
   picks it up. CI builds with `--locked` and fails if the lock file is stale.

3. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`,
   add an empty `## [Unreleased]` above it, and update the links at the
   bottom:

   ```
   [Unreleased]: https://github.com/tylerhunt/rails-nui/compare/vX.Y.Z...HEAD
   [X.Y.Z]: https://github.com/tylerhunt/rails-nui/compare/vPREVIOUS...vX.Y.Z
   ```

   For the first release, link to the tag instead:
   `https://github.com/tylerhunt/rails-nui/releases/tag/v0.1.0`.

4. Commit both files as `Release vX.Y.Z`.

5. Tag and push:

   ```sh
   git tag -s vX.Y.Z -m vX.Y.Z
   git push origin master vX.Y.Z
   ```

6. Watch the workflow with `gh run watch`. The release notes come from the
   version's changelog section, so the build fails if the tag doesn't match
   `Cargo.toml` or the changelog has no entry for it.

If the workflow fails before the release is created, fix the problem, then
move the tag to the fixed commit:

```sh
git push --delete origin vX.Y.Z
git tag -s -f vX.Y.Z -m vX.Y.Z
git push origin master vX.Y.Z
```
