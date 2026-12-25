# Making a release

1. Change `version` in `Cargo.toml` and run `cargo check` so that `Cargo.lock` follows.
2. Add a `## x.y.z` section to `CHANGELOG.md`. It becomes the release notes.
3. If libraries changed, run `node packaging/licenses.mjs`.
4. Commit and push, and wait for the tests.
5. Push a tag: `git tag v1.1.0 && git push origin v1.1.0`

GitHub then builds the downloads, unpacks each one, exports from it and makes it update itself. Windows and Linux are published as soon as both pass. The macOS download is built next and added to the same release. If GitHub has no Mac free and that step is cancelled, start **Actions > macOS download > Run workflow** with the tag. Installed copies pick up the release at their next start.

Do not rename the downloads: installed copies look for these exact names.

## Signing

The builds are not signed with paid certificates, so Windows and macOS warn at the first start. To remove the warnings you need a Windows code-signing certificate and an Apple Developer account, and a signing step in `packaging/package.sh`.

## Website

Every push to `main` rebuilds the website and the browser demo. To see it locally, run `bash site/build.sh` and serve `dist/site`.
