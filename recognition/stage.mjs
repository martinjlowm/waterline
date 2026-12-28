// Puts the recognition files beside the page, for the post_build hook of Trunk.
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { MODEL, RUNTIME, RUNTIME_FILES } from './assets.mjs';

const MODEL_SOURCE =
  'https://huggingface.co/TomHarteveld/bioclip-vision-onnx/resolve/ca2ac3d62d33c341c3b97ea638428c9bb8f4e195/onnx/vision_model_quantized.onnx';
const MODEL_SHA256 = '17dc72c40875d003caafb2c2d7c7805d5b118dd3a2080b4b661b47c333a0ffe1';

const here = import.meta.dirname;
const dist = process.env.TRUNK_STAGING_DIR;
const cached = join(here, '..', 'target', 'models', MODEL);

function assertIntact(bytes) {
  const sha256 = createHash('sha256').update(bytes).digest('hex');
  if (sha256 !== MODEL_SHA256) throw new Error(`${MODEL} has the SHA-256 ${sha256}`);
}

if (!existsSync(cached)) {
  const response = await fetch(MODEL_SOURCE);
  if (!response.ok) throw new Error(`${MODEL_SOURCE} answered ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  assertIntact(bytes);
  mkdirSync(join(cached, '..'), { recursive: true });
  writeFileSync(cached, bytes);
}
assertIntact(readFileSync(cached));
cpSync(cached, join(dist, MODEL));

const runtime = join(here, 'node_modules', 'onnxruntime-web', 'dist');
for (const file of RUNTIME_FILES) cpSync(join(runtime, file), join(dist, RUNTIME, file));

cpSync(join(here, 'recognise.mjs'), join(dist, 'recognise.mjs'));
cpSync(join(here, 'assets.mjs'), join(dist, 'recognition-assets.mjs'));
