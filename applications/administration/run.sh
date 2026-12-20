#!/bin/sh
set -eu
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi
export CARGO_TARGET_DIR="$PWD/target"
mode=${1:---admin}
case "$mode" in
    --lending|--test-lending-demo|--admin|--test-admin|--bundle|--test-bundle)
        admin=../../../suitemod-ui/packages/admin
        guidance=../../../suitemod-ui/packages/guidance
        if [ ! -f "$admin/package.json" ] || [ ! -f "$guidance/package.json" ]; then
            echo "Place the suitemod-ui checkout beside suitemod-platform." >&2
            exit 1
        fi
        for dir in "$admin" "$guidance" .; do
            if [ ! -x "$dir/node_modules/.bin/tsc" ]; then
                (cd "$dir" && npm ci --no-audit --no-fund)
            fi
        done
        if [ "$mode" = --test-admin ]; then
            (cd "$admin" && npm run check)
            (cd "$guidance" && npm run check)
            node "$guidance/scripts/guide.mjs" check resources/documentation --strict
            npm run check
        else
            (cd "$admin" && npm run build)
            (cd "$guidance" && npm run build)
        fi
        npm run build
        case "$mode" in
            --lending|--test-lending-demo) set -- --features lending,fixtures ;;
            *) set -- --features admin,fixtures ;;
        esac ;;
    --test-lending) set -- --features lending ;;
    --test-install) set -- --features admin ;;
    --staff) mode=""; set -- --features fixtures ;;
    --test) set -- --features fixtures ;;
    *) echo "Usage: ./run.sh [--lending|--admin|--staff|--test|--test-admin|--test-lending-demo|--test-lending|--test-install|--bundle|--test-bundle]" >&2; exit 2 ;;
esac
case "$mode" in
    --test|--test-admin|--test-lending-demo|--test-lending|--test-install)
        # serde_with lists Chrono as an optional adapter in Cargo.lock.
        # No host variant should enable it, even as a build dependency.
        tree=$(cargo tree --locked "$@" --prefix none --format '{p}' --edges normal,build,dev)
        if printf '%s\n' "$tree" | grep -q '^chrono v'; then
            echo "Unexpected Chrono dependency in $mode" >&2
            cargo tree --locked "$@" --invert chrono >&2
            exit 1
        fi
        cargo fmt --all -- --check
        cargo clippy --locked --all-targets -j 4 "$@" -- -D warnings
        cargo test --locked -j 4 "$@" ;;
esac
cargo build --locked -j 4 "$@"
if [ "$mode" = --test-lending ]; then
    python3 -u lending_check.py
    exec ./run.sh --test-lending-demo
fi
if [ "$mode" = --test-lending-demo ]; then exec python3 -u lending_demo_check.py; fi
if [ "$mode" = --lending ]; then exec python3 -u demo.py --admin; fi
if [ "$mode" = --test-install ]; then python3 -u delivery_check.py; fi
if [ "$mode" = --test-admin ]; then python3 -u identity_check.py; fi
case "$mode" in
    --bundle|--test-bundle) exec python3 -u bundle.py "$mode" ;;
esac
if [ -z "$mode" ]; then exec python3 -u demo.py; fi
exec python3 -u demo.py "$mode"
