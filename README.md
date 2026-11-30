# Axiom

Axiom is an experimental programming language with a Rust command-line
interpreter and a VS Code syntax-highlighting extension.

## Requirements

- Rust and Cargo

## Build and run

```powershell
cargo build --release
cargo run -- run main.ax
```

The sample program in `main.ax` prints `Hello, Axiom!`. To create a starter
program in the current directory, run `cargo run -- init`.

Other useful commands:

```powershell
cargo run -- --help
cargo run -- new my-project
cargo run -- xerith
cargo run -- parse
cargo run -- manifest
cargo test --locked
```

The `xerith`, `parse`, and `manifest` commands operate on `main.ax`.

## VS Code extension

The `axiom-vscode-extension` directory contains the language configuration,
syntax grammar, and packaging metadata for `.ax` files. Open that directory
as a VS Code extension project or package it with `vsce`.

## AI calls and runtime safety

The `infer` and `why` language functions call the Groq API and require
`GROQ_API_KEY` in the environment. Axiom programs can also access environment
variables, read and write files, and execute shell commands. The interpreter
does not sandbox programs; only run code you trust.

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE).
