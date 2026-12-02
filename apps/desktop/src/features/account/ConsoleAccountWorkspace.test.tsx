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
  it("renders signed-out rail item under Settings, starts PKCE login, displays signed-in avatar/email, opens Account Center, and signs out", async () => {
    const openSpy = vi.spyOn(window, "open").mockImplementation(() => null);
    const requestId = "A".repeat(43);
    const authUrl = `https://naccount-auth.aiaimimi.com/oauth2/v1/authorize?client_id=70a97d9c068bA2C9073128f9DDfd525e5B13A58a84B08A3d95ed8A8bd492d405&state=${requestId}`;
    let state: "signed_out" | "pending" | "signed_in" = "signed_out";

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
            accountCenterUrl: "https://naccount-auth.aiaimimi.com/account",
          });
        }
        if (state === "pending") {
          return HttpResponse.json({
            status: "pending",
            requestId,
            authorizationUrl: authUrl,
          });
        }
        if (state === "signed_in") {
          return HttpResponse.json({
            status: "signed_in",
            principal: "usr-666",
            name: "vmjcv666@gmail.com",
            email: "vmjcv666@gmail.com",
            avatarUrl: "",
            accountCenterUrl: "https://naccount-auth.aiaimimi.com/account",
          });
        }
        return HttpResponse.json({
          status: "signed_out",
          configured: true,
          accountCenterUrl: "https://naccount-auth.aiaimimi.com/account",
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
    expect(screen.getByText("NAccount")).toBeVisible();

    const signInBtn = await screen.findByRole("button", { name: "登录 / 注册" });
    await waitFor(() => expect(signInBtn).toBeEnabled());
    await user.click(signInBtn);

    expect(await screen.findByText("登录中…")).toBeVisible();
    expect(openSpy).toHaveBeenCalledWith(authUrl, "_blank", "noopener,noreferrer");

    // Simulate callback completion and manual refresh.
    state = "signed_in";
    await user.click(screen.getByRole("button", { name: "刷新" }));

    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "账户: vmjcv666@gmail.com" }),
      ).toHaveTextContent("vmjcv666@gmail.com"),
    );
    expect(screen.getAllByText("V").length).toBeGreaterThanOrEqual(2);

    await user.click(screen.getByRole("button", { name: "账号中心 ↗" }));
    expect(openSpy).toHaveBeenLastCalledWith(
      "https://naccount-auth.aiaimimi.com/account",
      "_blank",
      "noopener,noreferrer",
    );

    await user.click(screen.getByRole("button", { name: "退出" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "账户" })).toHaveTextContent("未登录"),
    );
    openSpy.mockRestore();
  });

  it("rejects untrusted or tampered pending authorization URLs", () => {
    const id = "B".repeat(43);
    expect(
      parseNAccountView({
        status: "pending",
        requestId: id,
        authorizationUrl: `https://naccount-auth.aiaimimi.com/oauth2/v1/authorize?state=${id}`,
      }).status,
    ).toBe("pending");

    for (const bad of [
      `https://evil.example/oauth2/v1/authorize?state=${id}`,
      `https://naccount-auth.aiaimimi.com/other?state=${id}`,
      `https://naccount-auth.aiaimimi.com/oauth2/v1/authorize?state=wrong`,
      `https://naccount-auth.aiaimimi.com/oauth2/v1/authorize?state=${id}&state=${id}`,
      `https://naccount-auth.aiaimimi.com/oauth2/v1/authorize?state=${id}#leak`,
    ]) {
      expect(() =>
        parseNAccountView({ status: "pending", requestId: id, authorizationUrl: bad }),
      ).toThrow("naccount_response_invalid");
    }
  });
});
