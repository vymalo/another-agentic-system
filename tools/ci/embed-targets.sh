#!/usr/bin/env sh
# Compile the embedded crate set for one target and report the size of what it builds (ADR 0076 decision 2,
# epic #382 slice E5).
#
# The set is the one tools/embedded-deps/check.sh guards: `orch-embed` (the library composition root, on the
# SQLite store) and `orch-agent-adam` with only its `embedded` feature (the local agent over adam's engine). What is
# measured is a STATICLIB of each: the `.a` an application links, which holds the crate and every dependency it
# brings, SQLite included. The crates are rlibs by default, and an rlib is a half-finished object (metadata and
# unlinked code) whose size says little about what an application ships. The number is a ceiling: nothing is
# dead-stripped or stripped yet, which the application's own link does. It changes when a dependency comes or goes,
# which is what this job is for.
#
# Usage: sh tools/ci/embed-targets.sh <rust-target-triple>
#        run from the repository root; the workspace is orchestrator/.
#   aarch64-linux-android  needs the Android NDK: ANDROID_NDK_HOME (or ANDROID_NDK_LATEST_HOME, which GitHub's
#                          ubuntu image sets) names it. The cc crate compiles SQLite with the NDK's clang; a staticlib
#                          is not linked, so no linker is configured.
#   *-apple-*              needs a macOS runner (Xcode's SDK for the C compiler).
# Environment: CARGO_TARGET_DIR (optional) where cargo builds; ANDROID_API (default 26) the NDK API level.
# Output: one line per crate on stdout, the same as a table in $GITHUB_STEP_SUMMARY when it is set.
# Exit 0 = every crate built and has a size. Exit 1 = a build failed or produced nothing.
set -eu

target=${1:-}
if [ -z "$target" ]; then
  echo "usage: sh tools/ci/embed-targets.sh <rust-target-triple>" >&2
  exit 2
fi
workspace=orchestrator
if [ ! -d "$workspace" ]; then
  echo "::error::$workspace does not exist; run this from the repository root." >&2
  exit 1
fi

# The pinned toolchain's own file (orchestrator/rust-toolchain.toml) decides the version, so the target is added
# from inside the workspace: added from the repository root it would go to another toolchain than cargo's.
(cd "$workspace" && rustup target add "$target" >/dev/null)

if [ "$target" = aarch64-linux-android ]; then
  ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}
  if [ -z "$ndk" ] || [ ! -d "$ndk" ]; then
    echo "::error::$target needs the Android NDK: set ANDROID_NDK_HOME." >&2
    exit 1
  fi
  case $(uname -s) in
    Darwin) host=darwin-x86_64 ;;
    *) host=linux-x86_64 ;;
  esac
  bin="$ndk/toolchains/llvm/prebuilt/$host/bin"
  if [ ! -x "$bin/llvm-ar" ]; then
    echo "::error::no NDK toolchain at $bin." >&2
    exit 1
  fi
  api=${ANDROID_API:-26}
  PATH="$bin:$PATH"
  export PATH
  export CC_aarch64_linux_android="$bin/aarch64-linux-android${api}-clang"
  export AR_aarch64_linux_android="$bin/llvm-ar"
fi

# `cargo metadata` knows where the build lands; asking it keeps this script free of a guess about CARGO_TARGET_DIR.
target_dir=$( cd "$workspace" && cargo metadata --format-version 1 --no-deps --locked 2>/dev/null | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' )
if [ -z "$target_dir" ]; then
  echo "::error::cargo metadata could not say where the build lands." >&2
  exit 1
fi

summary=${GITHUB_STEP_SUMMARY:-/dev/null}
{
  echo "### Embedded set for \`$target\`"
  echo
  echo "| Crate | Features | Staticlib | Bytes |"
  echo "|---|---|---|---|"
} >> "$summary"

status=0
# crate:features:library file name (the lib name is the crate's with dashes as underscores).
for spec in "orch-embed::liborch_embed.a" "orch-agent-adam:embedded:liborch_agent_adam.a"; do
  crate=${spec%%:*}
  rest=${spec#*:}
  features=${rest%%:*}
  lib=${rest#*:}
  if [ -n "$features" ]; then
    select="--no-default-features --features $features"
  else
    select=""
  fi
  echo "building $crate${features:+ (features: $features)} for $target"
  # `cargo rustc --crate-type staticlib` builds the library as a staticlib instead of the rlib it is by default.
  # shellcheck disable=SC2086
  if ! ( cd "$workspace" && cargo rustc -p "$crate" $select --lib --release --locked --target "$target" --crate-type staticlib ); then
    echo "::error::$crate does not build for $target."
    echo "| \`$crate\` | ${features:-default} | build failed | |" >> "$summary"
    status=1
    continue
  fi
  file="$target_dir/$target/release/$lib"
  if [ ! -f "$file" ]; then
    echo "::error::$crate built for $target but $file is not there."
    echo "| \`$crate\` | ${features:-default} | missing | |" >> "$summary"
    status=1
    continue
  fi
  bytes=$(wc -c < "$file" | tr -d ' ')
  human=$(awk -v b="$bytes" 'BEGIN { printf "%.1f MiB", b / 1048576 }')
  echo "size: $crate${features:+ ($features)} $target staticlib $bytes bytes ($human)"
  echo "| \`$crate\` | ${features:-default} | $human | $bytes |" >> "$summary"
done
{
  echo
  echo "A release staticlib: the crate and all its dependencies, before the application's link strips and dead-strips it."
} >> "$summary"
exit $status
