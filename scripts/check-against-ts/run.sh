#!/usr/bin/env bash
# Runs the TypeScript library (@azerothian/graphql-jtd 4.x) over
# tests/fixtures/*.graphql with the same options as tests/it/golden.rs, and
# checks it gives the same JSON as tests/fixtures/*.json.
#
#   scripts/check-against-ts/run.sh [git ref | path to a local checkout]
#
# The default is the main branch of github.com/Azerothian/graphql-jtd.
# Needs git, node and npx. Works in a temporary directory.
#
# Values are compared, not bytes: in relay.*.post the TypeScript test
# callback builds metadata with `{...metadata, name}`, which puts `name`
# after `id`; this crate always writes `name` first.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
fixtures=$(cd "$here/../../tests/fixtures" && pwd)
source=${1:-main}
work=$(mktemp -d "${TMPDIR:-/var/tmp}/graphql-jtd-check.XXXXXX")
trap 'rm -rf "$work"' EXIT

if [ -d "$source" ]; then
  mkdir "$work/ts"
  (cd "$source" && git ls-files -co --exclude-standard -z | xargs -0 cp --parents -t "$work/ts")
else
  git clone -q https://github.com/Azerothian/graphql-jtd "$work/ts"
  git -C "$work/ts" checkout -q "$source"
fi
cd "$work/ts"
npx -y pnpm@9 install --frozen-lockfile >"$work/install.log" 2>&1 || {
  cat "$work/install.log"; exit 1; }
cp "$here/gen.test.ts" __tests__/gen.test.ts
cat > jest.gen.config.js <<'JS'
module.exports = { preset: "ts-jest", testEnvironment: "node", testMatch: ["**/gen.test.ts"],
  globals: { "ts-jest": { diagnostics: false } } };
JS
mkdir "$work/out"
cp "$fixtures"/*.graphql "$work/out/"
FIXTURES="$work/out" npx jest -c jest.gen.config.js >/dev/null 2>&1 || {
  FIXTURES="$work/out" npx jest -c jest.gen.config.js; exit 1; }

python3 - "$work/out" "$fixtures" <<'PY'
import glob, json, os, sys
out, fixtures = sys.argv[1:]
bad = 0
for f in sorted(glob.glob(os.path.join(out, "*.json"))):
    name = os.path.basename(f)
    if json.load(open(f)) == json.load(open(os.path.join(fixtures, name))):
        print(f"same      {name}")
    else:
        print(f"DIFFERENT {name}")
        bad += 1
sys.exit(1 if bad else 0)
PY
