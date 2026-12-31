#!/bin/sh
# Bağlama için gereken boş kütüphaneler. İçlerinde kod yoktur: telefonda sistemin gerçek
# kütüphaneleri yüklenir. Böylece derlemek için Android NDK kurmak gerekmez.
set -e
cd "$(dirname "$0")"
for abi in arm64 arm; do
  case $abi in arm64) T="--target=aarch64-linux-android26";; arm) T="--target=armv7a-linux-androideabi26";; esac
  for lib in c m dl log android EGL jnigraphics; do
    : > tmp.c
    while read -r s; do [ -n "$s" ] && echo "void $s(void){}" >> tmp.c; done < "$abi/$lib.txt"
    clang $T -w -ffreestanding -fno-builtin -fno-unwind-tables -O1 -nostdlib -shared -fuse-ld=lld -Wl,-soname,lib$lib.so -Wl,--build-id=none -Wl,-s tmp.c -o $abi/lib$lib.so
  done
  clang $T -O2 -ffreestanding -fno-unwind-tables -c unwind.c -o unwind.o
  rm -f $abi/libunwind.a
  llvm-ar rcsD $abi/libunwind.a unwind.o
done
rm -f tmp.c unwind.o
