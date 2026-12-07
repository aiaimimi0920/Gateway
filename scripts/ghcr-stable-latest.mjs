import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const repository = "aiaimimi0920/Gateway";
const image = "ghcr.io/aiaimimi0920/gateway";
const stable = /^V(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const shaPattern = /^[0-9a-f]{40}$/;
const digestPattern = /^sha256:[0-9a-f]{64}$/;

export function newestStable(releases) {
  let best;
  for (const { tag_name: tag, draft, prerelease, published_at } of releases) {
    const version = stable.exec(tag)?.slice(1).map(BigInt);
    if (!version || draft !== false || prerelease !== false || !published_at) continue;
    const i = best ? version.findIndex((part, index) => part !== best.version[index]) : -1;
    if (!best || (i >= 0 && version[i] > best.version[i])) best = { tag, version };
  }
  return best?.tag;
}

function successfulRuns(runs, tag, sha, event) {
  return runs.filter((run) => run.head_branch === tag && run.head_sha === sha &&
    run.event === event && run.status === "completed" && run.conclusion === "success");
}

export async function plan(api) {
  const tag = newestStable(await api("releases?per_page=100", "array"));
  if (!tag) return null;
  const { sha } = await api(`commits/${tag}`);
  if (!shaPattern.test(sha)) throw new Error("The release tag has no verified commit SHA");
  const valid = async (workflow, step, event) => {
    const runs = successfulRuns(await api(
      `actions/workflows/${workflow}/runs?branch=${tag}&event=${event}&head_sha=${sha}&status=success&per_page=100`,
      "workflow_runs"), tag, sha, event);
    for (const { id } of runs) {
      if (!Number.isSafeInteger(id) || id < 1) continue;
      const jobs = await api(`actions/runs/${id}/jobs?filter=latest&per_page=100`, "jobs");
      if (jobs.some((job) => job.conclusion === "success" && job.steps?.some(
        (result) => result.name === step && result.conclusion === "success"))) return true;
    }
    return false;
  };
  const published = await valid("release-tag.yml", "Publish GitHub release", "push") ||
    await valid("release-tag.yml", "Publish GitHub release", "workflow_dispatch");
  if (!published ||
      !await valid("docker.yml", "Build and optionally publish Gateway image", "push")) return null;
  return { tag, sha };
}

const gh = (...args) => execFileSync("gh", args, { encoding: "utf8", timeout: 60_000 });
function api(endpoint, collection) {
  const args = ["api", `repos/${repository}/${endpoint}`];
  if (!collection) return JSON.parse(gh(...args));
  const pages = JSON.parse(gh(...args, "--paginate", "--slurp"));
  return pages.flatMap((page) => collection === "array" ? page : page[collection]);
}

const docker = (...args) => execFileSync("docker", args, { encoding: "utf8", timeout: 300_000 });
function resolveDigest(ref) {
  const result = docker("buildx", "imagetools", "inspect", ref);
  const digest = /^Digest:\s+(sha256:[a-f0-9]{64})\s*$/m.exec(result)?.[1];
  if (!digestPattern.test(digest)) throw new Error("Registry did not return a valid image digest");
  return digest;
}

export async function promote(planned, { lookup, inspect, revision, retag }) {
  if (!planned || !stable.test(planned.tag) || !shaPattern.test(planned.sha)) {
    throw new Error("Invalid release promotion candidate");
  }
  const same = (value) => value?.tag === planned.tag && value.sha === planned.sha;
  if (!same(await lookup())) return null;
  const digest = await inspect(planned.tag);
  if (!digestPattern.test(digest) || await revision(digest) !== planned.sha) {
    throw new Error("Release image provenance does not match the Git tag commit");
  }
  // Another Release can become visible while we resolve the image. Never
  // promote a previous plan after it stops being the newest verified release.
  if (!same(await lookup())) return null;
  await retag(digest);
  if (await inspect("latest") !== digest) throw new Error("The latest registry digest did not match the release image");
  return digest;
}

async function main(mode) {
  if (process.env.GITHUB_REPOSITORY !== repository) throw new Error("Unexpected repository");
  const lookup = () => plan(api);
  if (mode === "plan") {
    const candidate = await lookup();
    appendFileSync(process.env.GITHUB_OUTPUT, candidate
      ? `ready=true\ntag=${candidate.tag}\nsha=${candidate.sha}\n` : "ready=false\n");
    if (!candidate) console.log("The newest stable release or its verified image is not ready.");
  } else if (mode === "promote") {
    const tag = process.env.PLANNED_TAG;
    const digest = await promote({ tag, sha: process.env.PLANNED_SHA }, {
      lookup,
      inspect: (name) => resolveDigest(`${image}:${name}`),
      revision: (id) => {
        const ref = `${image}@${id}`;
        docker("pull", "--platform", "linux/amd64", ref);
        return docker("image", "inspect", "--format", '{{index .Config.Labels "org.opencontainers.image.revision"}}', ref).trim();
      },
      retag: (id) => docker("buildx", "imagetools", "create", "--prefer-index=false",
        "--tag", `${image}:latest`, `${image}@${id}`),
    });
    console.log(digest ? `Stable latest now matches ${tag} at ${digest}`
      : "Release changed; skipping the stale promotion plan.");
  } else {
    throw new Error("Expected plan or promote");
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main(process.argv[2]);
}
