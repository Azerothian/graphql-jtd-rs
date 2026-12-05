#!/usr/bin/env bash
# Regenerates tests/fixtures/*.json by running the TypeScript library
# (github.com/Azerothian/graphql-jtd) over tests/fixtures/*.graphql.
#
#   scripts/generate-fixtures/run.sh [git ref, default main]
#
# Needs git, node and npx. Works in a temporary directory.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
fixtures=$(cd "$here/../../tests/fixtures" && pwd)
ref=${1:-main}
work=$(mktemp -d "${TMPDIR:-/var/tmp}/graphql-jtd-fixtures.XXXXXX")
trap 'rm -rf "$work"' EXIT

git clone -q https://github.com/Azerothian/graphql-jtd "$work/ts"
cd "$work/ts"
git checkout -q "$ref"
# The source imports @vostro/jtd-types; package.json at 3.0.0 names
# @azerothian/jtd-types. Only const enums and types come from it, and the
# fixtures run with type checking off, so either works.
sed -i 's#"@azerothian/jtd-types": "[^"]*"#"@vostro/jtd-types": "^1.0.2"#' package.json
npx -y pnpm@9 install --no-frozen-lockfile >/dev/null
cp "$here/gen.test.ts" __tests__/gen.test.ts
cat > jest.gen.config.js <<'JS'
module.exports = { preset: "ts-jest", testEnvironment: "node", testMatch: ["**/gen.test.ts"],
  globals: { "ts-jest": { diagnostics: false } } };
JS
FIXTURES="$fixtures" npx jest -c jest.gen.config.js
echo "fixtures written to $fixtures"
