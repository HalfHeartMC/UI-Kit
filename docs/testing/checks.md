# Running the checks

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p repo-check
cargo run -p docs-check
```

Run them from the repository root.
