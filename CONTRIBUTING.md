# Contributing

Bug reports, translations and code are welcome.

## Translations

All interface text is in `locales/strings.tsv`, and the website text is in `site/text.tsv`. Each row is a key followed by one column per language, separated by tabs. Keep `{}` and `\n` where they are. You can edit the file on GitHub and open a pull request; the tests check that no text is missing.

Only the English text was written first. The other six languages have not yet been reviewed by native-speaking coaches, so corrections to sports terms are especially useful.

## Code

Read [how the code is organised](docs/architecture.md) first. Before you open a pull request:

```
cargo test --workspace
cargo clippy --workspace --all-targets
cargo check -p tactical-board --target wasm32-unknown-unknown
```

Please do not copy code, artwork or text from other tactics software.
