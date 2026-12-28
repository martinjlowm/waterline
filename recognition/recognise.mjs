// A worker that turns the pixels of one photo into the embedding that BioCLIP gives it.
// It answers with `progress` from 0 to 1 while the model arrives, then `embedding` or `error`.
import { MODEL, RUNTIME } from './recognition-assets.mjs';

const SIDE_PX = 224;

async function download(url, onProgress) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url} answered ${response.status}`);
  const size = Number(response.headers.get('content-length'));
  const chunks = [];
  let received = 0;
  for (let reader = response.body.getReader(); ; ) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    received += value.length;
    if (size) onProgress(Math.min(received / size, 1));
  }
  return new Uint8Array(await new Blob(chunks).arrayBuffer());
}

async function embed(pixels) {
  const [ort, model] = await Promise.all([
    import(`./${RUNTIME}/ort.wasm.min.mjs`),
    download(`./${MODEL}`, (progress) => postMessage({ progress })),
  ]);
  // Threads need cross-origin isolation, which would cut off Google's consent window.
  ort.env.wasm.numThreads = 1;
  ort.env.wasm.wasmPaths = new URL(`./${RUNTIME}/`, import.meta.url).href;
  const session = await ort.InferenceSession.create(model);
  const photo = new ort.Tensor('float32', pixels, [1, 3, SIDE_PX, SIDE_PX]);
  const { image_embeds } = await session.run({ pixel_values: photo });
  return image_embeds.data;
}

addEventListener('message', async ({ data }) => {
  try {
    postMessage({ embedding: await embed(data) });
  } catch (error) {
    postMessage({ error: String(error) });
  }
});
