import { http, HttpResponse } from "msw";
import { setupServer } from "msw/node";

export const server = setupServer(
  http.post("*/v1/internal/gateway/console/naccount/:action", () =>
    HttpResponse.json({
      status: "signed_out",
      configured: true,
      accountCenterUrl: "https://naccount-auth.aiaimimi.com/account",
    }),
  ),
);
