const index = fetch("/openscore.json").then(response => response.json());
const normalize = text => text.normalize("NFD").replace(/\p{M}/gu,"").toLowerCase();
const label = text => text.replaceAll("_"," ").trim();

function describe(path) {
  const [composer, collection, title, filename] = path.split("/");
  return {
    id: Number(filename.match(/^lc(\d+)/)[1]),
    composer: label(composer),
    collection: label(collection),
    title: label(title),
    path
  };
}

export async function searchCatalog(input, results) {
  const {paths} = await index;
  const entries = paths.map(describe);
  function search() {
    const terms = normalize(input.value).trim().split(/\s+/);
    const matches = entries.filter(entry => {
      const text = normalize(label(entry.path));
      return terms.every(term => text.includes(term));
    });
    results.replaceChildren();
    let shown = 0;
    function more() {
      const end = Math.min(shown + 20, matches.length);
      for (; shown < end; shown++) {
        const entry = matches[shown];
        const link = document.createElement("a");
        link.href = "/discover/" + entry.id;
        link.textContent = entry.title;
        const byline = document.createElement("small");
        byline.textContent = [entry.composer,entry.collection].filter(Boolean).join(" · ");
        const row = document.createElement("li");
        row.append(link, byline);
        results.append(row);
      }
      if (shown < matches.length) {
        const button = document.createElement("button");
        button.textContent = "More results";
        button.onclick = () => { button.remove(); more(); };
        results.append(button);
      }
    }
    document.querySelector("#matches").textContent = matches.length + (matches.length === 1 ? " song" : " songs");
    more();
  }
  input.addEventListener("input", search);
  search();
}

export async function openPublic(id) {
  if (id === "demo") {
    const response = await fetch("/vendor/study.musicxml");
    if (!response.ok) throw new Error("Missing practice piece");
    return prepareScore("Four-bar study", "Practice", await response.text());
  }
  const {paths,revision} = await index;
  const entry = paths.map(describe).find(item => item.id === Number(id));
  if (!entry) throw new Error("Unknown catalog entry");
  const title = (entry.title + " — " + entry.composer).slice(0,200);
  const path = entry.path.split("/").map(encodeURIComponent).join("/");
  const url = "https://raw.githubusercontent.com/OpenScore/Lieder/" + revision + "/scores/" + path;
  const response = await fetch(url, {credentials:"omit",referrerPolicy:"no-referrer"});
  if (!response.ok) throw new Error("OpenScore download failed");
  const {unzipSync} = await import("/vendor/fflate.mjs");
  const archive = unzipSync(new Uint8Array(await response.arrayBuffer()), {
    filter: file => file.name === "score.xml" && file.originalSize <= 10485760
  });
  if (!archive["score.xml"]) throw new Error("Missing score.xml");
  const xml = new TextDecoder().decode(archive["score.xml"])
    .replace(/<!DOCTYPE score-partwise PUBLIC "[^"]*" "[^"]*"\s*>/, "");
  return prepareScore(title, "OpenScore", xml);
}

function prepareScore(title, tag, xml) {
  document.querySelector("h1").textContent = title;
  document.title = document.title.replace(/^OpenScore/, () => title);
  const form = document.querySelector("#save-public");
  const button = form.querySelector("button");
  button.disabled = false;
  form.enctype = "multipart/form-data";
  form.addEventListener("formdata", ({formData}) => {
    formData.set("title",title);
    formData.set("tags",tag);
    formData.set("score",new File([xml],title.replaceAll("/", "-").slice(0,70) + ".musicxml",{type:"application/xml"}));
  });
  form.onsubmit = () => { button.disabled = true; };
  window.addEventListener("pageshow", () => { button.disabled = false; });
  return new TextEncoder().encode(xml);
}
