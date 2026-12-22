// Catalog visibility is upstream metadata, not proof of successful model generation.
import { z } from "zod";
import type { ConsoleRouteDocument } from "../../api/contracts";
import { isRecord } from "./routeDocument";
import { registerChatgptCredentialModels } from "./chatgptCredentialModels";
import { applyModelSelection, modelSelectionSchema } from "./credentialModelSelection";

const effort = z.enum(["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"]);
const tokens = z.number().int().positive().max(100_000_000).optional();
const codexCapabilities = z.object({
  account_digest: z.string().regex(/^[a-f0-9]{64}$/),
  models: z.record(z.string().min(1).max(200), z.object({
    efforts: z.array(effort).max(8).optional(), default_effort: effort.optional(),
    details: z.object({
      input_modalities: z.array(z.enum(["text", "image"])).max(2).optional(),
      context_window: tokens, max_context_window: tokens, max_output_tokens: tokens,
      supports_parallel_tool_calls: z.boolean().optional(), supports_image_detail_original: z.boolean().optional(),
      support_verbosity: z.boolean().optional(),
    }),
  })).refine((rows) => Object.keys(rows).length <= 2048),
});

export const chatgptCatalogSchema = z.object({ clientVersion: z.string().optional(), checkedAt: z.string(),
  capabilities: codexCapabilities.optional(),
  models: z.array(z.object({ slug: z.string().min(1).max(200), visibility: z.string().nullable(),
    supported_in_api: z.boolean().nullable() })).min(1).max(2048) });
export const chatgptCatalogResponseSchema = z.object({ revision: z.string(), catalog: chatgptCatalogSchema });
export type ChatgptCatalog = z.infer<typeof chatgptCatalogSchema>;
export type ChatgptCatalogInput = { credentialId: string } | { accessToken: string; accountId: string };
export type DiscoverChatgptModels = (input: ChatgptCatalogInput, signal?: AbortSignal) => Promise<ChatgptCatalog>;
export const isChatgptCatalogProvider = (provider: Record<string, unknown>) =>
  provider.preset === "chatgpt-codex-oauth-official-api" || provider.preset === "chatgpt-web-reverse";

export function visibleChatgptModels(catalog: ChatgptCatalog): string[] {
  return catalog.models.filter((model) => model.visibility !== "hide" && model.visibility !== "hidden"
    && model.supported_in_api !== false).map((model) => model.slug);
}

export function applyChatgptCatalog(document: ConsoleRouteDocument, providerId: string, credentialId: string,
  catalog: ChatgptCatalog): ConsoleRouteDocument {
  const next = structuredClone(document);
  const provider = next.providers.find((entry) => isRecord(entry) && entry.id === providerId);
  if (!isRecord(provider) || !isChatgptCatalogProvider(provider)) throw new Error("ChatGPT 服务商已不存在。");
  const credential = Array.isArray(provider.credentials) && provider.credentials.find((entry) => isRecord(entry) && entry.id === credentialId);
  if (!isRecord(credential)) throw new Error("ChatGPT 账号已不存在。");
  if (provider.preset === "chatgpt-codex-oauth-official-api" && catalog.capabilities) {
    credential.codex_catalog = catalog.capabilities;
  }
  const selection = modelSelectionSchema.safeParse(credential.model_selection).data;
  if (selection) return applyModelSelection(next, providerId, credentialId, { ...selection, fetched: visibleChatgptModels(catalog) });
  const declared = Array.isArray(credential.supported_models) ? credential.supported_models as string[] : [];
  if (provider.preset === "chatgpt-web-reverse") return applyModelSelection(next, providerId, credentialId,
    { fetched: visibleChatgptModels(catalog), manual: declared });
  // Keep explicit operator declarations (including models absent from this version's catalog).
  credential.supported_models = [...new Set([...declared, ...visibleChatgptModels(catalog)])];
  return registerChatgptCredentialModels(next, providerId, credential.supported_models as string[]);
}
