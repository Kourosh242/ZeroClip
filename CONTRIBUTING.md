# Contributing to ZeroClip

Thank you for your interest in contributing to **ZeroClip**!

## Development Setup
1. Install **Node.js 20+** and **Rust (stable)** with `x86_64-pc-windows-msvc` or `i686-pc-windows-msvc`.
2. Clone the repository:
   ```bash
   git clone https://github.com/Kourosh242/ZeroClip.git
   cd ZeroClip
   ```
3. Install dependencies and run in dev mode:
   ```bash
   npm install
   npm run tauri dev
   ```

## Pull Request Guidelines
- Ensure `npm run build` and `cargo clippy --all-targets` and `cargo test` pass (this is what CI runs).
- Never commit secrets, `.db` files, or signing keys.
