// Packs app/dist as an npm package, so that a host pins it like any other dependency.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';

const [, version] = readFileSync('Cargo.toml', 'utf8').match(/^version = "(.+)"$/m);
const staging = 'target/package';

rmSync(staging, { recursive: true, force: true });
mkdirSync(staging, { recursive: true });
cpSync('app/dist', `${staging}/dist`, { recursive: true });
// The host supplies this file. The one here holds the developer's own values.
rmSync(`${staging}/dist/config.json`);
cpSync('LICENSE', `${staging}/LICENSE`);
cpSync('data/LICENSE', `${staging}/LICENSE-watering-data`);
cpSync('recognition/LICENSE-third-party', `${staging}/LICENSE-third-party`);
writeFileSync(
  `${staging}/package.json`,
  JSON.stringify(
    {
      name: '@martinjlowm/waterline',
      version,
      description: 'The Waterline page and its WebAssembly, ready to host',
      license: 'SEE LICENSE IN LICENSE, LICENSE-watering-data and LICENSE-third-party',
      repository: 'github:martinjlowm/waterline',
    },
    null,
    2,
  ),
);
execFileSync('npm', ['pack', '--pack-destination', '..'], { cwd: staging, stdio: 'inherit' });
renameSync(`target/martinjlowm-waterline-${version}.tgz`, `target/waterline-${version}.tgz`);
