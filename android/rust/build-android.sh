#!/bin/sh
# Build libaether_transfer.so for arm64 Android without the NDK and
# install it into jniLibs. Stubs in ~/android-dev/android-stubs
# only carry SONAMEs; real libc/libm/libdl/liblog come from the
# device at load time, so DT_NEEDED entries are mandatory.
# --no-as-needed must come AFTER rustc's own arguments, right
# before the libraries, or lld drops every DT_NEEDED.
set -eu
cd "$(dirname "$0")/aether-transfer-core"
export PATH="$HOME/.cargo/bin:$PATH"
WRAP="$(mktemp)"
trap 'rm -f "$WRAP"' EXIT
cat > "$WRAP" <<'WRAPEOF'
#!/bin/sh
exec clang --target=aarch64-linux-android21 -fuse-ld=lld \
  -nostdlib -L"$HOME/android-dev/android-stubs" \
  -Wl,-z,max-page-size=16384 "$@" \
  -Wl,--no-as-needed -ldl -llog -lm -lc
WRAPEOF
chmod +x "$WRAP"
rm -rf target/aarch64-linux-android/release/build
RUSTFLAGS="-C linker=$WRAP" cargo build --release \
  --target aarch64-linux-android
SO=target/aarch64-linux-android/release/libaether_transfer.so
for lib in libdl.so liblog.so libm.so libc.so; do
  readelf -d "$SO" | grep -q "NEEDED.*\[$lib\]" || {
    echo "FAIL: DT_NEEDED $lib missing in $SO" >&2; exit 1; }
done
echo "DT_NEEDED ok:"
readelf -d "$SO" | grep NEEDED
mkdir -p ../../app/src/main/jniLibs/arm64-v8a
cp "$SO" ../../app/src/main/jniLibs/arm64-v8a/libaether_transfer.so
echo "Installed to app/src/main/jniLibs/arm64-v8a/libaether_transfer.so"
