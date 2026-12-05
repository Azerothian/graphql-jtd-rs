#!/usr/bin/env bash
# Runs the TypeScript library (@azerothian/graphql-jtd 4.x) over
# tests/fixtures/*.graphql with the same options as tests/it/golden.rs, and
# checks it gives the same JSON as tests/fixtures/*.json.
#
#   scripts/check-against-ts/run.sh [git ref | path to a local checkout]
#
# The default is the main branch of github.com/Azerothian/graphql-jtd.
# Needs git, node and npx, and network access (it clones the repository
# unless given a local checkout, and installs its dependencies with pnpm).
# Works in a temporary directory. CI does not run it, because of the network
# install; run it by hand after a change to the mapping.
#
# Values are compared, not bytes: in relay.*.post the TypeScript test
# callback builds metadata with `{...metadata, name}`, which puts `name`
# after `id`; this crate always writes `name` first.
set -euo pipefail

for tool in git node npx; do
  command -v "$tool" >/dev/null || { echo "check-against-ts: needs $tool" >&2; exit 2; }
done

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

node - "$work/out" "$fixtures" <<'JS'
const fs = require("fs"), path = require("path"), { isDeepStrictEqual } = require("util");
const [out, fixtures] = process.argv.slice(2);
const names = fs.readdirSync(out).filter((f) => f.endsWith(".json")).sort();
if (names.length === 0) {
  console.log("the TypeScript side wrote nothing");
  process.exit(1);
}
let bad = 0;
for (const name of names) {
  const read = (dir) => JSON.parse(fs.readFileSync(path.join(dir, name), "utf8"));
  if (isDeepStrictEqual(read(out), read(fixtures))) {
    console.log(`same      ${name}`);
  } else {
    console.log(`DIFFERENT ${name}`);
    bad++;
  }
}
process.exit(bad ? 1 : 0);
JS
