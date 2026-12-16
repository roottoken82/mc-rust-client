# Build instructions

## Prerequisites

- Rust stable (1.100+ recommended) with `rustup`.
- For Windows cross-builds: `rustup target add x86_64-pc-windows-gnu` and
  `gcc-mingw-w64-x86-64`.
- JDK 17+ (21 recommended) for the mods.
- Linux GUI dev packages (for building eframe):
  `libxkbcommon-dev libwayland-dev libx11-dev libxrandr-dev libxi-dev libxcursor-dev libgl1-mesa-dev libasound2-dev`.

## Rust launcher

```bash
cd launcher

# check / test everything
cargo check --workspace
cargo test --workspace

# release build (native)
cargo build --release

# Windows build from Linux
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

The binary is `target/release/vesper` (Linux) or
`target/x86_64-pc-windows-gnu/release/vesper.exe` (Windows).

## Java mods

```bash
cd minecraft-mod
./gradlew build
```

Artifacts land under each module's `build/libs/`. The fabric jar is the
primary installable mod; forge/neoforge produce loader-specific jars from the
same `common` code.

## Microsoft sign-in

The launcher needs an Azure AD public-client app registration with the
`XboxLive.signin` scope. Provide its client id via the `VESPER_MS_CLIENT_ID`
environment variable (or the launcher settings). See
`docs/development/user-guide.md` for the end-user flow.

## Portable vs. standard

Portable mode keeps everything under the executable's `data/` folder (move the
whole folder freely). Standard mode uses the OS user data directory. Toggle in
Settings → Launcher.
