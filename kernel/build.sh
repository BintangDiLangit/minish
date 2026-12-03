#!/bin/sh
set -eu

if [ "$#" -ne 1 ]; then
    echo 'Usage: sh kernel/build.sh OUTPUT_DIRECTORY' >&2
    exit 2
fi

mkdir -p "$1"
output_dir=$(cd "$1" && pwd)
cd "$(dirname "$0")"

build_elf() {
    rustc --edition 2024 --target aarch64-unknown-none-softfloat \
        --crate-name "$1" -D warnings -C panic=abort -C opt-level=2 \
        -C "link-arg=-T$2" "$3" -o "$output_dir/$1.elf"
}

build_elf kernel linker.ld src/main.rs
build_elf hello hello.ld hello.rs
build_elf minish minish.ld minish.rs
