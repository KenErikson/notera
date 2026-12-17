import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

export async function testBatchUpload(page) {
  const pdf = await readFile(new URL("../fixtures/rehearsal.pdf", import.meta.url));
  async function drop(target, names) {
    const transfer = await page.evaluateHandle(({bytes, names}) => {
      const data = new DataTransfer();
      for (const name of names) data.items.add(new File([bytes], name, {type:"application/pdf"}));
      return data;
    }, {bytes:new Uint8Array(pdf), names});
    await page.dispatchEvent("body", "dragenter", {dataTransfer:transfer});
    await target.dispatchEvent("dragover", {dataTransfer:transfer});
    await target.dispatchEvent("drop", {dataTransfer:transfer});
    await transfer.dispose();
  }

  await page.goto("/");
  if (process.env.NOTERA_TEST_OMR === "1") {
    await drop(page.locator("#drop-score"), ["Solo.pdf"]);
    await page.locator("#recognition progress").waitFor();
    await page.locator("#paper canvas").waitFor();
    await page.waitForFunction(() => document.querySelector("#bpm").value === "84");
    await page.locator("#recognition a").click();
    await page.locator("#paper .note").first().waitFor();
    assert.equal(await page.inputValue("#speed"), "84");
    assert.equal(await page.inputValue("#bpm"), "84");
    await page.goto("/");
  }
  await drop(page.locator("#drop-score"), ["Prelude.pdf", "Waltz.pdf"]);
  await page.getByRole("heading", {name:"Prelude", exact:true}).waitFor();
  await page.getByRole("heading", {name:"Waltz", exact:true}).waitFor();
  const piece = page.locator("article").filter({has:page.getByRole("heading", {name:"Prelude", exact:true})});
  await piece.locator("summary").click();
  await drop(piece.locator('form[enctype="multipart/form-data"]'), ["Part A.pdf", "skip.txt", "Part B.pdf"]);
  await page.locator("#batch-upload a").waitFor();
  assert.equal(await page.innerText("#batch-progress"), "Uploaded 2 of 3 files.");
  assert.match(await page.innerText("#batch-errors"), /skip\.txt/);
  await page.locator("#batch-upload a").click();
  await piece.locator("summary").click();
  assert.deepEqual((await piece.locator('a[download]').filter({hasText:/\.pdf$/}).allTextContents()).sort(),
    ["Part A.pdf", "Part B.pdf", "Prelude.pdf"]);
}
