// The files that change only with their name, so a browser can keep them for good.

export const RUNTIME = 'ort-1.31.1';
export const RUNTIME_FILES = [
  'ort.wasm.min.mjs',
  'ort-wasm-simd-threaded.mjs',
  'ort-wasm-simd-threaded.wasm',
];

/** The image encoder of BioCLIP with int8 weights. The name starts its SHA-256. */
export const MODEL = 'bioclip-17dc72c4.onnx';
