import { cp, mkdir } from "node:fs/promises";

await mkdir("public/vendor", { recursive: true });
for (const [source, target] of [
  ["fflate/esm/browser.js", "fflate.mjs"],
  ["fflate/LICENSE", "fflate-license.txt"],
  ["verovio/dist/verovio-module.mjs", "verovio-module.mjs"],
  ["verovio/dist/verovio.mjs", "verovio.mjs"],
  ["@tonejs/midi/build/Midi.js", "midi.js"],
  ["dompurify/dist/purify.es.mjs", "purify.mjs"],
  ["pdfjs-dist/build/pdf.min.mjs", "pdf.mjs"],
  ["pdfjs-dist/build/pdf.worker.min.mjs", "pdf.worker.mjs"],
  ["pdfjs-dist/cmaps", "cmaps"],
  ["pdfjs-dist/standard_fonts", "standard_fonts"],
  ["pdfjs-dist/wasm", "wasm"],
  ["pdfjs-dist/LICENSE", "pdfjs-license.txt"],
  ["@tonejs/midi/LICENSE.md", "midi-license.txt"],
  ["dompurify/LICENSE", "purify-license.txt"],
]) {
  await cp("node_modules/" + source, "public/vendor/" + target, { recursive: true });
}

await cp("fixtures/rehearsal.musicxml", "public/vendor/study.musicxml");

// Salamander Grand Piano V3 by Alexander Holm (CC BY 3.0).
// Use MIDI numbers so sharp signs never become URL fragments.
await mkdir("public/vendor/piano", { recursive: true });
for (const layer of [4, 8, 12, 16]) {
  const source = `node_modules/@audio-samples/piano-velocity${layer}`;
  for (let key = 21; key <= 108; key += 3) {
    const pitch = ["C", "D#", "F#", "A"][(key % 12) / 3];
    const octave = Math.floor(key / 12) - 1;
    await cp(`${source}/audio/${pitch}${octave}v${layer}.ogg`, `public/vendor/piano/${key}-${layer}.ogg`);
  }
  await cp(`${source}/README.md`, `public/vendor/piano/credits-${layer}.md`);
}
