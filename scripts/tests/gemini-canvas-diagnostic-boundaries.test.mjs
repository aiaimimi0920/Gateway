import assert from "node:assert/strict";
import test from "node:test";
import { readDiagnosticText } from "../gemini-canvas-browserless-response.mjs";
import {
  fetchGeminiCanvasReplay,
  isCanvasCaptureUrl,
  isGeminiMediaHostUrl,
} from "../gemini-canvas-google-url.mjs";

test("credential replay uses the Gemini HTTPS origin and rejects redirects", async () => {
  let calls = 0;
  const fakeFetch = async (url, options) => {
    calls++;
    assert.equal(url.origin, "https://gemini.google.com");
    assert.equal(options.redirect, "error");
    return { ok: true };
  };
  assert.equal((await fetchGeminiCanvasReplay(
    "https://gemini.google.com/app", { redirect: "follow" }, fakeFetch,
  )).ok, true);
  for (const candidate of [
    "https://example.test/gemini.google.com", "https://gemini.google.com.example.test",
    "https://operator@gemini.google.com/app", "http://gemini.google.com/app",
    "https://gemini.google.com:8443/app", "https://other.google.com/app",
  ]) {
    assert.throws(() => fetchGeminiCanvasReplay(candidate, {}, fakeFetch), /requires the Gemini HTTPS origin/);
  }
  assert.equal(calls, 1);
});

test("capture and media classifiers inspect only parsed, approved hosts", () => {
  assert.equal(isCanvasCaptureUrl("wss://signaler-pa.clients6.google.com/channel"), true);
  assert.equal(isCanvasCaptureUrl("https://media.googlevideo.com/video"), false);
  assert.equal(isCanvasCaptureUrl("https://media.googlevideo.com/video", { includeMediaHosts: true }), true);
  assert.equal(isGeminiMediaHostUrl("https://contribution.usercontent.google.com/file"), true);
  assert.equal(isGeminiMediaHostUrl("https://example.test/?host=googleusercontent.com"), false);
  assert.equal(isCanvasCaptureUrl("https://googleapis.com.example.test/"), false);
  assert.equal(isCanvasCaptureUrl("https://example.test/?origin=gemini.google.com"), false);
});

test("diagnostic responses enforce the actual byte limit and cancel oversized streams", async () => {
  assert.equal(await readDiagnosticText(new Response("中文字"), 9), "中文字");
  let cancelled = false;
  const response = new Response(new ReadableStream({
    start(controller) { controller.enqueue(new Uint8Array(9)); },
    cancel() { cancelled = true; },
  }), { headers: { "content-length": "1" } });
  await assert.rejects(readDiagnosticText(response, 8), RangeError);
  assert.equal(cancelled, true);
  assert.equal(response.body.locked, false);
});
