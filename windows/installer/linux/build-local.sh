#!/bin/sh
# Build and install a local release for the current Linux account.
set -eu

cd "$(dirname "$0")/../.."
target_dir="$PWD/target"
package="$target_dir/package-local/DiffCode"
cargo build --locked --release -p diffcode --target-dir "$target_dir"

triple=$(rustc -vV | sed -n 's/^host: //p')
mkdir -p "$package"
python3 installer/notices.py "$package/THIRD-PARTY-NOTICES.txt" "$triple"
install -m 755 "$target_dir/release/DiffCode" "$package/DiffCode"
install -m 755 installer/linux/install.sh "$package/install.sh"
install -m 644 crates/app/res/DiffCode.png "$package/DiffCode.png"
install -m 644 ../LICENSE "$package/LICENSE.txt"
tar -C "$(dirname "$package")" -czf "$target_dir/DiffCode-linux-$(uname -m).tar.gz" DiffCode
"$package/install.sh"
