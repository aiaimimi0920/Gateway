#!/bin/sh
# BoringSSL still has libssl.a/libcrypto.a archive names after symbol prefixing.
# Give system OpenSSL unique link names while preserving its runtime SONAMEs.
set -eu

if [ "$#" -lt 2 ]; then
    echo "usage: $0 ALIAS_DIR (--github-env | COMMAND [ARGS...])" >&2
    exit 2
fi

case "$1" in
    /*) OPENSSL_LIB_DIR=$1 ;;
    *) echo "OpenSSL alias directory must be absolute" >&2; exit 2 ;;
esac
shift

system_lib_dir=$(pkg-config --variable=libdir openssl)
OPENSSL_INCLUDE_DIR=$(pkg-config --variable=includedir openssl)
test -r "$OPENSSL_INCLUDE_DIR/openssl/ssl.h"
mkdir -p -- "$OPENSSL_LIB_DIR"

for lib in ssl crypto; do
    source="$system_lib_dir/lib$lib.so"
    alias="$OPENSSL_LIB_DIR/libgateway_openssl_$lib.so"
    test -f "$source"
    if [ -L "$alias" ] && [ "$(readlink -- "$alias")" = "$source" ]; then
        continue
    fi
    # Refuse to overwrite an unrelated file, directory or symlink.
    ln -sT -- "$source" "$alias"
done

OPENSSL_LIBS=gateway_openssl_ssl:gateway_openssl_crypto
OPENSSL_STATIC=0
if [ "$1" = "--github-env" ]; then
    test "$#" -eq 1
    printf 'OPENSSL_LIB_DIR=%s\nOPENSSL_INCLUDE_DIR=%s\nOPENSSL_LIBS=%s\nOPENSSL_STATIC=%s\n' \
        "$OPENSSL_LIB_DIR" "$OPENSSL_INCLUDE_DIR" "$OPENSSL_LIBS" "$OPENSSL_STATIC" \
        >> "${GITHUB_ENV:?GitHub Actions environment file is required}"
else
    export OPENSSL_LIB_DIR OPENSSL_INCLUDE_DIR OPENSSL_LIBS OPENSSL_STATIC
    exec "$@"
fi
