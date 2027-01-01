#!/usr/bin/env node
// look <file or address> [steps]: opens a web page without a window and says what is there.
// `steps` is JavaScript with Playwright's `page`, e.g. 'await page.click("text=Start")'.
// Exits 1 when the page has an error or a step fails, so that it can also prove a result.
const { chromium } = require("playwright-core");
const fs = require("fs"), path = require("path"), { pathToFileURL } = require("url");

const [target, steps] = process.argv.slice(2);
if (!target) { console.log("usage: look <file or address> ['steps in JavaScript, with page']"); process.exit(2); }
const address = /^\w+:\/\//.test(target) ? target : pathToFileURL(path.resolve(target)).href;
const problems = [];
const problem = (text) => problems.push(String(text).split("\n")[0].slice(0, 300));
setTimeout(() => { console.log("Stopped: more than 60 seconds."); process.exit(1); }, 60000).unref();

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.LOOK_BROWSER });
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  page.setDefaultTimeout(5000);
  page.on("pageerror", (e) => problem(e));
  page.on("console", (m) => { if (m.type() === "error" && !m.location().url.endsWith("/favicon.ico")) problem(m.text()); });
  page.on("dialog", (d) => { console.log(`Dialog: ${d.message()}`); d.accept(); });
  try {
    await page.goto(address, { waitUntil: "load", timeout: 15000 });
    // A screen of a mock-up says its size: it is seen as the user will see it.
    const said = await page.evaluate(() => document.querySelector('meta[name="viewport" i]')?.content ?? "");
    const side = (name, usual) => Math.min(4000, Math.max(200, Number(said.match(new RegExp(`(?:^|[,;\\s])${name}\\s*=\\s*(\\d+)`, "i"))?.[1] ?? usual)));
    await page.setViewportSize({ width: side("width", 1280), height: side("height", 800) });
    await page.waitForTimeout(1000);
    if (steps) {
      const run = Object.getPrototypeOf(async () => {}).constructor;
      const value = await new run("page", steps)(page);
      if (value !== undefined) console.log(`Steps returned: ${JSON.stringify(value)}`);
    }
  } catch (e) { problem(e); }
  let shot = 1;
  while (fs.existsSync(`/tmp/look-${shot}.png`)) shot++;
  await page.screenshot({ path: `/tmp/look-${shot}.png` }).catch(problem);
  const text = await page.evaluate(() => document.body.innerText).catch(() => "");
  console.log(`Title: ${await page.title().catch(() => "")}`);
  console.log(problems.length ? `Problems:\n- ${problems.join("\n- ")}` : "Problems: none");
  console.log(`Picture: /tmp/look-${shot}.png (open it with your read tool to see the page)`);
  console.log(`Text on the page:\n${text.replace(/\n\s*\n+/g, "\n").slice(0, 2500)}`);
  await browser.close();
  process.exit(problems.length ? 1 : 0);
})().catch((e) => { console.log(`Could not open a browser: ${e.message}`); process.exit(1); });
