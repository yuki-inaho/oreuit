#!/bin/sh
# Reproduce the checked-in source snapshot, excluding itself and build output.
set -eu
script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$script_dir/.."
exec cargo run --locked -- \
  --directory . \
  --ignore-dirs +,temp \
  --extensions +,.sh,.yml,.yaml \
  --whitelist-filenames Dockerfile,Makefile,justfile,Cargo.lock \
  --ignore-files summary.txt_example \
  --output summary.txt_example
