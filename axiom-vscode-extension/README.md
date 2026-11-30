# Axiom Programming Language

Axiom is a next-generation, AI-native programming language designed for deterministic intent execution, verifiable capability manifests, and cryptographic intent ledgers.

## Features
- **AI-Native Constructs**: Native language primitives for AI inference (`infer`), explainable reasoning (`why`), and zero-trust capability permissions (`requires`).
- **Cryptographic Intent Ledger**: Every execution step is cryptographically bound into an immutable Merkle hash chain.
- **Robust Tooling**: Professional CLI (`axiom run`, `axiom init`) and VS Code syntax highlighting.

## Example Code (`main.ax`)
```axiom
intent "Hello World" requires "/sys/ai:read" {
    let greeting = "Hello, Axiom!";
    give(greeting);
    infer("Summarize the system status");
}
```

## VS Code Extension Packaging & Publishing

To package and publish this VS Code extension to the marketplace, follow these exact commands:

1. **Install `vsce` (Visual Studio Code Extension Manager)**:
   ```bash
   npm install -g @vscode/vsce
   ```

2. **Login to Azure DevOps / Visual Studio Marketplace**:
   Create a Personal Access Token (PAT) with `Marketplace (acquire, manage)` scopes from your Azure DevOps profile, then run:
   ```bash
   vsce login axiom-lang
   ```

3. **Package the Extension (`.vsix`)**:
   ```bash
   vsce package
   ```
   This generates `axiom-language-0.1.0.vsix` in your workspace, which can be installed locally via:
   ```bash
   code --install-extension axiom-language-0.1.0.vsix
   ```

4. **Publish to the VS Code Marketplace**:
   ```bash
   vsce publish
   ```
