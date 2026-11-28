import { http, HttpResponse } from "msw";
import { describe, expect, it, vi } from "vitest";
import { z } from "zod";
import { createBrowserHost } from "../platform/browserHost";
import {
  clearManagementSession,
  readManagementSessionToken,
  writeManagementSessionToken,
} from "../session/storage";
import { server } from "../test/server";
import { createGatewayApiClient } from "./client";
import { GatewayResponseValidationError } from "./errors";
import { managementSessionSchema } from "./schemas";

const verifyUrl = `${window.location.origin}/v1/internal/gateway/console/session/verify`;

describe("Gateway API client", () => {
  it("sends the management token in a header and never in the URL", async () => {
    let observedUrl = "";
    let observedToken: string | null = null;
    server.use(
      http.post(verifyUrl, ({ request }) => {
        observedUrl = request.url;
        observedToken = request.headers.get("x-management-token");
        return HttpResponse.json({
          role: "administrator",
          capabilities: ["route-config:read"],
          activeRevision: "r1-deadbeef",
          secretAccessGranted: false,
        });
      }),
    );
    const client = createGatewayApiClient({ host: createBrowserHost() });

    await client.request("/v1/internal/gateway/console/session/verify", managementSessionSchema, {
      method: "POST",
      managementToken: "management-secret",
    });

    expect(observedToken).toBe("management-secret");
    expect(observedUrl).toBe(verifyUrl);
    expect(observedUrl).not.toContain("management-secret");
  });

  it("rejects malformed successful responses with the schema diagnostics", async () => {
    server.use(
      http.post(verifyUrl, () => HttpResponse.json({ role: "administrator" })),
    );
    const client = createGatewayApiClient({ host: createBrowserHost() });

    await expect(
      client.request("/v1/internal/gateway/console/session/verify", managementSessionSchema, {
        method: "POST",
        managementToken: "management-secret",
      }),
    ).rejects.toBeInstanceOf(GatewayResponseValidationError);
  });

  it.each([401, 403])("notifies the session boundary for HTTP %s", async (status) => {
    writeManagementSessionToken("expired-token");
    const onAuthenticationFailure = vi.fn(() => clearManagementSession());
    server.use(
      http.post(verifyUrl, () =>
        HttpResponse.json(
          { error: { message: "Denied", code: "console_management_token_invalid" } },
          { status },
        ),
      ),
    );
    const client = createGatewayApiClient({
      host: createBrowserHost(),
      onAuthenticationFailure,
    });

    const request = client.request(
      "/v1/internal/gateway/console/session/verify",
      managementSessionSchema,
      { method: "POST", managementToken: "expired-token" },
    );

    await expect(request).rejects.toMatchObject({
      status,
      code: "console_management_token_invalid",
    });
    expect(onAuthenticationFailure).toHaveBeenCalledOnce();
    expect(readManagementSessionToken()).toBeNull();
  });

  it.each([401, 403])("keeps candidate HTTP %s rejection local to the verification call", async status => {
    writeManagementSessionToken("current-token");
    const onAuthenticationFailure = vi.fn(() => clearManagementSession());
    server.use(http.post(verifyUrl, () => HttpResponse.json({ error: { message: "Rejected" } }, { status })));
    const client = createGatewayApiClient({ host: createBrowserHost(), onAuthenticationFailure });
    await expect(client.request("/v1/internal/gateway/console/session/verify", managementSessionSchema, {
      method: "POST", managementToken: "candidate-token", notifyAuthenticationFailure: false,
    })).rejects.toMatchObject({ status });
    expect(onAuthenticationFailure).not.toHaveBeenCalled();
    expect(readManagementSessionToken()).toBe("current-token");
  });

  it.each([401, 403])(
    "clears authentication before decoding non-JSON HTTP %s bodies",
    async (status) => {
      writeManagementSessionToken("expired-token");
      const onAuthenticationFailure = vi.fn(() => clearManagementSession());
      server.use(
        http.post(
          verifyUrl,
          () =>
            new HttpResponse("<html><body>Access denied</body></html>", {
              status,
              headers: { "content-type": "text/html" },
            }),
        ),
      );
      const client = createGatewayApiClient({
        host: createBrowserHost(),
        onAuthenticationFailure,
      });

      await expect(
        client.request(
          "/v1/internal/gateway/console/session/verify",
          managementSessionSchema,
          { method: "POST", managementToken: "expired-token" },
        ),
      ).rejects.toMatchObject({ name: "GatewayApiError", status });
      expect(onAuthenticationFailure).toHaveBeenCalledWith(status, "expired-token");
      expect(readManagementSessionToken()).toBeNull();
    },
  );

  it("reuses cached GET payloads on HTTP 304 Not Modified without reparsing or revalidating", async () => {
    const schema = z.object({ revision: z.string() });
    const safeParseSpy = vi.spyOn(schema, "safeParse");
    const observedIfNoneMatch: Array<string | null> = [];
    let callIndex = 0;

    const fetchImplementation = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const headers = new Headers(init?.headers);
      observedIfNoneMatch.push(headers.get("If-None-Match"));
      callIndex += 1;
      if (callIndex === 1) {
        return new Response('{"revision":"r1"}', {
          status: 200,
          headers: { "content-type": "application/json", etag: '"r1"' },
        });
      }
      if (callIndex === 2) {
        const notModified = new Response(null, {
          status: 304,
          headers: { etag: '"r1"', "cache-control": "no-store" },
        });
        vi.spyOn(notModified, "text").mockRejectedValue(
          new Error("304 response body must not be decoded"),
        );
        return notModified;
      }
      return new Response('{"revision":"r2"}', {
        status: 200,
        headers: { "content-type": "application/json", etag: '"r2"' },
      });
    });

    const client = createGatewayApiClient({
      host: createBrowserHost(),
      fetchImplementation: fetchImplementation as typeof fetch,
    });

    const first = await client.request("/v1/internal/gateway/console/route-config", schema, {
      managementToken: "token-a",
    });
    const second = await client.request("/v1/internal/gateway/console/route-config", schema, {
      managementToken: "token-a",
    });
    const third = await client.request("/v1/internal/gateway/console/route-config", schema, {
      managementToken: "token-a",
    });
    const otherToken = await client.request("/v1/internal/gateway/console/route-config", schema, {
      managementToken: "token-b",
    });

    expect(first).toEqual({ revision: "r1" });
    expect(second).toBe(first);
    expect(third).toEqual({ revision: "r2" });
    expect(otherToken).toEqual({ revision: "r2" });
    expect(observedIfNoneMatch).toEqual([null, '"r1"', '"r1"', null]);
    // Call 2 (HTTP 304) skipped schema.safeParse completely.
    expect(safeParseSpy).toHaveBeenCalledTimes(3);
  });

  it("evicts the oldest GET ETag entry once the cache exceeds 64 entries", async () => {
    const schema = z.object({ id: z.number() });
    const observedIfNoneMatch = new Map<string, string | null>();
    const fetchImplementation = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const path = new URL(String(input)).pathname;
      const id = Number(path.split("/").pop());
      observedIfNoneMatch.set(path, new Headers(init?.headers).get("If-None-Match"));
      return new Response(JSON.stringify({ id }), {
        status: 200,
        headers: { "content-type": "application/json", etag: `"etag-${id}"` },
      });
    });

    const client = createGatewayApiClient({
      host: createBrowserHost(),
      fetchImplementation: fetchImplementation as typeof fetch,
    });

    for (let i = 0; i < 65; i += 1) {
      await client.request(`/items/${i}`, schema, { managementToken: "token" });
    }
    await client.request("/items/0", schema, { managementToken: "token" });
    await client.request("/items/64", schema, { managementToken: "token" });

    expect(observedIfNoneMatch.get("/items/0")).toBeNull();
    expect(observedIfNoneMatch.get("/items/64")).toBe('"etag-64"');
  });
});
