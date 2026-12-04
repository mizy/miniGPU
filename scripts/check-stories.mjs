/**
 * Check a built Storybook's story index.
 *
 * The Storybook build fails loudly on a story file it cannot parse, but it stays
 * silent about a file the `stories` glob never matched — a story renamed to
 * `.stories.mjs`, or moved out of `stories/`, just quietly disappears from the
 * sidebar. That is the failure this catches, in CI, in about 200 ms.
 *
 * Usage:
 *   node scripts/check-stories.mjs [path/to/storybook-static]
 */

import fs from "node:fs";
import path from "node:path";

const root = process.argv[2] ?? path.join("storybook", "storybook-static");
const indexPath = path.join(root, "index.json");

if (!fs.existsSync(indexPath)) {
  console.error(`no story index at ${indexPath} — build the Storybook first`);
  process.exit(1);
}

const index = JSON.parse(fs.readFileSync(indexPath, "utf8"));
const stories = Object.values(index.entries ?? {}).filter((entry) => entry.type === "story");

/**
 * Every section the sidebar is expected to have.
 *
 * Listed explicitly rather than counted, because the useful failure is "the
 * `Sprites` stories silently vanished", and a count cannot say that.
 */
const EXPECTED_SECTIONS = ["Basics", "Camera", "Materials", "Geometry", "Sprites", "Loading", "Compute"];

/** A floor, not an exact count: adding a story should never fail this check. */
const MINIMUM_STORIES = 26;

const bySection = new Map();
for (const story of stories) {
  const section = story.title.split("/")[0];
  bySection.set(section, (bySection.get(section) ?? 0) + 1);
}

const problems = [];

for (const section of EXPECTED_SECTIONS) {
  if (!bySection.has(section)) problems.push(`section \`${section}\` has no stories`);
}

if (stories.length < MINIMUM_STORIES) {
  problems.push(`only ${stories.length} stories, expected at least ${MINIMUM_STORIES}`);
}

console.log(`${stories.length} stories in ${bySection.size} sections:`);
for (const [section, count] of [...bySection].sort((a, b) => a[0].localeCompare(b[0]))) {
  console.log(`  ${section.padEnd(12)} ${String(count).padStart(2)}`);
}

if (problems.length) {
  console.error("\nstory index problems:");
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}

console.log("\nstory index ok");
