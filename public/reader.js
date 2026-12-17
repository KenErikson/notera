import "./practice.js";
const find = selector => document.querySelector(selector);
const stage = find("#stage");
const paper = find("#paper");
const status = find("#status");
const { source, format } = document.body.dataset;
let page = 1;
let count = 0;
let zoom = 1;
let draw, pause, rendering, reflow;
const pageKey = "notera-page:" + (source || location.pathname);
function savedPage() {
  try {
    const saved = Number(sessionStorage.getItem(pageKey));
    if (Number.isInteger(saved) && saved > 0 && saved <= count) return saved;
  } catch { /* Storage is optional. */ }
  return 1;
}
let generation = 0;

function message(text) {
  status.hidden = !text;
  status.textContent = text;
}

function fit(width, height) {
  const padding = parseFloat(getComputedStyle(stage).padding) * 2;
  const scale = Math.min((stage.clientWidth - padding) / width, (stage.clientHeight - padding) / height);
  paper.style.width = Math.max(1, width * scale * zoom) + "px";
}

async function show(number, reset = true) {
  if (!draw || number < 1 || number > count) return;
  const request = ++generation;
  page = number;
  find("#prev").disabled = page === 1;
  find("#next").disabled = page === count;
  find("#pages").textContent = page + " / " + count;
  try {
    const result = await draw(number, request);
    if (!result || generation !== request) return;
    paper.replaceChildren(result);
    try { sessionStorage.setItem(pageKey, page); } catch { /* Storage is optional. */ }
    if (reset) stage.scrollTo(0, 0);
  } catch (error) {
    if (generation === request) {
      console.error(error);
      message("This page could not be displayed. Try opening the original.");
    }
  }
}

async function pdf(bytes) {
  const pdfjs = await import("/vendor/pdf.mjs");
  pdfjs.GlobalWorkerOptions.workerSrc = "/vendor/pdf.worker.mjs";
  const documentPDF = await pdfjs.getDocument({
    data: bytes, cMapUrl: "/vendor/cmaps/", cMapPacked: true,
    standardFontDataUrl: "/vendor/standard_fonts/", wasmUrl: "/vendor/wasm/"
  }).promise;
  count = documentPDF.numPages;
  draw = async (number, request) => {
    rendering?.cancel();
    const sheet = await documentPDF.getPage(number);
    if (request !== generation) return;
    const { width, height } = sheet.getViewport({ scale: 1 });
    fit(width, height);
    const ratio = Math.min(3, window.devicePixelRatio || 1);
    const scale = Math.min(parseFloat(paper.style.width) * ratio / width, Math.sqrt(14000000 / (width * height)));
    const viewport = sheet.getViewport({ scale });
    const canvas = document.createElement("canvas");
    canvas.width = Math.ceil(viewport.width);
    canvas.height = Math.ceil(viewport.height);
    rendering = sheet.render({ canvas, viewport });
    await rendering.promise;
    return canvas;
  };
}

async function music(bytes) {
  const [{default:init}, {VerovioToolkit}, {default:purify}, {player}] = await Promise.all([
    import("/vendor/verovio-module.mjs"), import("/vendor/verovio.mjs"),
    import("/vendor/purify.mjs"), import("/player.js"), import("/vendor/midi.js")
  ]);
  const xml = new DOMParser().parseFromString(new TextDecoder().decode(bytes), "application/xml");
  if (xml.querySelector("parsererror")) throw new Error("Invalid MusicXML");
  xml.querySelectorAll("image,link").forEach(node => node.remove());
  xml.querySelectorAll("note").forEach((note,index) => note.setAttribute("id", "pitch-" + index));
  const toolkit = new VerovioToolkit(await init());
  // Narrow staves give a phone more systems per page without shrinking the notes.
  const layout = () => {
    const ensemble = xml.querySelectorAll("score-part").length > 1 || Number(xml.querySelector("staves")?.textContent) > 1;
    const pageWidth = Math.round(Math.max(ensemble ? 1260 : 840, Math.min(2100, innerWidth * 2.1)));
    const ratio = Math.min(1.6, Math.max(.62, (innerHeight - 160) / innerWidth));
    return {pageWidth, pageHeight:Math.max(900, Math.round(pageWidth * ratio))};
  };
  let dimensions = layout();
  toolkit.setOptions({svgViewBox:true, ...dimensions, adjustPageHeight:true, breaks:"auto"});
  if (!toolkit.loadData(new XMLSerializer().serializeToString(xml))) throw new Error("Unsupported score");
  count = toolkit.getPageCount();
  function relayout(size) {
    toolkit.setOptions(size);
    toolkit.redoLayout();
    count = toolkit.getPageCount();
  }
  reflow = () => {
    const next = layout();
    if (next.pageWidth === dimensions.pageWidth && next.pageHeight === dimensions.pageHeight) return;
    const anchor = paper.querySelector(".playing, .note")?.id;
    dimensions = next;
    relayout(next);
    page = (anchor && toolkit.getPageWithElement(anchor)) || Math.min(page, count);
  };
  purify.addHook("uponSanitizeAttribute", (_, attr) => {
    if (attr.attrName.endsWith("href") && !attr.attrValue.startsWith("#")) attr.keepAttr = false;
    if (/url\s*\(\s*[^#]/i.test(attr.attrValue)) attr.keepAttr = false;
  });
  function sheet(number) {
    const svg = purify.sanitize(toolkit.renderToSVG(number), {
      USE_PROFILES:{svg:true}, ADD_TAGS:["use"], FORBID_TAGS:["style","image","foreignObject","a"],
      RETURN_DOM_FRAGMENT:true
    }).querySelector("svg");
    if (!svg) throw new Error("No music on this page");
    return svg;
  }
  draw = number => {
    const svg = sheet(number);
    const {width,height} = svg.viewBox.baseVal;
    fit(width,height);
    return svg;
  };
  find("#print").disabled = false;
  find("#print").onclick = () => {
    pause?.();
    const pages = document.createElement("div");
    pages.id = "print-pages";
    try {
      relayout({pageWidth:2100, pageHeight:2970});
      for (let i=1; i<=count; i++) pages.append(sheet(i));
      document.body.append(pages);
      window.print();
    } finally {
      pages.remove();
      relayout(dimensions);
      show(page, false);
    }
  };
  try {
    pause = player(toolkit, number => { if (page !== number) show(number); });
  } catch (error) {
    console.error(error);
    message("Playback is unavailable for this score.");
  }
}

function turn(offset) {
  pause?.();
  show(page + offset);
}
let touch;
stage.addEventListener("touchstart", event => {
  touch = event.touches.length === 1 && stage.scrollWidth <= stage.clientWidth ? event.touches[0] : null;
}, {passive:true});
stage.addEventListener("touchend", event => {
  if (!touch || event.touches.length) return;
  const dx = event.changedTouches[0].clientX - touch.clientX;
  const dy = event.changedTouches[0].clientY - touch.clientY;
  if (Math.abs(dx) > 55 && Math.abs(dx) > 2 * Math.abs(dy)) turn(dx < 0 ? 1 : -1);
  touch = null;
}, {passive:true});
find("#prev").onclick = () => turn(-1);
find("#next").onclick = () => turn(1);
function magnify(value) {
  zoom = Math.min(5, Math.max(.5, value));
  find("#fit").textContent = zoom === 1 ? "Fit" : Math.round(100 * zoom) + "%";
  show(page, false);
}
find("#larger").onclick = () => magnify(zoom * 1.25);
find("#smaller").onclick = () => magnify(zoom / 1.25);
find("#fit").onclick = () => magnify(1);
find("#full").hidden = !document.fullscreenEnabled;
find("#full").onclick = () => document.fullscreenElement ? document.exitFullscreen() : document.body.requestFullscreen();
document.onfullscreenchange = () => {
  find("#full").textContent = document.fullscreenElement ? "Exit full screen" : "Full screen";
};
document.addEventListener("keydown", event => {
  if (event.target.matches("input,select,textarea") || event.altKey || event.ctrlKey || event.metaKey) return;
  if (["ArrowRight","PageDown","ArrowLeft","PageUp"].includes(event.key)) {
    event.preventDefault();
    turn(["ArrowRight","PageDown"].includes(event.key) ? 1 : -1);
  }
});
let resize;
new ResizeObserver(() => {
  clearTimeout(resize);
  resize = setTimeout(() => {
    reflow?.();
    show(page,false);
  }, 120);
}).observe(stage);

try {
  let bytes;
  if (document.body.dataset.catalog) {
    const {openPublic} = await import("/catalog.js");
    bytes = await openPublic(document.body.dataset.catalog);
  } else {
    const response = await fetch(source, {cache:"no-store"});
    if (!response.ok || response.redirected) throw new Error("File not available");
    bytes = new Uint8Array(await response.arrayBuffer());
  }
  message("");
  if (format === "PDF") await pdf(bytes);
  else if (format === "MusicXML") await music(bytes);
  if (!count) throw new Error("No pages");
  await show(savedPage());
} catch (error) {
  console.error(error);
  message(document.body.dataset.catalog
    ? "OpenScore could not load this file. Check your connection or try another score."
    : "This score could not be opened. Check the original file or return to the library.");
}

const versions = find("#versions");
if (versions) {
  const panel = find("#editor");
  versions.onclick = () => {
    panel.hidden = !panel.hidden;
    versions.setAttribute("aria-expanded", !panel.hidden);
  };
  paper.addEventListener("click", event => {
    const note = event.target.closest(".note");
    const pitch = find("#pitch");
    if (panel.hidden || !note || !pitch || !/^pitch-\d+$/.test(note.id)) return;
    pause?.();
    find(".chosen")?.classList.remove("chosen");
    note.classList.add("chosen");
    const index = Number(note.id.slice(6));
    pitch.elements.note.value = index;
    find("#selection").textContent = "Note " + (index + 1) + " · Save a semitone change";
    pitch.querySelectorAll("button").forEach(button => button.disabled = false);
  });
  panel.addEventListener("submit", async event => {
    event.preventDefault();
    pause?.();
    const form = event.target;
    const data = new FormData(form, event.submitter);
    const buttons = panel.querySelectorAll("button:enabled");
    buttons.forEach(button => button.disabled = true);
    const error = find("#edit-error");
    error.textContent = "";
    try {
      const result = await fetch(form.action, {method:"POST",body:data});
      if (result.ok && result.redirected) {
        location.replace(result.url);
        return;
      }
      error.textContent = result.status === 422 && result.headers.get("content-type")?.startsWith("text/plain")
        ? await result.text() : "This edit could not be saved. Check the version and try again.";
    } catch {
      error.textContent = "Connection lost. Reload to check your versions before retrying.";
    } finally {
      buttons.forEach(button => button.disabled = false);
    }
  });
}
