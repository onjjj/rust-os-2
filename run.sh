#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo +nightly bootimage --bin blog_os
disk=rustfs.img
if [ ! -e "$disk" ]; then
    tmp=$(mktemp ./rustfs.XXXXXX)
    trap 'rm -f "$tmp"' EXIT
    dd if=/dev/zero of="$tmp" bs=512 count=256 2>/dev/null
    printf RUSTFS01 | dd of="$tmp" conv=notrunc 2>/dev/null
    ln "$tmp" "$disk"
    rm -f "$tmp"
    trap - EXIT
fi
exec python3 share.py qemu-system-x86_64 -monitor none -serial stdio -accel tcg -display cocoa,zoom-to-fit=on \
    -drive format=raw,file=target/x86_64-unknown-none/debug/bootimage-blog_os.bin \
    -drive format=raw,if=ide,index=2,file="$disk"
