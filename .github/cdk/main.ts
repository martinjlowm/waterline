import {
  App,
  cacheV4,
  checkoutV7,
  configureAwsCredentialsV6,
  downloadArtifactV8,
  expression,
  Job,
  nixInstallerActionV23,
  RunnerLabel,
  Stack,
  setupBunV2,
  setupNodeV6,
  uploadArtifactV7,
  Workflow,
} from '@factbird/cdkactions';

const { and, eq, github, hashFiles, neq, secrets, vars } = expression;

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
const setupNode = setupNodeV6.pinned('249970729cb0ef3589644e2896645e5dc5ba9c38', 'v6.5.0');
const setupBun = setupBunV2.pinned('0c5077e51419868618aeaa5fe8019c62421857d6', 'v2.2.0');
const configureAwsCredentials = configureAwsCredentialsV6.pinned(
  '789683517d297d8e6dae7a179e3ab5483a61a739',
  'v6.3.3',
);

/** The nixpkgs commit in devenv.lock, so CI and the lock file agree on every package. */
const DEVENV = 'github:NixOS/nixpkgs/fd1462031fdee08f65fd0b4c6b64e22239a77870#devenv';
const BUNDLE_ARTIFACT = 'waterline-bundle';

/** The default App adds the workflow that checks these manifests against this file. */
const app = new App({ outdir: '../workflows' });
const stack = new Stack(app, 'waterline');

const ci = new Workflow(stack, 'ci', {
  name: 'CI',
  on: {
    push: { branches: ['main'] },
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
      key: `${cacheName}-${hashFiles('Cargo.lock', 'devenv.lock', 'nix/verus.nix')}`,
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
    {
      name: 'Build',
      run: 'devenv shell -- just build',
      env: {
        WATERLINE_GOOGLE_CLIENT_ID: vars.WATERLINE_GOOGLE_CLIENT_ID,
        WATERLINE_PLANTNET_KEY: vars.WATERLINE_PLANTNET_KEY,
      },
    },
    uploadArtifact({
      id: 'upload-bundle',
      name: 'Keep the bundle',
      with: { name: BUNDLE_ARTIFACT, path: 'app/dist', ifNoFilesFound: 'error', retentionDays: 7 },
    }),
  ],
});

const deploy = new Job(ci, 'deploy', {
  name: 'Deploy to AWS',
  runsOn: RunnerLabel.UBUNTU_LATEST,
  timeoutMinutes: 30,
  // The role trusts only this branch. The variable is empty until the AWS account exists.
  if: and(eq(github.ref, 'refs/heads/main'), neq(vars.AWS_DEPLOY_ROLE_ARN, '')),
  permissions: { contents: 'read', idToken: 'write' },
  concurrency: { group: 'deploy', cancelInProgress: false },
  steps: [
    checkout({
      id: 'checkout',
      name: 'Check out the infrastructure',
      with: { repository: 'martinjlowm/aws', ref: 'master', persistCredentials: false },
    }),
    downloadArtifact({
      id: 'download-bundle',
      name: 'Fetch the bundle',
      with: { name: BUNDLE_ARTIFACT, path: 'waterline/bundle' },
    }),
    setupNode({ id: 'setup-node', name: 'Install Node', with: { nodeVersion: '24' } }),
    setupBun({ id: 'setup-bun', name: 'Install Bun' }),
    {
      name: 'Install the CDK',
      run: 'corepack enable\nyarn install --immutable',
    },
    configureAwsCredentials({
      id: 'credentials',
      name: 'Assume the deployment role',
      with: { awsRegion: 'eu-west-1', roleToAssume: vars.AWS_DEPLOY_ROLE_ARN },
    }),
    {
      name: 'Deploy',
      workingDirectory: 'waterline',
      run: 'yarn cdk deploy waterline-dns waterline-site --require-approval never',
      env: { AWS_ORG: secrets.AWS_ORG, WATERLINE_BUNDLE: 'bundle' },
    },
  ],
});
deploy.addDependency(prove);
deploy.addDependency(check);
deploy.addDependency(build);

app.synth();
