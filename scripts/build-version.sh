#!/bin/sh
# Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
# SPDX-License-Identifier: AGPL-3.0-or-later

# Gives a GitHub build its own version: prints the variables the Rust build reads (see
# `VERSION` in crates/southpaw-binds/src/lib.rs), to append to $GITHUB_ENV.
#   a v* tag: 0.1.0 (the tag must match)   Release, run by hand: 0.1.0-rc.<run>   CI: 0.1.0-ci.<run>
# COMMIT: the commit built; for a pull request its own last one, not GitHub's temporary merge.
set -eu
base=$(sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' "$(dirname "$0")/../app/src-tauri/tauri.conf.json")
[ -n "$base" ] || { echo "no version in tauri.conf.json" >&2; exit 1; }
case "$GITHUB_REF" in
  refs/tags/v*)
    [ "$GITHUB_REF" = "refs/tags/v$base" ] || { echo "tag ${GITHUB_REF#refs/tags/} does not match version $base in tauri.conf.json" >&2; exit 1; }
    version=$base ;;
  *) version=$base-$1.$GITHUB_RUN_NUMBER ;;
esac
echo "SPB_VERSION=$version"
echo "SPB_COMMIT=$(printf %.7s "$COMMIT")"
