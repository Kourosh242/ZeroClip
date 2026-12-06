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
- CI (`.github/workflows/ci.yml`, `windows-latest`) runs exactly:
  `npm ci`, `npm run build`, `cargo check --all-targets --locked`,
  `cargo clippy --all-targets --locked`, `cargo test --locked`, and
  `npx tauri build --no-bundle`. Make all of them pass locally first.
- `src-tauri/Cargo.lock` **is** committed. If a dependency changes, regenerate it with
  `cargo update -p <crate>` and commit the result.
- Runtime behaviour is not covered by CI; when you touch clipboard, hotkey, window or
  updater code, say in the PR which items of `docs/TESTING.md` you ran on Windows.
- Never commit secrets, `.db` files or signing keys. (`Cargo.lock` *is* committed on purpose.)
