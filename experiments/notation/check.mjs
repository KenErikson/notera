import { chromium } from 'playwright'
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'

const browser = await chromium.launch({executablePath: process.env.CHROMIUM})
try {
  const page = await browser.newPage()
  page.on('pageerror', console.error)
  for (const name of ['rehearsal','large']) {
    await page.goto('http://127.0.0.1:8080/experiments/notation/?' + name)
    const source = await readFile('../../fixtures/' + name + '.musicxml', 'utf8')
    const status = page.locator('output')
    const check = async operation => {
      await page.waitForFunction(op => document.querySelector('output').textContent.startsWith(op), operation)
      console.log(name, await status.innerText())
    }
    await check('initial')
    assert.equal(await page.evaluate(() => window.exportXml()), source)
    const note = page.locator('#n0 .notehead')
    const before = (await note.boundingBox()).y
    await note.click()
    await check('edit')
    assert.ok((await note.boundingBox()).y < before)
    await page.setViewportSize({width: name === 'large' ? 1000 : 920, height: 720})
    await check('resize')
    await page.locator('#n0.selected').waitFor()
    await page.reload()
    await check('reload')
    await page.locator('#n0.selected').waitFor()
    const result = await page.evaluate(() => window.exportXml())
    assert.equal(result, source.replace('<step>C', '<step>D'))
    await writeFile('target/' + name + '.musicxml', result)
  }
} finally {
  await browser.close()
}
