// Writes data/plants.json and data/plants.i8: the plants in data/watering.json, and the
// embedding that BioCLIP's text encoder gives each name. Row N of one is row N of the other.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { Tokenizer } from '@huggingface/tokenizers';
import * as ort from 'onnxruntime-node';
import { comparedNames } from './names.mjs';

const ENCODER =
  'https://huggingface.co/jsteinshouer/trail-bingo-bioclip-onnx/resolve/25d50dd481d6a748ce78c8bc513a420bf7d3d279';
const ENCODER_SHA256 = 'bd84391a49fe76923dd5e72bd3a4b0ae05008090b0453517ccf699c1990a513e';
const CONTEXT_TOKENS = 77;
const BATCH = 32;

const PROMPTS = [
  ({ comparedAs }) => `a photo of ${comparedAs}.`,
  ({ comparedAs, commonName }) => `a photo of ${comparedAs} with common name ${commonName}.`,
];

async function download(file) {
  const response = await fetch(`${ENCODER}/${file}`);
  if (!response.ok) throw new Error(`${file} answered ${response.status}`);
  return Buffer.from(await response.arrayBuffer());
}

/** Scales the row so that its largest value is 127. A cosine does not depend on the scale. */
function quantize(row) {
  const largest = Math.max(...row.map(Math.abs));
  return row.map((value) => Math.round((value / largest) * 127));
}

const [model, tokenizerJson, tokenizerConfig] = await Promise.all(
  ['text_encoder_fp16.onnx', 'tokenizer.json', 'tokenizer_config.json'].map(download),
);
const sha256 = createHash('sha256').update(model).digest('hex');
if (sha256 !== ENCODER_SHA256) throw new Error(`the text encoder has the SHA-256 ${sha256}`);
const tokenizer = new Tokenizer(JSON.parse(tokenizerJson), JSON.parse(tokenizerConfig));
const session = await ort.InferenceSession.create(model);

async function embed(texts) {
  const ids = new BigInt64Array(texts.length * CONTEXT_TOKENS);
  texts.forEach((text, row) => {
    const tokens = tokenizer.encode(text).ids;
    if (tokens.length > CONTEXT_TOKENS) throw new Error(`too long: ${text}`);
    ids.set(tokens.map(BigInt), row * CONTEXT_TOKENS);
  });
  const { embeddings } = await session.run({
    input_ids: new ort.Tensor('int64', ids, [texts.length, CONTEXT_TOKENS]),
  });
  const width = embeddings.dims[1];
  return texts.map((_, row) => Array.from(embeddings.data.slice(row * width, (row + 1) * width)));
}

const names = comparedNames(JSON.parse(readFileSync('../data/watering.json', 'utf8')));
const rows = [];
for (let start = 0; start < names.length; start += BATCH) {
  const batch = names.slice(start, start + BATCH);
  const [plain, withCommonName] = [
    await embed(batch.map(PROMPTS[0])),
    await embed(batch.map(PROMPTS[1])),
  ];
  rows.push(...plain.map((row, i) => quantize(row.map((v, q) => v + withCommonName[i][q]))));
}

const plants = names.map(({ species, commonName, careId }) => ({ species, commonName, careId }));
writeFileSync('../data/plants.json', `${JSON.stringify(plants)}\n`);
writeFileSync('../data/plants.i8', Int8Array.from(rows.flat()));
console.log(`${plants.length} names`);
