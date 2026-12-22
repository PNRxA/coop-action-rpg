#!/usr/bin/env bash
# Builds each old commit's client logic and dumps its saves (golden fixtures).
set -u
REPO="$(git rev-parse --show-toplevel)"
G="${GOLDEN_WORK:-/tmp/golden}"; SRC="$REPO/crates/client/tests/fixtures/saves"
export CARGO_TARGET_DIR=$G/target CARGO_BUILD_JOBS=2
for c in "$@"; do
  W=$G/wt-$c
  rm -rf "$W"; mkdir -p "$W"
  # Companions with bonds (from 4d460b1): their anchors are compiled in, their records are dumped.
  MORE=(); STRIP=(-e 's/COMPANIONS(&mut c, &mut a);//' -e '/^\/\/ (Only for commits that have companions/,$d')
  if git -C "$REPO" cat-file -e "$c:crates/client/src/logic/companion/bond.rs" 2>/dev/null; then
    MORE=(godot/assets/companions/companions.json); STRIP=()
  fi
  git -C "$REPO" archive "$c" "${MORE[@]}" crates Cargo.toml Cargo.lock rust-toolchain.toml rustfmt.toml clippy.toml godot/data godot/levels | tar -x -m -C "$W" || { echo "$c: archive failed"; continue; }
  mkdir -p "$W/crates/client/tests"
  sed -e 's/EXTRA_CHARACTER(&mut c);//' -e 's/SETTINGS_JSON(&s)/s.merge_into_json("{}")/' "${STRIP[@]}" "$SRC/golden_dump.rs.txt" > "$W/crates/client/tests/golden_dump.rs"
  [ -f "$G/extra-$c.sh" ] && bash "$G/extra-$c.sh" "$W"
  ( cd "$W" && GOLDEN_OUT="$SRC/$c" cargo test -p coop-client --test golden_dump -- --nocapture ) > "$G/log-$c.txt" 2>&1
  echo "$c: exit $? $(ls $G/out/$c 2>/dev/null | tr '\n' ' ')"
  rm -rf "$W"
done
