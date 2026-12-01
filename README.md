<div align="center">

# Axiom

**An experimental AI-native programming language, written in Rust.**

Declare what a program intends to do, state which capabilities it needs,
and get a hash-chained log of every step it takes.

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/uzankhan/Axiom)](https://github.com/uzankhan/Axiom/releases)
![Status](https://img.shields.io/badge/status-alpha-orange)
![Built with Rust](https://img.shields.io/badge/built%20with-Rust-black)

[Download](https://github.com/uzankhan/Axiom/releases) ·
[Quick start](#quick-start) ·
[Language tour](#language-tour) ·
[Security status](#security-status) ·
[Roadmap](#roadmap) ·
[Contributing](#contributing)

</div>

---

## Why Axiom?

Programs that call AI models and act on the results need more structure than a
general-purpose script. Axiom explores three ideas:

1. **Intents.** Code is organised into named `intent` blocks instead of
   free-floating functions, so every program says what it is trying to do.
2. **Declared capabilities.** An intent lists the permissions it requires
   (for example `"/db/votes:write"`). The runtime refuses to start it unless
   the permission has been granted in `capabilities.json`.
3. **An execution ledger.** Every action (variable assignment, AI call,
   output, error) is appended to a SHA-256 hash chain, so the run can be
   reviewed afterwards.

AI calls are built into the language (`infer`, `why`, `chat`, `classify`),
so no extra libraries are needed to talk to a model.

> **Axiom is alpha software.** Read [Security status](#security-status)
> before running any program you did not write yourself.

## Quick start

### Option 1: download a binary

Get the build for your system from the
[Releases page](https://github.com/uzankhan/Axiom/releases):

| System  | File        |
|---------|-------------|
| Windows | `axiom.exe` |
| Linux   | `axiom`     |
| macOS   | `axiom`     |

On Linux and macOS, make the file executable first:

```bash
chmod +x axiom
./axiom run main.ax
```

### Option 2: build from source

Requires Rust 1.85 or newer (the project uses the 2024 edition).

```bash
git clone https://github.com/uzankhan/Axiom.git
cd Axiom
cargo build --release
./target/release/axiom run main.ax
```

### Your first program

```bash
axiom init          # creates main.ax
axiom run main.ax
```

```
intent "Hello World" {
    give("Hello, Axiom!");
}
```

### Enabling AI calls

`infer`, `why`, `chat` and `classify` call the [Groq](https://groq.com) API.
Set your key in the environment before running:

```bash
export GROQ_API_KEY="your-key"        # Linux / macOS
$env:GROQ_API_KEY = "your-key"        # Windows PowerShell
```

## Language tour

### Intents and capabilities

```
intent "SecureVoting" requires "/db/votes:write" {
    give("Vote recorded.");
}
```

Grant the capability in `capabilities.json`, keyed by intent name:

```json
{
  "SecureVoting": ["/db/votes:write"]
}
```

If the capability is not granted, the program stops before the intent runs.
Run `axiom manifest` to print the capabilities declared by `main.ax` as JSON.

### Variables, text and arithmetic

```
intent "Basics" {
    let name = "Axiom";
    let total = 2 + 3 * 4;
    give("Hello {name}, total = {total}");
}
```

Values are stored as text. Numbers are parsed when an operator needs them.
`{name}` inside a string inserts the variable's value.

### Control flow

```
intent "Flow" {
    let count = 0;

    while count < 3 {
        count = count + 1;
    }

    when count == 3 {
        give("done");
    } otherwise {
        give("unexpected");
    }

    repeat 2 times { give("again"); }

    repeat item in ["one", "two", "three"] {
        give(item);
    }
}
```

### Actions (functions)

```
intent "Actions" {
    action greet(name) {
        return concat("Hello ", name);
    }

    greet("Axiom");
}
```

### Error handling, retries and parallel work

```
intent "Resilient" {
    attempt {
        http_get("https://example.com");
    } catch problem {
        give(problem);
    }

    retry 3 times {
        assert(1 == 1, "check passed");
    }

    parallel {
        give("task one");
        give("task two");
    }
}
```

### Built-in AI

```
intent "Assistant" {
    set_persona("You are a concise tutor.");

    let answer = infer("Explain hash chains in one sentence.");
    why("Is a SHA-256 chain tamper-evident?");
    classify("I love this language!");
    chat("Remember that my name is Sam.");
}
```

| Function      | What it does                                        |
|---------------|-----------------------------------------------------|
| `infer`       | Send a prompt to the model and return the reply     |
| `why`         | Same, but also asks for step-by-step reasoning      |
| `chat`        | Multi-turn conversation with remembered history     |
| `classify`    | Label text as Positive, Negative or Neutral         |
| `set_persona` | Set the system prompt used by later AI calls        |

### Built-in functions

| Area        | Functions |
|-------------|-----------|
| Text        | `upper` `lower` `trim` `concat` `replace` `split` `substring` `length` `contains` `scan` (regex) |
| Math        | `add` `sub` `mul` `min` `max` `round` `random` |
| Collections | `gather` (append) `pick` `tally` `arrange` (sort) `stash` (set) `reveal` (get) `keys` `values` |
| JSON        | `json_get` `json_set` `to_json` `extract_json` |
| Encoding    | `seal` / `unseal` (base64), `sha256`, `uuid` |
| Files       | `read_file` `write_file` `file_append` `file_exists` `make_dir` `list_dir` |
| System      | `run_shell` `env` `input` `timestamp` `date` `cpu_usage` `sleep` `exit` |
| Network     | `http_get` `http_post` |
| Memory      | `remember` `recall` (stored in `.axiom_memory.json`) |
| Testing     | `assert` |

Other statements: `bring "other.ax";` loads and runs another file's intents.

## Command line

| Command              | Purpose                                            |
|----------------------|----------------------------------------------------|
| `axiom run <file>`   | Run a program (defaults to `main.ax`)              |
| `axiom init`         | Create a starter `main.ax`                         |
| `axiom new <name>`   | Create a new project folder                        |
| `axiom xerith`       | Print the token stream of `main.ax`                |
| `axiom parse`        | Print the syntax tree of `main.ax`                 |
| `axiom manifest`     | Print the declared capabilities as JSON            |
| `axiom weave`        | Early prototype, only echoes `give("...")` strings |
| `axiom ignite`       | Alias for running `main.ax`                        |

`weave` and `ignite` are placeholders for a future compiler and virtual
machine. Today everything runs through the interpreter.

## The intent ledger

Each action is hashed together with the previous hash, the action name,
its details and a timestamp, forming a chain:

```
hash(n) = SHA-256( hash(n-1) + action + details + timestamp )
```

At the end of a run Axiom prints the ledger and the final chain hash.
This makes accidental changes to a recorded history detectable.
It does not yet prove who produced the history. See below.

## Security status

Axiom is built around safety ideas, but the current alpha does **not** yet
enforce a security boundary. Please treat it accordingly.

**What works today**

- An intent that declares `requires "..."` will not start unless
  `capabilities.json` grants that exact string to that intent.
- A missing capability stops the whole program immediately and cannot be
  caught by `attempt` / `catch`.
- `while` loops are capped at 10,000 iterations.
- Actions are recorded in a SHA-256 hash chain.

**Known limitations**

- Capabilities are declarative. Built-in functions such as `run_shell`,
  `read_file`, `write_file` and `http_get` are **not** individually gated, and
  code inside a `bring`-ed file is not checked against its own `requires`.
- There is no sandbox. Programs can read and write files, read environment
  variables and run shell commands with your user's permissions.
- The ledger is kept in memory and printed at the end. It is not yet signed,
  stored on disk, or independently verifiable. Entries from `parallel` tasks
  are not merged into the main ledger.
- `repeat` loops and AI calls have no resource limits yet.

**Until these are addressed: only run Axiom code you trust, and do not give
it credentials you cannot afford to lose.**

To report a security problem, please contact the maintainer directly (see
[Contact](#contact)) before opening a public issue.

## Editor support

The [`axiom-vscode-extension`](axiom-vscode-extension) folder contains the
language configuration and syntax highlighting for `.ax` files. Open it as an
extension project in VS Code, or package it with `vsce`.

## Roadmap

- [ ] Gate every built-in function behind a capability (shell, file, network)
- [ ] Sandbox execution at the operating-system level
- [ ] Signed, persistent, verifiable ledger
- [ ] Resource limits for loops, time, memory and AI usage
- [ ] Structured AI output with schema validation
- [ ] Real data types and a type checker
- [ ] Standard library and package manager
- [ ] Language server (autocomplete, diagnostics) for editors
- [ ] Bytecode compiler and virtual machine behind `weave` / `ignite`
- [ ] Language specification and test suite

## Contributing

Contributions of every size are welcome: bug reports, documentation fixes,
new built-ins, tests, and design ideas.

1. Fork the repository and create a branch from `main`.
2. Make your change, with tests where it makes sense.
3. Run `cargo fmt` and `cargo test --locked`.
4. Open a pull request that explains what changed and why.

For larger changes, please open an issue first so we can agree on the design.
Good first areas: more tests for the parser, clearer error messages, and
documentation examples.

## Contact

Questions, feedback, collaboration ideas or anything else about Axiom,
reach out any time:

- Open an [issue](https://github.com/uzankhan/Axiom/issues) on this repository
- GitHub: [@uzankhan](https://github.com/uzankhan)
- LinkedIn: [Uzan Khan](https://www.linkedin.com/in/uzan-khan-2b9509427)

## License

Released under the [MIT License](LICENSE).
