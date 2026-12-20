#!/bin/sh
# "minio" for the S3 tests (crates/vfs/tests/s3_minio.rs): MinIO itself is
# no longer distributed publicly. Behind it runs RustFS, a MinIO-compatible
# S3 server, with the same calls and variables.
#
#   minio --version
#   minio server <folder> --address <host:port>
case "${1:-}" in
    --version) echo "minio (shim for $(rustfs --version 2>/dev/null | head -1))"; exit 0 ;;
    server) shift ;;
    *) echo "minio shim: only --version and server are supported" >&2; exit 2 ;;
esac
dir=$1; shift
addr=:9000
while [ $# -gt 0 ]; do
    case $1 in
        --address) addr=$2; shift 2 ;;
        *) shift ;;
    esac
done
export RUSTFS_OBS_LOG_DIRECTORY="$dir/.logs"
mkdir -p "$RUSTFS_OBS_LOG_DIRECTORY"
exec rustfs server "$dir" --address "$addr" \
    --access-key "${MINIO_ROOT_USER:-minioadmin}" \
    --secret-key "${MINIO_ROOT_PASSWORD:-minioadmin}"
