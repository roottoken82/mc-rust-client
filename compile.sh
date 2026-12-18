#!/usr/bin/env bash
# Rosty Client bootstrap build script (Linux)
#
# Bootstraps Rust via the official rustup installer when missing, verifies the
# Linux native dev libraries and JDK 21, builds the Rust launcher and the Java
# mods (Fabric/Forge/NeoForge), and collects the artifacts into dist/.
set -euo pipefail

EXIT_OK=0
EXIT_BUILD_FAIL=1
EXIT_UNSUPPORTED=2
EXIT_MISSING_PREREQ=3
EXIT_NETWORK=4

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
LAUNCHER_DIR="$SCRIPT_DIR/launcher"
MOD_DIR="$SCRIPT_DIR/minecraft-mod"
DIST_DIR="$SCRIPT_DIR/dist"

DEBUG=0
RUN_TESTS=0
TMP_DIR=""
MISSING_ITEMS=()
PACKAGE_LIST=()
PKG_MGR=""
PKG_CONFIG_BIN=""
DISTRO_LABEL="unknown"

usage() {
    cat <<'EOF'
Usage: ./compile.sh [--debug] [--test] [--help]

Build Rosty Client (Rust launcher + Fabric/Forge/NeoForge Java mods) into dist/.

Options:
  --debug   Build the launcher without optimizations (cargo build) and build
            the Gradle mod jars without running checks (Gradle has no separate
            debug variant; these are the same distribution jars).
  --test    Run `cargo test --workspace` and `./gradlew :common:test` before
            building; any test failure aborts with exit code 1.
  --help    Show this help and exit.

Default: release Rust build, release mod jars, no tests.

Exit codes:
  0  success
  1  build or test failure
  2  unsupported OS/architecture or missing required tool with no auto-fix
  3  missing prerequisite (JDK 21, linker, native libs) with instructions
  4  network failure
EOF
}

log() {
    printf '%s\n' "$*"
}

step() {
    printf '\n==> %s\n' "$*"
}

fail() {
    local code="$1"
    shift
    printf 'ERROR: %s\n' "$*" >&2
    exit "$code"
}

cleanup() {
    if [[ -n "$TMP_DIR" && -d "$TMP_DIR" ]]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT

log "=== Rosty Client bootstrap build (Linux) ==="

for arg in "$@"; do
    case "$arg" in
        --debug)
            DEBUG=1
            ;;
        --test)
            RUN_TESTS=1
            ;;
        --help|-h)
            usage
            exit "$EXIT_OK"
            ;;
        *)
            printf 'ERROR: unknown option: %s\n\n' "$arg" >&2
            usage >&2
            exit "$EXIT_UNSUPPORTED"
            ;;
    esac
done

# --- OS / architecture check -------------------------------------------------
os_name="$(uname -s)"
if [[ "$os_name" != "Linux" ]]; then
    fail "$EXIT_UNSUPPORTED" "Unsupported OS '$os_name'. compile.sh supports Linux only; use compile.ps1 on Windows."
fi

arch_raw="$(uname -m)"
case "$arch_raw" in
    x86_64|amd64) arch="x86_64" ;;
    aarch64|arm64) arch="aarch64" ;;
    *)
        fail "$EXIT_UNSUPPORTED" "Unsupported CPU architecture '$arch_raw'. Supported: x86_64, aarch64."
        ;;
esac
log "Host: Linux $arch ($arch_raw)"

[[ -f "$LAUNCHER_DIR/Cargo.toml" ]] || fail "$EXIT_UNSUPPORTED" "launcher/Cargo.toml not found; run compile.sh from the Rosty Client repository root."
[[ -f "$MOD_DIR/gradlew" ]] || fail "$EXIT_UNSUPPORTED" "minecraft-mod/gradlew not found; run compile.sh from the Rosty Client repository root."

# --- Rust toolchain ----------------------------------------------------------
rust_usable() {
    command -v cargo >/dev/null 2>&1 || return 1
    command -v rustc >/dev/null 2>&1 || return 1
    cargo --version >/dev/null 2>&1 || return 1
    rustc --version >/dev/null 2>&1 || return 1
    return 0
}

install_rust() {
    step "Rust/Cargo not found; installing via official rustup"
    local installer size
    TMP_DIR="$(mktemp -d)"
    installer="$TMP_DIR/rustup-init.sh"

    if command -v curl >/dev/null 2>&1; then
        local meta code url host
        if ! meta="$(curl --proto '=https' --tlsv1.2 -fsSL --max-time 120 -o "$installer" -w '%{http_code} %{url_effective}' https://sh.rustup.rs)"; then
            fail "$EXIT_NETWORK" "Failed to download the official rustup installer from https://sh.rustup.rs (network error)."
        fi
        code="${meta%% *}"
        url="${meta#* }"
        [[ "$code" == "200" ]] || fail "$EXIT_NETWORK" "Unexpected HTTP status '$code' downloading https://sh.rustup.rs."
        [[ "$url" == https://sh.rustup.rs* ]] || fail "$EXIT_NETWORK" "Rustup installer unexpectedly redirected to '$url'; refusing to run a non-official installer."
        host="${url#https://}"
        host="${host%%/*}"
        [[ "$host" == "sh.rustup.rs" ]] || fail "$EXIT_NETWORK" "Rustup installer came from unexpected host '$host'; refusing to run it."
    elif command -v wget >/dev/null 2>&1; then
        if ! wget --https-only --secure-protocol=TLSv1_2 --max-redirect=0 -q -O "$installer" https://sh.rustup.rs; then
            fail "$EXIT_NETWORK" "Failed to download the official rustup installer from https://sh.rustup.rs (network error)."
        fi
    else
        fail "$EXIT_UNSUPPORTED" "Neither curl nor wget is installed; install one to download the official rustup installer from https://sh.rustup.rs."
    fi

    [[ -s "$installer" ]] || fail "$EXIT_NETWORK" "Downloaded rustup installer is empty."
    size="$(wc -c < "$installer" | tr -d '[:space:]')"
    [[ "$size" -ge 1024 ]] || fail "$EXIT_NETWORK" "Downloaded rustup installer is suspiciously small ($size bytes); refusing to run it."
    grep -q "rustup" "$installer" || fail "$EXIT_NETWORK" "Downloaded file does not look like the rustup installer."
    log "Verified rustup installer from official HTTPS host sh.rustup.rs ($size bytes; no pinned checksum — HTTPS + non-empty/content sanity check)."

    if ! sh "$installer" -y --profile minimal --default-toolchain stable; then
        fail "$EXIT_BUILD_FAIL" "rustup installation failed."
    fi
    export PATH="$HOME/.cargo/bin:$PATH"

    if ! rust_usable; then
        fail "$EXIT_BUILD_FAIL" "Rust installation completed but cargo/rustc are not usable. Ensure $HOME/.cargo/bin is on PATH."
    fi
    log "Installed Rust: $(cargo --version), $(rustc --version)"
}

if ! rust_usable && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi

if rust_usable; then
    log "Rust: reusing existing toolchain ($(cargo --version), $(rustc --version))"
else
    install_rust
fi

# --- Linux distro / native prerequisites ------------------------------------
detect_distro() {
    local id="" id_like=""
    if [[ -r /etc/os-release ]]; then
        # shellcheck disable=SC1091
        . /etc/os-release
        id="${ID:-}"
        id_like="${ID_LIKE:-}"
        DISTRO_LABEL="${PRETTY_NAME:-${NAME:-unknown}}"
    fi
    local combined=" ${id,,} ${id_like,,} "
    case "$combined" in
        *" debian "*|*" ubuntu "*) PKG_MGR="apt" ;;
        *" fedora "*|*" rhel "*|*" centos "*) PKG_MGR="dnf" ;;
        *" arch "*|*" archlinux "*) PKG_MGR="pacman" ;;
        *)
            if command -v apt-get >/dev/null 2>&1; then
                PKG_MGR="apt"
            elif command -v dnf >/dev/null 2>&1; then
                PKG_MGR="dnf"
            elif command -v pacman >/dev/null 2>&1; then
                PKG_MGR="pacman"
            fi
            ;;
    esac
}

check_native_deps() {
    MISSING_ITEMS=()
    if ! command -v gcc >/dev/null 2>&1 && ! command -v clang >/dev/null 2>&1 && ! command -v cc >/dev/null 2>&1; then
        MISSING_ITEMS+=("compiler")
    fi
    if ! command -v ld >/dev/null 2>&1; then
        MISSING_ITEMS+=("linker")
    fi
    PKG_CONFIG_BIN="$(command -v pkg-config 2>/dev/null || command -v pkgconf 2>/dev/null || true)"
    if [[ -z "$PKG_CONFIG_BIN" ]]; then
        MISSING_ITEMS+=("pkg-config")
    else
        local mod
        for mod in xkbcommon wayland-client x11 xrandr xi xcursor gl alsa; do
            if ! "$PKG_CONFIG_BIN" --exists "$mod" 2>/dev/null; then
                MISSING_ITEMS+=("lib:$mod")
            fi
        done
    fi
}

format_missing() {
    local out="" item display
    if (( ${#MISSING_ITEMS[@]} == 0 )); then
        printf '\n'
        return 0
    fi
    for item in "${MISSING_ITEMS[@]}"; do
        case "$item" in
            lib:*) display="${item#lib:}" ;;
            *) display="$item" ;;
        esac
        if [[ -z "$out" ]]; then
            out="$display"
        else
            out="$out, $display"
        fi
    done
    printf '%s\n' "$out"
}

package_for() {
    local mgr="$1" item="$2"
    case "$mgr:$item" in
        apt:compiler) printf 'build-essential\n' ;;
        apt:linker) printf 'binutils\n' ;;
        apt:pkg-config) printf 'pkg-config\n' ;;
        apt:lib:xkbcommon) printf 'libxkbcommon-dev\n' ;;
        apt:lib:wayland-client) printf 'libwayland-dev\n' ;;
        apt:lib:x11) printf 'libx11-dev\n' ;;
        apt:lib:xrandr) printf 'libxrandr-dev\n' ;;
        apt:lib:xi) printf 'libxi-dev\n' ;;
        apt:lib:xcursor) printf 'libxcursor-dev\n' ;;
        apt:lib:gl) printf 'libgl1-mesa-dev\n' ;;
        apt:lib:alsa) printf 'libasound2-dev\n' ;;

        dnf:compiler) printf 'gcc\ngcc-c++\nmake\n' ;;
        dnf:linker) printf 'binutils\n' ;;
        dnf:pkg-config) printf 'pkgconf-pkg-config\n' ;;
        dnf:lib:xkbcommon) printf 'libxkbcommon-devel\n' ;;
        dnf:lib:wayland-client) printf 'wayland-devel\n' ;;
        dnf:lib:x11) printf 'libX11-devel\n' ;;
        dnf:lib:xrandr) printf 'libXrandr-devel\n' ;;
        dnf:lib:xi) printf 'libXi-devel\n' ;;
        dnf:lib:xcursor) printf 'libXcursor-devel\n' ;;
        dnf:lib:gl) printf 'mesa-libGL-devel\n' ;;
        dnf:lib:alsa) printf 'alsa-lib-devel\n' ;;

        pacman:compiler) printf 'gcc\nmake\n' ;;
        pacman:linker) printf 'binutils\n' ;;
        pacman:pkg-config) printf 'pkgconf\n' ;;
        pacman:lib:xkbcommon) printf 'libxkbcommon\n' ;;
        pacman:lib:wayland-client) printf 'wayland\n' ;;
        pacman:lib:x11) printf 'libx11\n' ;;
        pacman:lib:xrandr) printf 'libxrandr\n' ;;
        pacman:lib:xi) printf 'libxi\n' ;;
        pacman:lib:xcursor) printf 'libxcursor\n' ;;
        pacman:lib:gl) printf 'mesa\n' ;;
        pacman:lib:alsa) printf 'alsa-lib\n' ;;
        *) printf '' ;;
    esac
}

add_unique_pkg() {
    local p="$1" existing
    [[ -n "$p" ]] || return 0
    if (( ${#PACKAGE_LIST[@]} > 0 )); then
        for existing in "${PACKAGE_LIST[@]}"; do
            [[ "$existing" == "$p" ]] && return 0
        done
    fi
    PACKAGE_LIST+=("$p")
}

build_package_list() {
    PACKAGE_LIST=()
    local item pkg mod
    for item in "${MISSING_ITEMS[@]}"; do
        while IFS= read -r pkg; do
            add_unique_pkg "$pkg"
        done < <(package_for "$PKG_MGR" "$item")
    done
    # If pkg-config was missing, library checks could not run; include them all.
    local need_all_libs=0
    if (( ${#MISSING_ITEMS[@]} > 0 )); then
        for item in "${MISSING_ITEMS[@]}"; do
            if [[ "$item" == "pkg-config" ]]; then
                need_all_libs=1
            fi
        done
    fi
    if (( need_all_libs == 1 )); then
        for mod in xkbcommon wayland-client x11 xrandr xi xcursor gl alsa; do
            while IFS= read -r pkg; do
                add_unique_pkg "$pkg"
            done < <(package_for "$PKG_MGR" "lib:$mod")
        done
    fi
}

ensure_native_deps() {
    detect_distro
    log "Distro: $DISTRO_LABEL (package manager: ${PKG_MGR:-unknown})"
    check_native_deps
    if (( ${#MISSING_ITEMS[@]} == 0 )); then
        log "Native prerequisites: OK (compiler, linker, pkg-config, X11/Wayland/GL/ALSA dev libs)"
        return 0
    fi

    local missing_list
    missing_list="$(format_missing)"
    log "Missing native prerequisites: $missing_list"
    if [[ -z "$PKG_CONFIG_BIN" ]]; then
        log "Note: pkg-config is missing, so the native libraries could not be verified yet; all required dev packages are included below."
    fi

    if [[ -z "$PKG_MGR" ]]; then
        cat >&2 <<'EOF'
ERROR: Missing Linux native build prerequisites and no supported package manager (apt, dnf, pacman) was detected.
Install a C compiler/ld, pkg-config, and development packages for:
  libxkbcommon, wayland-client, libx11, libxrandr, libxi, libxcursor, libGL, alsa
Then re-run ./compile.sh.
EOF
        exit "$EXIT_MISSING_PREREQ"
    fi

    build_package_list
    if (( ${#PACKAGE_LIST[@]} == 0 )); then
        fail "$EXIT_MISSING_PREREQ" "Could not map missing prerequisites ($missing_list) to packages for $PKG_MGR. Install them manually and re-run."
    fi

    local -a sudo_prefix=()
    if [[ "$(id -u)" -ne 0 ]]; then
        sudo_prefix=(sudo)
    fi
    local sudo_str=""
    if (( ${#sudo_prefix[@]} > 0 )); then
        sudo_str="sudo "
    fi

    local pkgstr="${PACKAGE_LIST[*]}"
    local display_cmd=""
    case "$PKG_MGR" in
        apt)
            display_cmd="${sudo_str}apt-get update && ${sudo_str}apt-get install -y $pkgstr"
            ;;
        dnf)
            display_cmd="${sudo_str}dnf install -y $pkgstr"
            ;;
        pacman)
            display_cmd="${sudo_str}pacman -S --needed --noconfirm $pkgstr"
            ;;
    esac

    if (( ${#sudo_prefix[@]} > 0 )) && ! command -v sudo >/dev/null 2>&1; then
        printf 'ERROR: sudo is not installed; cannot auto-install prerequisites. Install manually:\n  %s\n' "${display_cmd#sudo }" >&2
        exit "$EXIT_MISSING_PREREQ"
    fi

    log "Prerequisites can be installed with:"
    log "  $display_cmd"

    if [[ ! -t 0 ]]; then
        log "Non-interactive input: not installing automatically. Run the command above, then re-run ./compile.sh."
        exit "$EXIT_MISSING_PREREQ"
    fi

    local answer=""
    read -r -p "Run this command now? [y/N] " answer || answer=""
    case "$answer" in
        y|Y|yes|YES) ;;
        *)
            log "Declined; install the missing prerequisites manually and re-run ./compile.sh."
            exit "$EXIT_MISSING_PREREQ"
            ;;
    esac

    case "$PKG_MGR" in
        apt)
            if ! "${sudo_prefix[@]}" apt-get update; then
                fail "$EXIT_MISSING_PREREQ" "apt-get update failed; install the prerequisites manually and re-run."
            fi
            if ! "${sudo_prefix[@]}" apt-get install -y "${PACKAGE_LIST[@]}"; then
                fail "$EXIT_MISSING_PREREQ" "apt-get install failed; install the prerequisites manually and re-run."
            fi
            ;;
        dnf)
            if ! "${sudo_prefix[@]}" dnf install -y "${PACKAGE_LIST[@]}"; then
                fail "$EXIT_MISSING_PREREQ" "dnf install failed; install the prerequisites manually and re-run."
            fi
            ;;
        pacman)
            if ! "${sudo_prefix[@]}" pacman -S --needed --noconfirm "${PACKAGE_LIST[@]}"; then
                fail "$EXIT_MISSING_PREREQ" "pacman install failed; install the prerequisites manually and re-run."
            fi
            ;;
    esac

    check_native_deps
    if (( ${#MISSING_ITEMS[@]} > 0 )); then
        fail "$EXIT_MISSING_PREREQ" "Prerequisites still missing after installation: $(format_missing). Install them manually and re-run."
    fi
    log "Native prerequisites installed and verified."
}

ensure_native_deps

# --- JDK 21 check ------------------------------------------------------------
java_is_21() {
    local out="$1"
    [[ "$out" =~ version\ \"21(\.|\") ]] && return 0
    [[ "$out" =~ (openjdk|java)[[:space:]]+21(\.|[[:space:]]|$) ]] && return 0
    return 1
}

javac_is_21() {
    local out="$1"
    [[ "$out" =~ ^javac[[:space:]]+21(\.|$) ]] && return 0
    return 1
}

jdk_candidate_ok() {
    local java_bin="$1" javac_bin="$2"
    [[ -x "$java_bin" && -x "$javac_bin" ]] || return 1
    local jout cout
    jout="$("$java_bin" -version 2>&1 || true)"
    cout="$("$javac_bin" -version 2>&1 || true)"
    java_is_21 "$jout" && javac_is_21 "$cout"
}

select_jdk21() {
    local candidate_home=""
    if [[ -n "${JAVA_HOME:-}" ]] && jdk_candidate_ok "$JAVA_HOME/bin/java" "$JAVA_HOME/bin/javac"; then
        candidate_home="$JAVA_HOME"
    elif command -v java >/dev/null 2>&1 && command -v javac >/dev/null 2>&1; then
        local java_path javac_path resolved
        java_path="$(command -v java)"
        javac_path="$(command -v javac)"
        if jdk_candidate_ok "$java_path" "$javac_path"; then
            resolved="$(readlink -f "$java_path" 2>/dev/null || printf '%s' "$java_path")"
            candidate_home="$(dirname "$(dirname "$resolved")")"
        fi
    fi

    if [[ -z "$candidate_home" ]]; then
        local dir
        shopt -s nullglob
        for dir in /usr/lib/jvm/*21* /usr/lib/jvm/*-21* /opt/java/*21* "$HOME"/.sdkman/candidates/java/*21*; do
            [[ -d "$dir" ]] || continue
            if jdk_candidate_ok "$dir/bin/java" "$dir/bin/javac"; then
                candidate_home="$dir"
                break
            fi
        done
        shopt -u nullglob
    fi

    if [[ -n "$candidate_home" ]]; then
        export JAVA_HOME="$candidate_home"
        export PATH="$candidate_home/bin:$PATH"
        return 0
    fi
    return 1
}

if ! select_jdk21; then
    found_java="not found"
    if command -v java >/dev/null 2>&1; then
        found_java="$(java -version 2>&1 | tr '\n' ' ' || true)"
    fi
    cat >&2 <<EOF
ERROR: JDK 21 is required to build the Java mods (detected: $found_java).
Install JDK 21 and ensure java/javac 21 are on PATH (or set JAVA_HOME to the JDK 21):
  Debian/Ubuntu: sudo apt-get install -y openjdk-21-jdk
  Fedora:        sudo dnf install -y java-21-openjdk-devel
  Arch:          sudo pacman -S --needed jdk21-openjdk
  Or Eclipse Temurin 21: https://adoptium.net/temurin/releases/?version=21
EOF
    exit "$EXIT_MISSING_PREREQ"
fi
log "JDK: using $JAVA_HOME ($(javac -version 2>&1 | tr -d '\r\n' || true))"

# --- Tests (before build) ----------------------------------------------------
if (( RUN_TESTS == 1 )); then
    step "Running tests (cargo test --workspace + Gradle :common:test)"
    if ! (cd "$LAUNCHER_DIR" && cargo test --workspace); then
        fail "$EXIT_BUILD_FAIL" "Rust tests failed (cargo test --workspace)."
    fi
    if ! (cd "$MOD_DIR" && ./gradlew :common:test --console=plain); then
        fail "$EXIT_BUILD_FAIL" "Java tests failed (Gradle :common:test)."
    fi
fi

# --- Rust launcher -----------------------------------------------------------
if (( DEBUG == 1 )); then
    profile_name="debug"
    cargo_build_args=(build)
else
    profile_name="release"
    cargo_build_args=(build --release)
fi

step "Building Rust launcher ($profile_name)"
if ! (cd "$LAUNCHER_DIR" && cargo "${cargo_build_args[@]}"); then
    fail "$EXIT_BUILD_FAIL" "Rust launcher build failed."
fi

LAUNCHER_BUILT="$LAUNCHER_DIR/target/$profile_name/rosty"
[[ -x "$LAUNCHER_BUILT" ]] || fail "$EXIT_BUILD_FAIL" "Expected launcher binary not found at $LAUNCHER_BUILT."

# --- Java mods ---------------------------------------------------------------
step "Building Java mods (fabric, forge, neoforge)"
if (( DEBUG == 1 )); then
    log "Debug mode: Gradle has no separate debug variant; building the mod jars with assemble."
    gradle_tasks=(:fabric:assemble :forge:assemble :neoforge:assemble)
else
    gradle_tasks=(:fabric:build :forge:build :neoforge:build)
fi
if ! (cd "$MOD_DIR" && ./gradlew "${gradle_tasks[@]}" --console=plain); then
    fail "$EXIT_BUILD_FAIL" "Gradle mod build failed."
fi

# --- Collect artifacts -------------------------------------------------------
step "Collecting artifacts into $DIST_DIR"
mkdir -p "$DIST_DIR"
rm -f "$DIST_DIR/rosty" "$DIST_DIR/rosty.exe" "$DIST_DIR"/rosty-*.jar

if ! cp -f "$LAUNCHER_BUILT" "$DIST_DIR/rosty"; then
    fail "$EXIT_BUILD_FAIL" "Failed to copy launcher binary into $DIST_DIR."
fi
chmod +x "$DIST_DIR/rosty"
log "  launcher -> $DIST_DIR/rosty"

for loader in fabric forge neoforge; do
    libs_dir="$MOD_DIR/$loader/build/libs"
    shopt -s nullglob
    jars=("$libs_dir"/*.jar)
    shopt -u nullglob
    if (( ${#jars[@]} == 0 )); then
        fail "$EXIT_BUILD_FAIL" "No mod jars found for $loader in $libs_dir."
    fi
    for jar in "${jars[@]}"; do
        jar_name="$(basename "$jar")"
        if ! cp -f "$jar" "$DIST_DIR/$jar_name"; then
            fail "$EXIT_BUILD_FAIL" "Failed to copy $jar into $DIST_DIR."
        fi
        log "  mod -> $DIST_DIR/$jar_name"
    done
done

step "Build complete"
log "Launcher binary: $DIST_DIR/rosty"
log "Artifacts directory: $DIST_DIR"
exit "$EXIT_OK"
