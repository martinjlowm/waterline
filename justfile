_default:
    @just --list

# Every gate CI runs
check: fmt-check verify test lint build

# Prove the planner against its specification
verify:
    cargo-verus verify -p planner

# The seams that Verus does not cover: Serde, the shipped data and the change of season
test:
    cargo test -p garden

lint:
    cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings

fmt:
    treefmt

fmt-check:
    treefmt --ci

# The browser runtime of the model. The generator's own packages are left out.
[private]
runtime:
    cd recognition && yarn install --frozen-lockfile --production --silent

# Write app/dist, the page and its WebAssembly
build: runtime
    cd app && trunk build --release

# Write target/waterline-<version>.tgz, which is what a release carries
[doc("Pack the built application for a host to install")]
package: build
    node package.mjs

# The application on localhost:8080, rebuilt on every edit
serve: runtime
    cd app && trunk serve

# Write data/plants.json and data/plants.i8 from data/watering.json. Run it after `just data`.
[doc("Embed the plant names for photo recognition")]
embed:
    cd recognition && yarn install --frozen-lockfile --silent && node embed.mjs

# Regenerate the workflows from .github/cdk/main.ts
synth:
    cd .github/cdk && yarn install --frozen-lockfile && yarn build

# Fetch the watering data again, at the commit named here
[doc("Refresh data/watering.json")]
data commit="2a7cb1d7b6dd475dd5054a55142c58cb4073909b":
    curl -sfL https://raw.githubusercontent.com/Luminoid/plantfolio-common-plants/{{ commit }}/dist/common_plants.json \
      | node data/trim.mjs > data/watering.json
