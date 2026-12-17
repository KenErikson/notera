// Run through smoke.sh against the disposable restored library.
import { chromium } from "playwright";
import assert from "node:assert/strict";

const browser = await chromium.launch({executablePath: process.env.CHROMIUM || undefined});
try {
  const page = await browser.newPage({baseURL: process.env.APP_URL});
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto("/login");
  await page.getByLabel("Email").fill("musician@example.com");
  await page.getByLabel("Password").fill(process.env.TEST_PASSWORD);
  await page.getByRole("button", {name:"Sign in"}).click();
  await page.getByRole("heading", {name:"My scores"}).waitFor();
  await page.click("#browse");
  await page.fill("#catalog-search", "Schubert");
  await page.waitForSelector("#results li");
  assert.match(await page.locator("#results li").first().innerText(), /Schubert/);
  await page.click("#close-catalog");

  await page.goto("/scores/2/read");
  await page.waitForSelector("canvas");
  await page.click("#larger");
  assert.equal(await page.innerText("#fit"), "125%");
  await page.click("#library");
  assert.equal(await page.getAttribute(".recent a","href"), "/scores/2/read");

  await page.goto("/scores/1/read");
  await page.waitForSelector("#paper .note");
  assert.equal(await page.getAttribute("body","data-source"), "/scores/1/revisions/2");
  assert.equal(await page.locator("#paper .note").count(),13);
  assert.equal(await page.locator("#paper .staff > path").first().evaluate(path => getComputedStyle(path).stroke), "rgb(0, 0, 0)");
  await page.click("#play");
  await page.waitForFunction(() => Number(document.querySelector("#seek").value) > .1);
  await page.waitForSelector(".note.playing");
  await page.click("#play");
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
  await page.click("#practice");
  await page.setViewportSize({width:375,height:720});
  await page.waitForFunction(() => document.querySelectorAll("#paper .system").length > 1);
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.click("#versions");
  await page.selectOption("select[name=parent]", "0");
  await page.click('button[value="select"]');
  await page.waitForSelector('body[data-source="/scores/1"] #paper .note');
  await page.click("#versions");
  await page.locator("#paper .notehead").first().click();
  await page.click('#pitch button[value="1"]');
  await page.waitForSelector('body[data-source="/scores/1/revisions/3"] #paper .note');
  assert.deepEqual(errors,[]);
  console.log("Verified catalog search, PDF zoom, recent attachment, music display, playback, looping, phone layout and branching.");
} finally {
  await browser.close();
}
