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
      <link rel="stylesheet" href="/reader.css"><body data-format="PDF" data-source="/score">
      <label><input id="bpm"></label><span id="pages"></span><span id="status"></span>
      <div id="stage" style="width:95vw;height:85vh;flex:none"><div id="paper"></div></div>
      <script>
        for (const id of "practice click-track tap prev next larger smaller fit full".split(" "))
          document.body.appendChild(document.createElement("button")).id = id;
      </script>
      <script type="module" src="/reader.js"></script>`});
  });
  await page.goto("http://reader.test/");
  await page.waitForSelector("#paper canvas");
  // Let the initial resize observer settle.
  await page.waitForTimeout(250);
  const width = () => page.locator("#paper canvas").evaluate(canvas => canvas.width);
  const portrait = await width();
  await page.waitForSelector("#paper + .sheet canvas");
  await page.evaluate(() => { window.ahead = document.querySelector("#paper + .sheet canvas"); });
  await page.locator("#stage").evaluate(el => el.scrollTop = el.clientHeight * .35);
  await page.waitForFunction(() => ahead.getBoundingClientRect().top < document.querySelector("#stage").getBoundingClientRect().bottom);
  assert.equal(await page.textContent("#pages"), "1 / 2");
  await page.locator("#stage").evaluate(el => el.scrollTop = el.scrollHeight);
  await page.waitForFunction(() => ahead === document.querySelector("#paper canvas"));
  assert.equal(await page.textContent("#pages"), "2 / 2");
  await page.keyboard.press("PageUp");
  await page.waitForFunction(() => ahead !== document.querySelector("#paper canvas"));
  await page.setViewportSize({width:1024,height:768});
  await page.waitForFunction(w => document.querySelector("#paper canvas")?.width < w, portrait);
  const landscape = await width();
  await page.evaluate(() => document.querySelector("#larger").click());
  await page.waitForFunction(w => document.querySelector("#paper canvas")?.width > w, landscape);
  const enlarged = await width();
  await page.evaluate(() => { window.previous = document.querySelector("#paper canvas"); });
  await page.keyboard.press("PageDown");
  await page.waitForFunction(() => document.querySelector("#paper canvas") && previous !== document.querySelector("#paper canvas"));
  assert.equal(await width(), enlarged);
  assert.equal(await page.textContent("#status"), "");
} finally {
  await browser.close();
}
