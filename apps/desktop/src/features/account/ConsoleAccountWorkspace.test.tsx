import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { describe, expect, it, vi } from "vitest";
import { server } from "../../test/server";
import { BrowserConsoleApp } from "../console/BrowserConsoleApp";
import { createConsoleApi } from "../console/BrowserConsoleApp.api-fixture";
import {
  renderWithProviders,
  waitForConsoleReady,
} from "../console/BrowserConsoleApp.render-fixture";
import { parseNAccountView } from "./naccountApi";

describe("Gateway NAccount rail and Account workspace", () => {
  it("starts PKCE login, recovers polling after a failed status request, and signs out", async () => {
    const openSpy = vi.spyOn(window, "open").mockImplementation(() => null);
    const requestId = "A".repeat(43);
    const authUrl = `https://auth.aiaimimi.com/login?client_id=70a97d9c068bA2C9073128f9DDfd525e5B13A58a84B08A3d95ed8A8bd492d405&state=${requestId}`;
    let state: "signed_out" | "pending" | "signed_in" = "signed_out";
    let pendingPolls = 0;

    server.use(
      http.post("*/v1/internal/gateway/console/naccount/:action", ({ params }) => {
        const action = params.action;
        if (action === "start") {
          state = "pending";
          return HttpResponse.json({
            status: "pending",
            requestId,
            authorizationUrl: authUrl,
          });
        }
        if (action === "logout") {
          state = "signed_out";
          return HttpResponse.json({
            status: "signed_out",
            configured: true,
            remoteRevoked: true,
            accountCenterUrl: "https://account.aiaimimi.com/",
          });
        }
        if (state === "pending") {
          pendingPolls += 1;
          state = "signed_in";
          return new HttpResponse(null, { status: 503 });
        }
        if (state === "signed_in") {
          return HttpResponse.json({
            status: "signed_in",
            principal: "usr-666",
            name: "vmjcv666@gmail.com",
            email: "vmjcv666@gmail.com",
            avatarUrl: "",
            accountCenterUrl: "https://account.aiaimimi.com/",
          });
        }
        return HttpResponse.json({
          status: "signed_out",
          configured: true,
          accountCenterUrl: "https://account.aiaimimi.com/",
        });
      }),
    );

    const user = userEvent.setup();
    renderWithProviders(<BrowserConsoleApp consoleApi={createConsoleApi()} />);
    await waitForConsoleReady();

    // Rail renders account item under `.nt-rail__account-divider` below Settings.
    const accountNavBtn = screen.getByRole("button", { name: "账户" });
    expect(accountNavBtn.closest(".nt-rail__account-divider")).not.toBeNull();
    expect(accountNavBtn).toHaveTextContent("未登录");

    await user.click(accountNavBtn);
    expect(screen.getByRole("heading", { name: "账户" })).toBeVisible();
    expect(screen.getByText("未登录云端账户")).toBeVisible();

    const signInBtn = await screen.findByRole("button", { name: "登录 / 注册" });
    await waitFor(() => expect(signInBtn).toBeEnabled());
    await user.click(signInBtn);

    expect(await screen.findByText("登录中…")).toBeVisible();
    expect(openSpy).toHaveBeenCalledWith(authUrl, "_blank", "noopener,noreferrer");

    await waitFor(
      () => expect(
        screen.getByRole("button", { name: "账户: vmjcv666@gmail.com" }),
      ).toHaveTextContent("vmjcv666@gmail.com"),
      { timeout: 6000 },
    );
    expect(pendingPolls).toBe(1);
    expect(screen.getAllByText("V").length).toBeGreaterThanOrEqual(2);

    await user.click(screen.getByRole("button", { name: "账号中心 ↗" }));
    expect(openSpy).toHaveBeenLastCalledWith(
      "https://account.aiaimimi.com/",
      "_blank",
      "noopener,noreferrer",
    );

    await user.click(screen.getByRole("button", { name: "退出" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "账户" })).toHaveTextContent("未登录"),
    );
    openSpy.mockRestore();
  }, 10000);

  it("keeps the confirmed account visible when startup refresh fails", async () => {
    server.use(
      http.post("*/v1/internal/gateway/console/naccount/:action", ({ params }) =>
        params.action === "refresh"
          ? new HttpResponse(null, { status: 503 })
          : HttpResponse.json({
              status: "signed_in",
              principal: "fixture-user",
              name: "Fixture User",
              email: "",
              avatarUrl: "",
              accountCenterUrl: "https://account.aiaimimi.com/",
            }),
      ),
    );
    const user = userEvent.setup();
    renderWithProviders(<BrowserConsoleApp consoleApi={createConsoleApi()} />);
    await waitForConsoleReady();
    await user.click(await screen.findByRole("button", { name: "账户: Fixture User" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "退出" })).toBeEnabled());
    expect(screen.getByRole("button", { name: "账户: Fixture User" })).toBeVisible();
  });

  it("rejects untrusted, legacy-domain, or tampered pending authorization URLs", () => {
    const id = "B".repeat(43);
    expect(
      parseNAccountView({
        status: "pending",
        requestId: id,
        authorizationUrl: `https://auth.aiaimimi.com/login?state=${id}`,
      }).status,
    ).toBe("pending");

    for (const bad of [
      `https://evil.example/oauth2/v1/authorize?state=${id}`,
      `https://naccount-auth.aiaimimi.com/login?state=${id}`,
      `https://account.aiaimimi.com/login?state=${id}`,
      `https://auth.aiaimimi.com/other?state=${id}`,
      `https://auth.aiaimimi.com/oauth2/v1/authorize?state=wrong`,
      `https://auth.aiaimimi.com/oauth2/v1/authorize?state=${id}&state=${id}`,
      `https://auth.aiaimimi.com/oauth2/v1/authorize?state=${id}#leak`,
    ]) {
      expect(() =>
        parseNAccountView({ status: "pending", requestId: id, authorizationUrl: bad }),
      ).toThrow("naccount_response_invalid");
    }
  });

  it("formats cloud account authentication errors without exposing internal NAccount branding", async () => {
    server.use(
      http.post("*/v1/internal/gateway/console/naccount/:action", ({ params }) => {
        if (params.action === "start") {
          return HttpResponse.json(
            { error: { code: "naccount_network_unavailable", message: "naccount_network_unavailable" } },
            { status: 502 },
          );
        }
        return HttpResponse.json({
          status: "signed_out",
          configured: true,
          accountCenterUrl: "https://account.aiaimimi.com/",
        });
      }),
    );

    const user = userEvent.setup();
    renderWithProviders(<BrowserConsoleApp consoleApi={createConsoleApi()} />);
    await waitForConsoleReady();
    await user.click(screen.getByRole("button", { name: "账户" }));
    const signInBtn = await screen.findByRole("button", { name: "登录 / 注册" });
    await waitFor(() => expect(signInBtn).toBeEnabled());
    await user.click(signInBtn);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("无法连接云端账户认证服务，请检查网络设置后重试。");
    expect(alert.textContent).not.toContain("NAccount");
  });
});
