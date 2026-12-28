import {
  App,
  cacheV4,
  checkoutV7,
  downloadArtifactV8,
  expression,
  Job,
  nixInstallerActionV23,
  RunnerLabel,
  Stack,
  uploadArtifactV7,
  Workflow,
} from '@factbird/cdkactions';

const { github, hashFiles, startsWith } = expression;

const checkout = checkoutV7.pinned('3d3c42e5aac5ba805825da76410c181273ba90b1', 'v7.0.1');
const installNix = nixInstallerActionV23.pinned('3138316df39ed29be04236d7ffc686fa525866aa', 'v23');
const cache = cacheV4.pinned('0057852bfaa89a56745cba8c7296529d2fc39830', 'v4.3.0');
const uploadArtifact = uploadArtifactV7.pinned(
  'cf430e030ddbb5b0abf93d22962f4752f3646cd9',
  'v7.0.2',
);
const downloadArtifact = downloadArtifactV8.pinned(
  '9000827ccba6bdab643e8b6fd33ac0654aef8333',
  'v8.0.2',
);

/** The nixpkgs commit in devenv.lock, so CI and the lock file agree on every package. */
const DEVENV = 'github:NixOS/nixpkgs/fd1462031fdee08f65fd0b4c6b64e22239a77870#devenv';
const PACKAGE_ARTIFACT = 'waterline-package';

/** The default App adds the workflow that checks these manifests against this file. */
const app = new App({ outdir: '../workflows' });
const stack = new Stack(app, 'waterline');

const ci = new Workflow(stack, 'ci', {
  name: 'CI',
  on: {
    push: { branches: ['main'], tags: ['v*'] },
    pullRequest: {},
    workflowDispatch: {},
  },
  permissions: { contents: 'read' },
});

const shell = (cacheName: string) => [
  checkout({ id: 'checkout', name: 'Check out' }),
  installNix({ id: 'install-nix', name: 'Install Nix' }),
  cache({
    id: 'cache',
    name: 'Restore the cargo cache',
    with: {
      path: '~/.cargo/registry\ntarget',
      key: `${cacheName}-${hashFiles('Cargo.lock', 'devenv.lock', 'nix/verus.nix', 'recognition/assets.mjs')}`,
    },
  }),
  { name: 'Install devenv', run: `nix profile install ${DEVENV}` },
];

const prove = new Job(ci, 'prove', {
  name: 'Prove the planner',
  runsOn: RunnerLabel.UBUNTU_LATEST,
  timeoutMinutes: 30,
  steps: [...shell('prove'), { name: 'Verify', run: 'devenv shell -- just verify' }],
});

const check = new Job(ci, 'check', {
  name: 'Format, lint and test',
  runsOn: RunnerLabel.UBUNTU_LATEST,
  timeoutMinutes: 30,
  steps: [...shell('check'), { name: 'Check', run: 'devenv shell -- just fmt-check lint test' }],
});

const build = new Job(ci, 'build', {
  name: 'Build the application',
  runsOn: RunnerLabel.UBUNTU_LATEST,
  timeoutMinutes: 30,
  steps: [
    ...shell('build'),
    { name: 'Build and pack', run: 'devenv shell -- just package' },
    uploadArtifact({
      id: 'upload-package',
      name: 'Keep the package',
      with: {
        name: PACKAGE_ARTIFACT,
        path: 'target/waterline-*.tgz',
        ifNoFilesFound: 'error',
        retentionDays: 7,
      },
    }),
  ],
});

const release = new Job(ci, 'release', {
  name: 'Publish the release',
  runsOn: RunnerLabel.UBUNTU_LATEST,
  timeoutMinutes: 5,
  if: startsWith(github.ref, 'refs/tags/v'),
  permissions: { contents: 'write' },
  steps: [
    downloadArtifact({
      id: 'download-package',
      name: 'Fetch the package',
      with: { name: PACKAGE_ARTIFACT },
    }),
    {
      // The file name carries the version in Cargo.toml, so a tag that differs finds no file.
      name: 'Publish',
      run: 'gh release create "$TAG" "waterline-${TAG#v}.tgz" --verify-tag --generate-notes',
      env: { GH_REPO: github.repository, GH_TOKEN: github.token, TAG: github.refName },
    },
  ],
});
release.addDependency(prove);
release.addDependency(check);
release.addDependency(build);

app.synth();
