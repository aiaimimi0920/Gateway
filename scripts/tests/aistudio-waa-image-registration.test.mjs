import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

const source = new URL("../../crates/gateway-aistudio-waa/assets/upstream/smhost.js", import.meta.url);

test("the VM retains only admitted image callbacks and dispatches each once", () => {
  const buildHost = runInNewContext(readFileSync(source, "utf8"));
  const requests = [];
  const natives = {
    loadImage(address, id) {
      requests.push(id);
      if (address === "rejected") throw new Error("budget exhausted");
    },
  };
  const host = buildHost(natives, null, (input) => input, {
    realm: "top", shapeJSON: "{}", profileJSON: "{}",
  });
  const results = [];
  const callback = (value) => results.push(value);
  host.api.loadImage("accepted", callback);
  assert.throws(() => host.api.loadImage("rejected", callback), /budget exhausted/);
  // A stale completion is also a direct check for a leaked entry in the task map.
  host.dispatch(requests[1], false);
  host.dispatch(requests[0], true);
  host.dispatch(requests[0], false);
  assert.deepEqual(results, [true]);
});
