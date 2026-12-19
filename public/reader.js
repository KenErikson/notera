import { manualTempo, usePdfTempo } from "./practice.js?v=11";
// Load playback with the page so hard reloads include it even on slow score downloads.
import { player, readMidi, scoreTempo } from "./player.js?v=13";
const find = selector => document.querySelector(selector);
const stage = find("#stage");
let paper = find("#paper");
const status = find("#status");
const { source, format } = document.body.dataset;
let page = 1;
let count = 0;
let zoom = 100;
let draw, pause, reflow;
const pageKey = "notera-page:" + (source || location.pathname);
const position = find("#position");
let pageForNote, readingAnchor;
function savedPage() {
  if (position) {
    const {page, note} = position.dataset;
    const anchored = note && pageForNote?.("pitch-" + note);
    if (anchored > 0 && anchored <= count) {
      readingAnchor = "pitch-" + note;
      return anchored;
    }
    return Math.min(Number(page), count);
  }
  try {
    const saved = Number(sessionStorage.getItem(pageKey));
    if (Number.isInteger(saved) && saved > 0 && saved <= count) return saved;
  } catch { /* Storage is optional. */ }
  return 1;
}
// Serialize turns so an earlier request cannot overwrite a later one.
let saving = Promise.resolve();
function remember(number) {
  if (!position) {
    try { sessionStorage.setItem(pageKey, number); } catch { /* Storage is optional. */ }
    return;
  }
  const body = new URLSearchParams(new FormData(position));
  body.set("page", number);
  const note = paper.querySelector(".note[id^='pitch-']")?.id;
  if (note) body.set("note", note.slice(6));
  saving = saving.then(async () => {
    const response = await fetch(position.action, {
      method:"POST", body, keepalive:true, redirect:"error"
    });
    if (!response.ok) throw Error("Position not saved");
  }).catch(() => message("Couldn’t save your place. Check your connection or sign in again."));
}

let generation = 0;

function message(text) {
  status.hidden = !text;
  status.textContent = text;
}

const stand = find("#stand");
function setStand(enabled) {
  document.body.classList.toggle("stand", enabled);
  stand.textContent = enabled ? "Controls" : "Stand view";
  stand.setAttribute("aria-pressed", String(enabled));
  const play = find("#play");
  if (enabled) {
    if (find("#editor")?.hidden === false) find("#versions").click();
    stand.before(play);
  }
  else find("#transport").prepend(play);
}
if (stand) {
  stand.onclick = () => setStand(!document.body.classList.contains("stand"));
  if (matchMedia("(pointer: coarse) and (min-width: 640px) and (min-height: 600px)").matches) {
    setStand(true);
  }
}

function fittedWidth(width, height) {
  const padding = parseFloat(getComputedStyle(stage).padding) * 2;
  const scale = Math.min((stage.clientWidth - padding) / width, (stage.clientHeight - padding) / height);
  return Math.max(1, width * scale * zoom / 100);
}

// Keep the full scroll range, but only render the selected sheet and its
// neighbours. Measured heights survive eviction, including at high zoom.
let sheets = [];
const mounted = new Map();
let padding = 0;
let browsing = false;

function topOf(number) {
  return sheets[number - 1].offsetTop - padding;
}

function discard(number) {
  const job = mounted.get(number);
  job.cancelled = true;
  job.task?.cancel();
  mounted.delete(number);
  sheets[number - 1].replaceChildren();
}

function mount(number) {
  if (mounted.has(number)) return mounted.get(number).ready;
  const slot = sheets[number - 1];
  const job = {};
  mounted.set(number, job);
  job.ready = (async () => {
    try {
      const result = await draw(number, job);
      if (job.cancelled) return;
      const before = topOf(page);
      slot.style.width = result.width + "px";
      slot.style.height = "";
      slot.replaceChildren(result.node);
      slot.style.height = slot.offsetHeight + "px";
      if (number < page) stage.scrollTop += topOf(page) - before;
      return true;
    } catch (error) {
      if (job.cancelled) return;
      mounted.delete(number);
      if (page === number) {
        console.error(error);
        message("This page could not be displayed. Try opening the original.");
      }
    }
  })();
  return job.ready;
}

async function show(number, jump = true, save = true) {
  if (!sheets[number - 1]) return;
  const request = ++generation;
  paper.removeAttribute("id");
  page = number;
  paper = sheets[page - 1];
  paper.id = "paper";
  find("#prev").disabled = page === 1;
  find("#next").disabled = page === count;
  find("#pages").textContent = page + " / " + count;
  for (const n of mounted.keys()) {
    if (Math.abs(n - page) > 1) discard(n);
  }
  if (jump) stage.scrollTo(0, topOf(page));
  if (!await mount(page) || request !== generation) return;
  if (save || !readingAnchor) readingAnchor = paper.querySelector(".note")?.id;
  if (save) remember(page);
  requestAnimationFrame(() => {
    if (request !== generation) return;
    if (page < count) mount(page + 1);
    if (page > 1) mount(page - 1);
  });
}

async function rebuild(number, fraction = 0) {
  for (const n of mounted.keys()) discard(n);
  padding = parseFloat(getComputedStyle(stage).padding);
  const height = Math.max(1, stage.clientHeight - 2 * padding);
  sheets = Array.from({length:count}, (_, index) => {
    const slot = document.createElement("div");
    slot.className = "sheet";
    slot.setAttribute("aria-label", "Page " + (index + 1));
    slot.style.height = height + "px";
    slot.style.minHeight = (index === count - 1 ? height : stage.clientHeight / 2) + "px";
    return slot;
  });
  stage.replaceChildren(...sheets);
  stage.scrollTop = topOf(number);
  const target = sheets[number - 1];
  await show(number, false, false);
  if (fraction && paper === target) {
    stage.scrollTop += Math.min(fraction * target.offsetHeight,
      Math.max(0, target.offsetHeight - stage.clientHeight / 2));
  }
}

stage.addEventListener("scroll", () => {
  if (!sheets.length) return;
  // The page crossing the middle of the viewport becomes the resume point.
  const middle = stage.scrollTop + stage.clientHeight / 2;
  let low = 1, high = count;
  while (low < high) {
    const mid = Math.ceil((low + high) / 2);
    if (topOf(mid) <= middle) low = mid;
    else high = mid - 1;
  }
  if (low !== page) show(low, false);
}, {passive:true});

async function pdf(bytes) {
  const pdfjs = await import("/vendor/pdf.mjs");
  pdfjs.GlobalWorkerOptions.workerSrc = "/vendor/pdf.worker.mjs";
  const documentPDF = await pdfjs.getDocument({
    data: bytes, cMapUrl: "/vendor/cmaps/", cMapPacked: true,
    standardFontDataUrl: "/vendor/standard_fonts/", wasmUrl: "/vendor/wasm/"
  }).promise;
  count = documentPDF.numPages;
  draw = async (number, job) => {
    const sheet = await documentPDF.getPage(number);
    if (job.cancelled) return;
    const { width, height } = sheet.getViewport({ scale: 1 });
    const displayWidth = fittedWidth(width, height);
    const ratio = Math.min(3, window.devicePixelRatio || 1);
    const scale = Math.min(displayWidth * ratio / width, Math.sqrt(14000000 / (width * height)));
    const viewport = sheet.getViewport({ scale });
    const canvas = document.createElement("canvas");
    canvas.width = Math.ceil(viewport.width);
    canvas.height = Math.ceil(viewport.height);
    job.task = sheet.render({ canvas, viewport });
    await job.task.promise;
    return {node:canvas, width:displayWidth};
  };
}

async function parseScore(bytes) {
  const [{default:init}, {VerovioToolkit}, {default:purify}] = await Promise.all([
    import("/vendor/verovio-module.mjs"), import("/vendor/verovio.mjs"),
    import("/vendor/purify.mjs"), import("/vendor/midi.js")
  ]);
  const xml = new DOMParser().parseFromString(new TextDecoder().decode(bytes), "application/xml");
  if (xml.querySelector("parsererror")) throw new Error("Invalid MusicXML");
  xml.querySelectorAll("image,link").forEach(node => node.remove());
  xml.querySelectorAll("note").forEach((note,index) => note.setAttribute("id", "pitch-" + index));
  const toolkit = new VerovioToolkit(await init());
  return {toolkit, xml, purify};
}

function simplifyNotation(xml) {
  // Verovio uses the abbreviation on subsequent systems.
  if (xml.querySelectorAll("score-part").length === 1) {
    xml.querySelectorAll("score-part > part-abbreviation").forEach(node => node.remove());
  }
  for (const part of xml.querySelectorAll("score-partwise > part")) {
    // Scans often restate the key at printed line breaks. Verovio adds
    // the current signature itself at each reflowed system start.
    let previousKey;
    for (const key of part.querySelectorAll("attributes > key")) {
      const fifths = key.querySelector("fifths");
      if (key.attributes.length || key.children.length !== 1 || !fifths || fifths.attributes.length) {
        previousKey = undefined;
        continue;
      }
      const signature = fifths.textContent.trim();
      if (signature === previousKey) key.remove();
      previousKey = signature;
    }
    const current = new Map();
    for (const clef of part.querySelectorAll("attributes > clef")) {
      const staff = clef.getAttribute("number") || "1";
      const value = name => clef.querySelector(name)?.textContent.trim();
      const sign = value("sign");
      const line = value("line");
      const key = [sign, line, value("clef-octave-change") || "0"].join("/");
      if (sign === "G" && line === "2" && current.get(staff) === key) clef.remove();
      else current.set(staff, key);
    }
  }
}

// Retain printed lines but paginate them for the current stand. Some files
// encode only page breaks, which would squeeze a whole page onto one staff.
function hasPrintedLines(xml) {
  const part = xml.querySelector("score-partwise > part");
  if (!part) return false;
  let bars = 0, breaks = 0;
  for (const measure of part.children) {
    if (measure.localName !== "measure") continue;
    if (bars && measure.querySelector('print[new-system="yes"], print[new-page="yes"]')) {
      breaks++;
      bars = 0;
    }
    if (++bars > 12) return false;
  }
  return breaks > 0;
}

async function music(bytes) {
  const {toolkit, xml, purify} = await parseScore(bytes);
  simplifyNotation(xml);
  const printedLines = hasPrintedLines(xml);
  // Narrow staves give a phone more systems per page without shrinking the notes.
  const layout = () => {
    const ensemble = xml.querySelectorAll("score-part").length > 1 || Number(xml.querySelector("staves")?.textContent) > 1;
    const padding = parseFloat(getComputedStyle(stage).padding) * 2;
    const width = Math.max(1, stage.clientWidth - padding);
    const height = stage.clientHeight - padding;
    // Use fewer measures per line at the stand so the staff reads from farther away.
    const density = document.body.classList.contains("stand") ? 1.65 : 2.1;
    const keepLines = printedLines && stage.clientWidth >= 640;
    const minWidth = keepLines ? 1680 : ensemble ? 1260 : 840;
    const pageWidth = Math.round(Math.max(minWidth, Math.min(2100, width * density)));
    const ratio = Math.min(1.6, Math.max(.62, height / width));
    return {pageWidth, pageHeight:Math.max(900, Math.round(pageWidth * ratio)), breaks:keepLines ? "line" : "auto"};
  };
  let dimensions = layout();
  toolkit.setOptions({svgViewBox:true, ...dimensions, adjustPageHeight:true});
  if (!toolkit.loadData(new XMLSerializer().serializeToString(xml))) throw new Error("Unsupported score");
  count = toolkit.getPageCount();
  function relayout(size) {
    toolkit.setOptions(size);
    toolkit.redoLayout();
    count = toolkit.getPageCount();
  }
  pageForNote = id => toolkit.getPageWithElement(id);
  reflow = () => {
    const next = layout();
    if (next.pageWidth === dimensions.pageWidth && next.pageHeight === dimensions.pageHeight && next.breaks === dimensions.breaks) return;
    // Retain the same note through successive layouts, even if it moves mid-page.
    readingAnchor = paper.querySelector(".note.playing")?.id || readingAnchor;
    dimensions = next;
    relayout(next);
    page = (readingAnchor && pageForNote(readingAnchor)) || Math.min(page, count);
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
    // Verovio can echo the opening G clef (E050) as a small change
    // clef (E07A) at the end of a multi-bar rest.
    for (const rest of svg.querySelectorAll(".layer > .clef + .multiRest")) {
      const echo = rest.previousElementSibling;
      const staff = rest.closest(".staff");
      if (staff?.querySelector(':scope > .clef use[*|href^="#E050-"]') &&
          echo.querySelector('use[*|href^="#E07A-"]')) echo.remove();
    }
    return svg;
  }
  draw = number => {
    const svg = sheet(number);
    const {width,height} = svg.viewBox.baseVal;
    return {node:svg, width:fittedWidth(width,height)};
  };
  find("#print").disabled = false;
  find("#print").onclick = () => {
    pause?.();
    const pages = document.createElement("div");
    pages.id = "print-pages";
    try {
      relayout({pageWidth:2100, pageHeight:2970, breaks:printedLines ? "line" : "auto"});
      for (let i=1; i<=count; i++) pages.append(sheet(i));
      document.body.append(pages);
      window.print();
    } finally {
      pages.remove();
      relayout(dimensions);
      rebuild(page);
    }
  };
  try {
    pause = player(toolkit, number => {
      browsing = false;
      if (page !== number) show(number);
    }, () => !browsing);
  } catch (error) {
    console.error(error);
    message("Playback is unavailable for this score.");
  }
}

function turn(offset) {
  if (!sheets[page + offset - 1]) return;
  browsing = true;
  show(page + offset);
}
stage.addEventListener("wheel", () => { browsing = true; }, {passive:true});
stage.addEventListener("touchmove", () => { browsing = true; }, {passive:true});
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
  zoom = Math.min(500, Math.max(50, value));
  find("#fit").textContent = zoom === 100 ? "Fit" : zoom + "%";
  if (sheets.length) rebuild(page, Math.max(0, stage.scrollTop - topOf(page)) / paper.offsetHeight);
}
find("#larger").onclick = () => magnify(zoom + 10);
find("#smaller").onclick = () => magnify(zoom - 10);
find("#fit").onclick = () => magnify(100);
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
    if (!sheets.length) return;
    reflow?.();
    rebuild(page);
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
  await rebuild(savedPage());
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
  stage.addEventListener("click", event => {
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

const recognition = find("#recognition");
if (recognition) {
  const file = new URL(source, location.href);
  const params = new URLSearchParams(location.search);
  const statusUrl = new URL("recognition", file);
  if (params.has("run")) statusUrl.searchParams.set("run", params.get("run"));
  if (params.has("recognizing")) recognition.hidden = false;
  recognition.querySelector("button").onclick = () => recognition.hidden = true;
  const label = recognition.querySelector("span");
  const bar = recognition.querySelector("progress");
  async function checkRecognition() {
    try {
      const response = await fetch(statusUrl);
      if (!response.ok) throw Error();
      const state = await response.text();
      if (state === "pending") {
        setTimeout(checkRecognition, 1500);
        return;
      }
      if (/^\d+$/.test(state)) {
        const link = recognition.querySelector("a");
        link.href = new URL("../" + state, file);
        link.onclick = () => {
          const bpm = manualTempo();
          if (bpm) link.search = "?bpm=" + bpm;
        };
        link.hidden = false;
        label.textContent = "MusicXML ready";
        bar.hidden = true;
        const xmlResponse = await fetch(new URL("../" + state + "/revisions/0", file));
        if (!xmlResponse.ok || xmlResponse.redirected) throw Error();
        const {toolkit, xml} = await parseScore(new Uint8Array(await xmlResponse.arrayBuffer()));
        try {
          if (!toolkit.loadData(new XMLSerializer().serializeToString(xml))) throw Error();
          usePdfTempo(scoreTempo(readMidi(toolkit), 0));
        } finally {
          toolkit.destroy();
        }
      } else if (state === "unavailable") {
        label.textContent = "Couldn’t convert this PDF to MusicXML.";
      } else {
        throw Error();
      }
    } catch {
      label.textContent = bar.hidden ? "Couldn’t read tempo." : "Couldn’t check MusicXML status.";
    }
    bar.hidden = true;
  }
  checkRecognition();
}
