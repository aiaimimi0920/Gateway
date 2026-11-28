import { execFile } from "node:child_process";
import crypto from "node:crypto";
import { readFileSync, realpathSync, rmSync, unlinkSync } from "node:fs";
import { readFile as readFileAsync, unlink as unlinkAsync } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import process from "node:process";

const MAX_EXECUTOR_BODY_BYTES = 64 * 1024 * 1024;

export function writeJson(res, status, payload) {
  if (res.destroyed || res.writableEnded) {
    return;
  }
  res.statusCode = status;
  res.setHeader("content-type", "application/json; charset=utf-8");
  res.end(JSON.stringify(payload));
}

export function unauthorized(res) {
  writeJson(res, 401, {
    ok: false,
    error: {
      code: "browser_executor_unauthorized",
      message: "Browser executor token is required.",
      status: 401,
    },
  });
}

export function authorized(req, bearerToken) {
  if (!bearerToken) {
    return true;
  }
  const authHeader = req.headers.authorization;
  const internalApiKey = req.headers["x-internal-api-key"];
  const provided =
    (typeof authHeader === "string" && authHeader.replace(/^Bearer\s+/i, "").trim()) ||
    (typeof internalApiKey === "string" && internalApiKey.trim()) ||
    null;
  if (!provided) {
    return false;
  }
  const expectedBuf = Buffer.from(bearerToken, "utf8");
  const providedBuf = Buffer.from(provided, "utf8");
  return (
    expectedBuf.length === providedBuf.length &&
    crypto.timingSafeEqual(expectedBuf, providedBuf)
  );
}

export function readJsonBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let totalBytes = 0;
    req.on("data", (chunk) => {
      totalBytes += chunk.length;
      if (totalBytes > MAX_EXECUTOR_BODY_BYTES) {
        req.destroy();
        reject(new Error("Request body exceeded maximum size limit."));
        return;
      }
      chunks.push(Buffer.from(chunk));
    });
    req.on("end", () => {
      try {
        const text = Buffer.concat(chunks).toString("utf8");
        resolve(text ? JSON.parse(text) : {});
      } catch (error) {
        reject(error);
      }
    });
    req.on("error", reject);
  });
}

export function browserExecutionStatusFromError(error) {
  const message = String(error?.message || error?.body || "").toLowerCase();
  if (message.includes("challenge")) {
    return "challenge_required";
  }
  if (message.includes("auth") || message.includes("unauthorized")) {
    return "auth_required";
  }
  return "failed";
}

export async function readResultFilePayload(filePath) {
  const serialized = await readFileAsync(filePath, "utf8");
  try {
    await unlinkAsync(filePath);
  } catch (_) {}
  return JSON.parse(serialized);
}

export function createWorkerResultFilePath(provider) {
  const safeProvider = String(provider || "worker").replace(/[^a-z0-9._-]+/gi, "-");
  return path.join(
    os.tmpdir(),
    `browser-executor-${safeProvider}-${crypto.randomUUID()}.json`,
  );
}

export function terminateChild(child) {
  if (!child || child.exitCode !== null || child.signalCode !== null) {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    let completed = false;
    const finish = () => {
      if (completed) return;
      completed = true;
      resolve();
    };
    child.once("close", finish);
    child.once("error", finish);
    const killTarget = (signal) => {
      if (process.platform !== "win32" && child.pid) {
        try {
          process.kill(-child.pid, signal);
          return;
        } catch (_) {}
      }
      try {
        child.kill(signal);
      } catch (_) {}
    };
    killTarget("SIGTERM");
    const forceTimer = setTimeout(() => {
      if (completed) return;
      if (process.platform === "win32" && child.pid) {
        execFile("taskkill", ["/PID", String(child.pid), "/T", "/F"], () => finish());
      } else {
        killTarget("SIGKILL");
      }
    }, 500);
    forceTimer.unref?.();
    const deadlineTimer = setTimeout(finish, 5_000);
    deadlineTimer.unref?.();
  });
}

export function normalizeWorkerResponse(workerResponse) {
  if (
    !workerResponse ||
    typeof workerResponse !== "object" ||
    typeof workerResponse.bodyFilePath !== "string" ||
    !workerResponse.bodyFilePath.trim()
  ) {
    return workerResponse;
  }
  const filePath = workerResponse.bodyFilePath.trim();
  const realTmp = realpathSync(os.tmpdir());
  const realFile = realpathSync(filePath);
  const parentDir = path.dirname(realFile);
  const parentBase = path.basename(parentDir);
  if (
    !realFile.startsWith(realTmp + path.sep) ||
    parentDir === realTmp ||
    !parentBase.startsWith("aistudio-browser-worker-")
  ) {
    throw new Error(`Refusing to read or delete untrusted worker bodyFilePath: ${filePath}`);
  }
  const bodyText = readFileSync(realFile, "utf8");
  try {
    unlinkSync(realFile);
  } catch (_) {}
  try {
    rmSync(parentDir, { recursive: true, force: true });
  } catch (_) {}
  return {
    ...workerResponse,
    bodyFilePath: null,
    bodyText,
  };
}
