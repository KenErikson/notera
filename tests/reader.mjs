// Run through smoke.sh against the disposable restored library.
import { testBatchUpload } from "./batch-upload.mjs";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright";
import assert from "node:assert/strict";

const browser = await chromium.launch({executablePath: process.env.CHROMIUM || undefined});
try {
  const page = await browser.newPage({baseURL: process.env.APP_URL});
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto("/login");
  const deployed = page.locator("#deployment time");
  assert.match(await deployed.innerText(), /^\d+ (second|minute|hour)s? ago$/);
  const stamp = await deployed.getAttribute("datetime");
  assert.ok(stamp && Number.isFinite(Date.parse(stamp)));
  await page.reload();
  assert.equal(await deployed.getAttribute("datetime"), stamp);
  await page.getByLabel("Email").fill("musician@example.com");
  await page.getByLabel("Password").fill(process.env.TEST_PASSWORD);
  await page.getByRole("button", {name:"Sign in"}).click();
  await page.getByRole("heading", {name:"My scores"}).waitFor();
  await page.evaluate(() => {
    const transfer = new DataTransfer();
    transfer.items.add(new File(["test"], "Sonata.pdf", {type:"application/pdf"}));
    const drag = (target, type) => target.dispatchEvent(new DragEvent(type, {
      bubbles:true, cancelable:true, dataTransfer:transfer
    }));
    const zone = document.querySelector("#drop-score");
    drag(document.body, "dragenter");
    drag(zone, "dragover");
    if (zone.hidden || !zone.classList.contains("drop-active")) throw Error("Missing upload highlight");
    document.querySelector("#upload form").addEventListener("submit", event => {
      event.preventDefault();
      window.droppedScore = new FormData(event.target).get("score").name;
    }, {once:true});
    drag(zone, "drop");
  });
  assert.equal(await page.evaluate(() => window.droppedScore), "Sonata.pdf");
  assert.equal(await page.inputValue("#new-title"), "Sonata");
  assert(await page.isHidden("#drop-score"));
  await page.click("#browse");
  await page.fill("#catalog-search", "Schubert");
  await page.waitForSelector("#results li");
  assert.match(await page.locator("#results li").first().innerText(), /Schubert/);
  await page.click("#close-catalog");

  // Use two printed pages in both browsers for the single-page scan fixture.
  const scan = await browser.newPage();
  await scan.setContent('<div style="break-after:page">One</div>Two');
  const pdf = await scan.pdf();
  await scan.close();
  const serveScan = route => route.fulfill({body:pdf, contentType:"application/pdf"});
  await page.route("**/scores/1/files/2/download", serveScan);
  await page.goto("/scores/1/pdf");
  await page.waitForSelector("canvas");
  const savedScan = page.waitForResponse(response => response.url().endsWith("/scores/1/files/2/position"));
  await page.keyboard.press("PageDown");
  assert.equal((await savedScan).status(), 204);
  assert.equal(await deployed.getAttribute("datetime"), stamp);
  await page.click("#larger");
  assert.equal(await page.innerText("#fit"), "110%");
  await page.click("#larger");
  assert.equal(await page.innerText("#fit"), "120%");
  await page.click("#smaller");
  assert.equal(await page.innerText("#fit"), "110%");
  await page.click("#library");
  assert.equal(await page.getAttribute(".recent a","href"), "/scores/1");

  await page.locator(".recent a").first().click();
  await page.waitForSelector("#paper canvas");
  assert.equal(await page.textContent("#pages"), "2 / 2");
  await page.goto("/scores/1/musicxml");
  const xmlFile = process.env.NOTERA_TEST_OMR === "1" ? "4/download" : "1/revisions/2";
  assert.equal(await page.getAttribute("body","data-source"), "/scores/1/files/" + xmlFile);
  await page.goto("/scores/1/arrangements/2");
  await page.waitForSelector("#paper .note");
  await page.goto("/scores/1");
  await page.waitForSelector("#paper .note");
  assert.equal(await page.getAttribute("body","data-source"), "/scores/1/files/1/revisions/2");
  assert.equal(await page.locator("#paper .note").count(),13);
  assert.equal(await page.locator("#paper .staff > path").first().evaluate(path => getComputedStyle(path).stroke), "rgb(0, 0, 0)");
  await page.evaluate(() => {
    window.beats = [];
    const tick = OscillatorNode.prototype.start;
    OscillatorNode.prototype.start = function (when) {
      if (this.frequency.value === 1200) window.beats.push([this.context, when]);
      return tick.call(this, when);
    };
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      if (this.buffer?.numberOfChannels === 2) {
        window.playedStereoSample = true;
        window.firstNote ??= [this.context, args[0]];
      }
      return start.apply(this, args);
    };
  });
  await page.click("#practice");
  await page.click("#click-track");
  await page.click("#practice");
  await page.click("#play");
  await page.waitForFunction(() => Number(document.querySelector("#seek").value) > .1);
  await page.waitForSelector(".note.playing");
  assert.ok(await page.evaluate(() => window.playedStereoSample), "Expected a stereo piano sample");
  await page.waitForFunction(() => window.beats.some(([context, when]) =>
    context === window.firstNote[0] && Math.abs(when - window.firstNote[1] - .5) < .01));
  await page.click("#play");
  await page.click("#practice");
  await page.click("#click-track");
  await page.click("#practice");
  await page.locator("#volume").fill("35");
  await page.click("#restart");
  await page.click("#practice");
  await page.click("#loop-start");
  await page.locator("#seek").evaluate(input => {
    input.value = 1;
    input.dispatchEvent(new Event("input"));
  });
  await page.click("#loop-end");
  assert.equal(Number(await page.inputValue("#seek")), 0);
  await page.click("#clear-loop");
  await page.click("#click-track");
  for (const [start, button, expected] of [
    [93, "faster", 95], [93, "slower", 90], [95, "faster", 100], [95, "slower", 90],
    [30, "slower", 30], [240, "faster", 240]
  ]) {
    await page.fill("#bpm", String(start));
    await page.click("#metronome-" + button);
    assert.equal(await page.inputValue("#bpm"), String(expected));
    assert.equal(await page.inputValue("#speed"), String(expected));
  }
  await page.click("#click-track");
  await page.click("#practice");
  await page.setViewportSize({width:375,height:720});
  await page.waitForFunction(() => document.querySelectorAll("#paper .system").length > 1);
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.click("#versions");
  await page.selectOption("select[name=parent]", "0");
  await page.click('button[value="select"]');
  await page.waitForSelector('body[data-source="/scores/1/files/1/download"] #paper .note');
  await page.click("#versions");
  assert.equal(await page.inputValue("#volume"), "35");
  await page.locator("#paper .notehead").first().click();
  await page.click('#pitch button[value="1"]');
  await page.waitForSelector('body[data-source="/scores/1/files/1/revisions/3"] #paper .note');
  await page.route("**/scores/1/files/1/revisions/3", route => route.fulfill({
    path: new URL("../fixtures/repeat.musicxml", import.meta.url).pathname,
    contentType: "application/xml"
  }));
  await page.reload();
  await page.waitForSelector("#transport:not([hidden])");
  assert.equal(await page.innerText("#speed-controls label"), "BPM");
  assert.equal(await page.inputValue("#speed"), "120");
  await page.fill("#speed", "90");
  await page.locator("#speed").blur();
  assert.equal(await page.inputValue("#speed"), "90");
  await page.click("#faster");
  assert.equal(await page.inputValue("#speed"), "95");
  await page.click("#slower");
  assert.equal(await page.inputValue("#speed"), "90");
  for (const [button, expected] of [["faster", "95"], ["slower", "90"]]) {
    await page.fill("#speed", "93");
    await page.click("#" + button);
    assert.equal(await page.inputValue("#speed"), expected);
    assert.equal(await page.inputValue("#bpm"), expected);
  }
  await page.locator("#pitch-1 .notehead").click();
  assert.equal(await page.locator("#paper .note.playing").getAttribute("id"), "pitch-1");
  // The second pass should light up the same printed notes as the first.
  for (const [seconds, index] of [[.2,0],[4.2,0],[5.2,1],[6.2,2],[8.2,3]]) {
    await page.locator("#seek").evaluate((input, time) => {
      input.value = time;
      input.dispatchEvent(new Event("input"));
    }, seconds);
    assert.equal(await page.locator("#paper .note.playing").getAttribute("id"), "pitch-" + index);
  }
  await page.unroute("**/scores/1/files/1/revisions/3");
  // An opening two-bar rest should lead directly into bar 3.
  await page.route("**/scores/1/files/1/revisions/3", route => route.fulfill({
    contentType:"application/xml",
    body:`<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Flute</part-name></score-part></part-list>
      <part id="P1">
        <measure number="1"><attributes><divisions>1</divisions>
          <time><beats>4</beats><beat-type>4</beat-type></time>
          <clef><sign>G</sign><line>2</line></clef>
          <measure-style><multiple-rest>2</multiple-rest></measure-style>
        </attributes><note><rest measure="yes"/><duration>4</duration></note></measure>
        <measure number="2"><note><rest measure="yes"/><duration>4</duration></note></measure>
        <measure number="3"><note><pitch><step>C</step><octave>5</octave></pitch>
          <duration>4</duration><type>whole</type></note></measure>
      </part></score-partwise>`
  }));
  await page.reload();
  await page.waitForSelector("#paper .multiRest");
  assert.equal(await page.locator("#paper .measure").first().locator(".clef use").count(), 1);
  await page.waitForSelector("#paper .note");
  await page.unroute("**/scores/1/files/1/revisions/3");
  // Repeated printed signatures disappear mid-line, but a change remains.
  await page.setViewportSize({width:1280, height:800});
  await page.route("**/scores/1/files/1/revisions/3", route => route.fulfill({
    contentType:"application/xml",
    body:`<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Flute</part-name></score-part></part-list>
      <part id="P1">${[-1,-1,-1,1].map((fifths,index) => `
        <measure number="${index+1}"><attributes>
          ${index ? "" : "<divisions>1</divisions>"}
          <key><fifths>${fifths}</fifths></key>
          ${index ? "" : "<time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef>"}
        </attributes><note><pitch><step>C</step><octave>5</octave></pitch>
          <duration>4</duration><type>whole</type></note></measure>`).join("")}
      </part></score-partwise>`
  }));
  await page.reload();
  await page.waitForSelector("#paper .note");
  const measures = page.locator("#paper .measure");
  assert.deepEqual(await measures.evaluateAll(nodes => nodes.map(m => !!m.querySelector(".keySig use"))),
    [true, false, false, true]);
  await page.unroute("**/scores/1/files/1/revisions/3");
  // Preserve the supplied line break at both tablet sizes.
  const rehearsal = await readFile(new URL("../fixtures/rehearsal.musicxml", import.meta.url), "utf8");
  await page.route("**/scores/1/files/1/revisions/3", route => route.fulfill({
    contentType:"application/xml",
    body:rehearsal.replace('<measure number="3">', '$&<print new-system="yes"/>')
  }));
  await page.setViewportSize({width:768,height:1024});
  await page.reload();
  await page.waitForSelector("#paper .note");
  const lines = () => page.locator("#paper .system").evaluateAll(systems =>
    systems.map(system => system.querySelectorAll(".measure").length));
  assert.deepEqual(await lines(), [2,2]);
  const portrait = await page.locator("#paper > svg").elementHandle();
  await page.setViewportSize({width:1024,height:768});
  await page.waitForFunction(svg => !svg.isConnected, portrait);
  assert.deepEqual(await lines(), [2,2]);
  await page.unroute("**/scores/1/files/1/revisions/3");
  await testBatchUpload(page);
  await page.goto("/");
  await page.click("#upload-toggle");
  await page.setInputFiles("#new-score", new URL("../fixtures/large.musicxml", import.meta.url).pathname);
  await page.fill("#new-title", "Resume study");
  await page.click("#upload button");
  await page.locator(".recent a", {hasText:"Resume study"}).click();
  await page.waitForSelector("#paper .note");
  await page.click("#play");
  await page.waitForFunction(() => Number(document.querySelector("#seek").value) > .1);
  const started = Number(await page.inputValue("#seek"));
  for (const [action, number] of [
    [() => page.keyboard.press("PageDown"), 2],
    [() => page.click("#prev"), 1],
    [async () => {
      await page.hover("#stage");
      const distance = await page.locator("#stage").evaluate(el =>
        el.querySelector("#paper + .sheet").offsetTop - el.querySelector("#paper").offsetTop);
      await page.mouse.wheel(0, distance);
    }, 2],
    [() => page.locator("#stage").evaluate(el => {
      const touch = clientX => new Touch({identifier:1, target:el, clientX, clientY:240});
      el.dispatchEvent(new TouchEvent("touchstart", {touches:[touch(300)]}));
      el.dispatchEvent(new TouchEvent("touchend", {changedTouches:[touch(100)]}));
    }), 3],
    [() => page.locator("#stage").evaluate(el => {
      el.scrollTop = el.querySelector("#paper").previousElementSibling.offsetTop;
    }), 2]
  ]) {
    const saved = page.waitForResponse(response => response.url().endsWith("/position"));
    await action();
    assert.equal((await saved).status(), 204);
    await page.waitForTimeout(150);
    assert.equal(await page.innerText("#play"), "Pause");
    assert.equal(parseInt(await page.innerText("#pages")), number);
  }
  assert(Number(await page.inputValue("#seek")) > started);
  assert(await page.locator("#stage .sheet > svg").count() <= 3);
  await page.click("#play");
  const anchor = await page.locator("#paper .note").first().getAttribute("id");

  const tablet = await browser.newPage({
    baseURL:process.env.APP_URL, viewport:{width:768,height:1024}, hasTouch:true
  });
  tablet.setDefaultTimeout(10000);
  await tablet.goto("/login");
  await tablet.getByLabel("Email").fill("musician@example.com");
  await tablet.getByLabel("Password").fill(process.env.TEST_PASSWORD);
  await tablet.getByRole("button", {name:"Sign in"}).click();
  await tablet.locator(".recent a", {hasText:"Resume study"}).click();
  await tablet.waitForSelector("#paper #" + anchor);
  async function checkStand() {
    await tablet.waitForSelector("body.stand #stand");
    assert(await tablet.isHidden("header"));
    assert(await tablet.isHidden("#transport"));
    assert(await tablet.isHidden("#recognition"));
    const bounds = await tablet.locator("#stage").boundingBox();
    assert(bounds.y <= 64 && bounds.height >= tablet.viewportSize().height - 64);
    for (const id of ["prev", "next", "larger", "smaller", "stand"]) {
      const button = await tablet.locator("#" + id).boundingBox();
      assert(button.width >= 44 && button.height >= 44);
    }
    const paper = await tablet.locator("#paper").boundingBox();
    assert(paper.width <= bounds.width && paper.height <= bounds.height + 1);
  }
  await checkStand();
  assert(await tablet.isVisible("#play"));
  const staffHeight = () => tablet.locator("#paper .staff").first().evaluate(staff => {
    const lines = staff.querySelectorAll(":scope > path");
    return Math.abs(lines[4].getBoundingClientRect().y - lines[0].getBoundingClientRect().y);
  });
  await tablet.setViewportSize({width:1024,height:768});
  await tablet.waitForTimeout(350);
  await tablet.waitForSelector("#paper #" + anchor);
  await checkStand();
  const standHeight = await staffHeight();
  await tablet.tap("#stand");
  await tablet.waitForSelector("header");
  await tablet.waitForTimeout(350);
  const normalHeight = await staffHeight();
  console.log("Landscape staff height in CSS pixels", {standHeight, normalHeight});
  assert(standHeight > normalHeight);
  assert(await tablet.isVisible("#transport #play"));
  await tablet.tap("#stand");
  await tablet.setViewportSize({width:768,height:1024});
  await tablet.waitForTimeout(350);
  await tablet.waitForSelector("#paper #" + anchor);
  const turned = tablet.waitForResponse(response => response.url().endsWith("/position"));
  await tablet.tap("#next");
  assert.equal((await turned).status(), 204);
  await tablet.setViewportSize({width:1024,height:768});
  await tablet.route("**/scores/1/files/2/download", serveScan);
  await tablet.goto("/scores/1/files/2");
  await tablet.waitForSelector("#paper canvas");
  assert.equal(await tablet.textContent("#pages"), "2 / 2");
  await checkStand();
  assert(await tablet.isHidden("#play"));
  await tablet.setViewportSize({width:768,height:1024});
  await tablet.waitForTimeout(350);
  await checkStand();
  assert.equal(await tablet.textContent("#pages"), "2 / 2");
  await tablet.close();
  assert.deepEqual(errors,[]);
  console.log("Verified catalog search, PDF zoom, recent attachment, music display, playback, looping, phone layout, branching and cross-device PDF and MusicXML resume.");
} finally {
  await browser.close();
}
