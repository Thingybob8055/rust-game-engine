import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import { checksFor } from "./checks.mjs";
import { decodePng } from "./image.mjs";
import { startLinux } from "./linux.mjs";

const HARNESS = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HARNESS, "../..");
const SIZE = { width: 960, height: 600 };
const USAGE = `Usage: node tests/harness/run.mjs <linux|chrome> [options]

  --page <name>     open this gallery page (default: the gallery's own first page)
  --gallery <path>  test this program (linux) or this built site (chrome) instead of building one
  --out <folder>    where screenshots and logs go (default: target/harness/<linux|chrome>)

Exit code: 0 if every check passed, 1 if one failed, 2 if the checks could not run.`;

class SetupError extends Error {}

function readOptions() {
  let parsed;
  try {
    parsed = parseArgs({
      allowPositionals: true,
      options: {
        page: { type: "string" },
        gallery: { type: "string" },
        out: { type: "string" },
        help: { type: "boolean", short: "h" },
      },
    });
  } catch (error) {
    throw new SetupError(`${error.message}\n\n${USAGE}`);
  }
  if (parsed.values.help) {
    console.log(USAGE);
    process.exit(0);
  }
  const [target, ...extra] = parsed.positionals;
  if (!["linux", "chrome"].includes(target) || extra.length > 0) throw new SetupError(USAGE);
  return { target, ...parsed.values };
}

function command(program, args, options = {}) {
  console.log(`$ ${program} ${args.join(" ")}`);
  const { error, status } = spawnSync(program, args, { stdio: "inherit", cwd: REPO, ...options });
  if (error?.code === "ENOENT") throw new SetupError(`${program} is not installed; see tests/harness/README.md`);
  if (error) throw error;
  if (status !== 0) throw new SetupError(`${program} failed with exit code ${status}`);
}

function requireTools(names) {
  const missing = names.filter((name) => spawnSync("which", [name]).status !== 0);
  if (missing.length > 0) {
    throw new SetupError(`missing programs: ${missing.join(", ")}; see tests/harness/README.md`);
  }
}

function buildLinux() {
  command("cargo", ["build", "--locked", "-p", "gallery"]);
  return join(process.env.CARGO_TARGET_DIR ?? join(REPO, "target"), "debug/gallery");
}

function buildSite() {
  command("trunk", ["build", "--release", "--locked"], { cwd: join(REPO, "apps/gallery") });
  return join(REPO, "apps/gallery/dist");
}

async function prepare({ target, page, gallery }) {
  if (gallery && !existsSync(gallery)) throw new SetupError(`there is no gallery at ${gallery}`);
  if (target === "linux") {
    requireTools(["xdotool", "import", "convert"]);
    const binary = gallery ? resolve(gallery) : buildLinux();
    const args = page ? [page] : [];
    return (options) => startLinux({ binary, args, ...options });
  }
  requireTools(["google-chrome", "convert"]);
  const lock = join(HARNESS, "package-lock.json");
  const installed = join(HARNESS, "node_modules/.harness-lock.json");
  if (!existsSync(installed) || !readFileSync(installed).equals(readFileSync(lock))) {
    command("npm", ["ci", "--no-audit", "--no-fund"], { cwd: HARNESS });
    writeFileSync(installed, readFileSync(lock));
  }
  const { startChrome } = await import("./chrome.mjs");
  const site = gallery ? resolve(gallery) : buildSite();
  const query = page ? `?page=${encodeURIComponent(page)}` : "";
  return (options) => startChrome({ site, query, ...options });
}

async function runCheck(check, start, out) {
  const name = check.name.replaceAll(" ", "-");
  const app = await start({ size: SIZE, touch: check.touch, logPath: join(out, `${name}.log`) });
  let shots = 0;
  let last = null;
  const save = (label, png) => writeFileSync(join(out, `${name}-${label}.png`), png);
  const failOnProblems = () => {
    if (app.problems.length > 0) throw new Error(app.problems.slice(0, 5).join("\n"));
  };
  try {
    await check.run({
      ...app,
      size: SIZE,
      async look() {
        failOnProblems();
        last = await app.screenshot();
        return decodePng(last);
      },
      keep() {
        save(++shots, last);
      },
    });
    failOnProblems();
  } catch (error) {
    // A dead gallery makes every later step fail too, so its own words come first.
    if (last) save("failed", last);
    failOnProblems();
    throw error;
  } finally {
    await app.stop();
  }
}

async function main() {
  const options = readOptions();
  const out = resolve(options.out ?? join(REPO, "target/harness", options.target));
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const checks = checksFor(options.page);
  const start = await prepare(options);

  let failed = 0;
  for (const check of checks) {
    try {
      await runCheck(check, start, out);
      console.log(`PASS ${options.target}: ${check.name}`);
    } catch (error) {
      failed++;
      console.log(`FAIL ${options.target}: ${check.name}\n     ${error.message.replaceAll("\n", "\n     ")}`);
    }
  }
  console.log(`${checks.length - failed} of ${checks.length} checks passed. Screenshots and logs: ${out}`);
  return failed === 0 ? 0 : 1;
}

try {
  process.exitCode = await main();
} catch (error) {
  console.error(error instanceof SetupError ? `Cannot run: ${error.message}` : error);
  process.exitCode = 2;
}
