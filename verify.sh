#!/bin/sh
# Keep this entry point usable from any directory and from a fresh rustup install.
set -eu
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi

cargo fmt --all -- --check
for variant in --no-default-features --all-features; do
    cargo clippy --locked --workspace --all-targets "$variant" -- -D warnings
    cargo test --locked --workspace "$variant"

    # A workspace test also builds its other members. Check the host's own tree separately.
    tree=$(cargo tree --locked -p directory-demo "$variant" --edges normal --prefix none --format '{p}')
    if printf '%s\n' "$tree" | grep -q '^directory-export '; then
        present=yes
    else
        present=no
    fi
    case "$variant/$present" in
        --no-default-features/no|--all-features/yes) ;;
        *) echo "Unexpected export dependency for $variant" >&2; exit 1 ;;
    esac
done

core=$(cargo tree --locked -p suitemod-platform-core --edges normal --prefix none --format '{p}')
if [ "$(printf '%s\n' "$core" | wc -l)" -ne 1 ]; then
    echo "Review the new runtime dependency in platform-core" >&2
    exit 1
fi
access=$(cargo tree --locked -p suitemod-platform-access --edges normal --prefix none --format '{p}')
if [ "$(printf '%s\n' "$access" | cut -d' ' -f1)" != "suitemod-platform-access
suitemod-platform-core" ]; then
    echo "The access crate must depend only on the core" >&2
    exit 1
fi
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps

# This application owns its lockfile and cannot inherit workspace dependencies.
(
    cd applications/lending
    cargo fmt --all -- --check
    for variant in --no-default-features --all-features; do
        cargo clippy --locked --all-targets "$variant" -- -D warnings
        cargo test --locked "$variant"
    done
)
