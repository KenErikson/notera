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
