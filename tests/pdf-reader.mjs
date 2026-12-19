import { chromium } from "playwright";
import assert from "node:assert/strict";

const browser = await chromium.launch({executablePath:process.env.CHROMIUM || undefined});
try {
  const page = await browser.newPage({viewport:{width:768,height:1024}});
  page.setDefaultTimeout(4000);
  page.on("pageerror", error => { throw error; });
  await page.setContent('<div style="break-after:page">One</div>Two');
  const pdf = await page.pdf();
  await page.route("http://reader.test/**", route => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/score") return route.fulfill({body:pdf, contentType:"application/pdf"});
    if (path !== "/") return route.fulfill({path:"public" + path});
    return route.fulfill({contentType:"text/html", body:`
      <body data-format="PDF" data-source="/score">
      <label><input id="bpm"></label><span id="pages"></span><span id="status"></span>
      <div id="stage" style="width:95vw;height:85vh"><div id="paper"></div></div>
      <script>
        for (const id of "practice click-track tap prev next larger smaller fit full".split(" "))
          document.body.appendChild(document.createElement("button")).id = id;
        const canvases = [];
        const create = document.createElement.bind(document);
        document.createElement = (...args) => {
          const element = create(...args);
          if (args[0] === "canvas") canvases.push(element);
          return element;
        };
      </script>
      <script type="module" src="/reader.js"></script>`});
  });
  await page.goto("http://reader.test/");
  await page.waitForSelector("#paper canvas");
  // Let the initial resize observer settle.
  await page.waitForTimeout(250);
  const width = () => page.locator("#paper canvas").evaluate(canvas => canvas.width);
  const portrait = await width();
  await page.waitForFunction(() => {
    const current = document.querySelector("#paper canvas");
    window.ahead = canvases.slice(canvases.indexOf(current)+1).find(c => c.width === current.width);
    return !!ahead;
  });
  await page.keyboard.press("PageDown");
  await page.waitForFunction(() => ahead === document.querySelector("#paper canvas"));
  assert.equal(await page.textContent("#pages"), "2 / 2");
  await page.keyboard.press("PageUp");
  await page.waitForFunction(() => !ahead.isConnected);
  await page.setViewportSize({width:1024,height:768});
  await page.waitForFunction(w => document.querySelector("#paper canvas").width < w, portrait);
  const landscape = await width();
  await page.evaluate(() => document.querySelector("#larger").click());
  await page.waitForFunction(w => document.querySelector("#paper canvas").width > w, landscape);
  const enlarged = await width();
  await page.evaluate(() => { window.previous = document.querySelector("#paper canvas"); });
  await page.keyboard.press("PageDown");
  await page.waitForFunction(() => !previous.isConnected);
  assert.equal(await width(), enlarged);
  assert.equal(await page.textContent("#status"), "");
} finally {
  await browser.close();
}
