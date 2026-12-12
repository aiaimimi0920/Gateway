import { describe, expect, it } from "vitest";
import { deleteExplicitCredential } from "./credentialDocument";
import { routeDocument } from "./credentialDocumentTestFixtures";

describe("credential document mutations", () => {
  it("deletes one explicit credential and removes only that identity from account groups", () => {
    const source = routeDocument(
      [
        {
          id: "openai-main",
          credentials: [
            { id: "openai-account-a", custom: "a" },
            { id: "openai-account-b", custom: "b" },
          ],
        },
      ],
      [
        {
          id: "premium",
          provider_credential_ids: [
            "openai-account-a",
            "openai-account-b",
            "shared-account",
          ],
        },
      ],
    );

    const result = deleteExplicitCredential(source, {
      providerId: "openai-main",
      credentialId: "openai-account-a",
    });

    expect(result.providers).toEqual([
      {
        id: "openai-main",
        credentials: [{ id: "openai-account-b", custom: "b" }],
      },
    ]);
    expect(result.account_groups).toEqual([
      {
        id: "premium",
        provider_credential_ids: ["openai-account-b", "shared-account"],
      },
    ]);
    expect(source.providers).toEqual([
      {
        id: "openai-main",
        credentials: [
          { id: "openai-account-a", custom: "a" },
          { id: "openai-account-b", custom: "b" },
        ],
      },
    ]);
  });

  it("removes account references without inventing a default in an explicit-only pool", () => {
    const source = routeDocument([
      { id: "canvas", explicit_credentials_only: true, credentials: [{ id: "last" }] },
      { id: "other", credentials: [{ id: "keep" }] },
    ], [
      { id: "members", provider_credential_ids: ["last", "keep"] },
      { id: "pool", provider_ids: ["canvas"], excluded_credential_ids: ["last"] },
      {
        id: "rules", provider_ids: ["canvas", "other"], disabled_credential_ids: ["last"],
        model_rules: {
          text: { disabled_credential_ids: ["last", "keep"] },
          image: { disabled_credential_ids: ["last"] },
        },
      },
    ]);
    source.model_routes = [{ pattern: "image", provider_ids: ["canvas"] }];

    const result = deleteExplicitCredential(source, { providerId: "canvas", credentialId: "last" });

    expect(result.providers[0]).toEqual({ id: "canvas", explicit_credentials_only: true, credentials: [] });
    expect(result.model_routes).toEqual(source.model_routes);
    expect(result.account_groups).toEqual([
      { id: "members", provider_credential_ids: ["keep"] },
      { id: "pool", provider_ids: ["canvas"] },
      {
        id: "rules", provider_ids: ["canvas", "other"],
        model_rules: { text: { disabled_credential_ids: ["keep"] } },
      },
    ]);
  });

  it("migrates group membership back to the provider default when deleting the last credential", () => {
    const source = routeDocument(
      [
        {
          id: "openai-main",
          credentials: [{ id: "openai-account-a" }],
        },
      ],
      [
        {
          id: "premium",
          provider_credential_ids: ["openai-account-a"],
        },
      ],
    );

    const result = deleteExplicitCredential(source, {
      providerId: "openai-main",
      credentialId: "openai-account-a",
    });

    expect(result.providers).toEqual([{ id: "openai-main", credentials: [] }]);
    expect(result.account_groups).toEqual([
      {
        id: "premium",
        provider_credential_ids: ["openai-main::default"],
      },
    ]);
  });
});
