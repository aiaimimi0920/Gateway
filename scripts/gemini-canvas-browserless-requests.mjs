import { collectTextResponse, collectBytesResponse, tryParseJson, redactHeaders } from "./gemini-canvas-browserless-response.mjs";
import { isGeminiApiKeyUrl, isGeminiPublicMediaUrl, requireGeminiSessionUrl } from "./gemini-canvas-google-url.mjs";

export function createBrowserlessRequestOwner({
  DEFAULT_BROWSERLESS_USER_AGENT,
  appendApiKeyQueryIfMissing,
  buildAuthAttempts,
  buildJsonHeaders,
  buildJsonHeadersWithOptions,
  buildFormHeaders,
  mergeSetCookie,
  originFromUrl,
  archiveAttempt,
  outDirFromContext,
  extractXsrfToken,
  normalizeString,
}) {
  async function sendExactMinimalApiKeyOnlyJson(context, prefix, requestUrl, requestBody, timeoutMs) {
    if (!isGeminiApiKeyUrl(new URL(requestUrl))) {
      throw new Error("Gemini API key requests require an approved Google HTTPS endpoint");
    }
    const url = appendApiKeyQueryIfMissing(requestUrl, context.apiKey);
    const headers = {
      Accept: "application/json",
      "Content-Type": "application/json",
      "X-Goog-AuthUser": context.session.authUser,
      "x-goog-api-key": context.apiKey,
      Origin: context.pageOrigin,
      Referer: context.pageReferer,
      "User-Agent": DEFAULT_BROWSERLESS_USER_AGENT,
    };
    const requestRecord = {
      label: "exact_minimal_api_key_only",
      kind: "api_key_only_exact",
      method: "POST",
      url,
      headers,
      headersRedacted: redactHeaders(headers),
      body: requestBody,
    };
    const response = await fetch(url, {
      method: "POST",
      headers,
      body: JSON.stringify(requestBody),
      redirect: "manual",
      signal: AbortSignal.timeout(timeoutMs),
    });
    const responseRecord = await collectTextResponse(response);
    await archiveAttempt(outDirFromContext(context), prefix, requestRecord, responseRecord);
    return {
      ok: responseRecord.ok,
      request: requestRecord,
      response: responseRecord,
      responseJson: tryParseJson(responseRecord.text),
    };
  }

  async function sendJsonWithAuthAttempts(context, prefix, requestUrl, requestBody, timeoutMs) {
    requireGeminiSessionUrl(requestUrl);
    const attempts = buildAuthAttempts(requestUrl, context.apiKey);
    const results = [];
    for (let index = 0; index < attempts.length; index += 1) {
      const attempt = attempts[index];
      const url =
        attempt.apiKeyPlacement === "query"
          ? appendApiKeyQueryIfMissing(requestUrl, context.apiKey)
          : requestUrl;
      const headers = buildJsonHeaders({
        session: context.session,
        pageOrigin: context.pageOrigin,
        pageReferer: context.pageReferer,
        targetOrigin: originFromUrl(url) ?? context.pageOrigin,
        locale: context.locale,
        apiKey: context.apiKey,
        authMode: attempt,
        includeBody: true,
      });
      const requestRecord = {
        label: attempt.label,
        kind: attempt.kind,
        apiKeyPlacement: attempt.apiKeyPlacement,
        method: "POST",
        url,
        headers,
        body: requestBody,
        headersRedacted: redactHeaders(headers),
      };
      const response = await fetch(url, {
        method: "POST",
        headers,
        body: JSON.stringify(requestBody),
        redirect: "manual",
        signal: AbortSignal.timeout(timeoutMs),
      });
      const responseRecord = await collectTextResponse(response);
      context.session = mergeSetCookie(context.session, responseRecord.setCookie);
      results.push({
        request: requestRecord,
        response: responseRecord,
      });
      await archiveAttempt(outDirFromContext(context), `${prefix}.attempt-${String(index + 1).padStart(2, "0")}`, requestRecord, responseRecord);
      if (responseRecord.ok) {
        return {
          ok: true,
          url,
          attempt,
          request: requestRecord,
          response: responseRecord,
          responseJson: tryParseJson(responseRecord.text),
          attempts: results,
        };
      }
    }
    const last = results[results.length - 1];
    return {
      ok: false,
      request: last?.request ?? null,
      response: last?.response ?? null,
      responseJson: tryParseJson(last?.response?.text),
      attempts: results,
    };
  }

  async function sendJsonWithCustomAttempts(context, prefix, attempts, timeoutMs) {
    const results = [];
    for (let index = 0; index < attempts.length; index += 1) {
      const attempt = attempts[index];
      const target = requireGeminiSessionUrl(attempt.requestUrl);
      const key = attempt.includeApiKey !== false && isGeminiApiKeyUrl(target)
        ? normalizeString(context.apiKey) : null;
      const candidateKeys = key && attempt.includeSignedHeaders ? [null, key] : [key];
      for (const candidateKey of candidateKeys) {
        const apiKeyPlacements = candidateKey ? ["header", "query"] : ["none"];
        for (const apiKeyPlacement of apiKeyPlacements) {
          const url =
            candidateKey && apiKeyPlacement === "query"
              ? appendApiKeyQueryIfMissing(attempt.requestUrl, candidateKey)
              : attempt.requestUrl;
          const headers = buildJsonHeadersWithOptions({
            session: context.session,
            pageOrigin: context.pageOrigin,
            pageReferer: context.pageReferer,
            targetOrigin: originFromUrl(url) ?? context.pageOrigin,
            locale: context.locale,
            apiKey: candidateKey,
            apiKeyPlacement,
            includeSignedHeaders: attempt.includeSignedHeaders,
            preserveCrossOriginOrigin: attempt.preserveCrossOriginOrigin,
            preserveCrossOriginReferer: attempt.preserveCrossOriginReferer,
            signedOriginOverride: attempt.signedOriginOverride,
            refererOverride: attempt.refererOverride,
            includeBody: true,
          });
          const requestRecord = {
            label: attempt.label,
            kind: attempt.kind,
            requestVariant: attempt.requestVariant,
            apiKeyPlacement,
            apiKeyPresent: Boolean(candidateKey),
            method: "POST",
            url,
            headers,
            headersRedacted: redactHeaders(headers),
            body: attempt.requestBody,
          };
          const response = await fetch(url, {
            method: "POST",
            headers,
            body: JSON.stringify(attempt.requestBody),
            redirect: "manual",
            signal: AbortSignal.timeout(timeoutMs),
          });
          const responseRecord = await collectTextResponse(response);
          context.session = mergeSetCookie(context.session, responseRecord.setCookie);
          results.push({
            request: requestRecord,
            response: responseRecord,
          });
          await archiveAttempt(
            outDirFromContext(context),
            `${prefix}.attempt-${String(results.length).padStart(2, "0")}`,
            requestRecord,
            responseRecord,
          );
          const responseJson = tryParseJson(responseRecord.text);
          if (responseRecord.ok) {
            return {
              ok: true,
              request: requestRecord,
              response: responseRecord,
              responseJson,
              attempts: results,
            };
          }
        }
      }
    }
    const last = results[results.length - 1];
    return {
      ok: false,
      request: last?.request ?? null,
      response: last?.response ?? null,
      responseJson: tryParseJson(last?.response?.text),
      attempts: results,
    };
  }

  async function sendGetBytesWithAuthAttempts(context, prefix, requestUrl, timeoutMs) {
    // User-content hosts can serve signed asset URLs, not Gemini account sessions.
    const publicMedia = isGeminiPublicMediaUrl(requestUrl);
    if (!publicMedia) requireGeminiSessionUrl(requestUrl);
    const attempts = publicMedia
      ? [{ label: "public_media", kind: "public_media", apiKeyPlacement: "none" }]
      : buildAuthAttempts(requestUrl, context.apiKey);
    const results = [];
    for (let index = 0; index < attempts.length; index += 1) {
      const attempt = attempts[index];
      const url =
        attempt.apiKeyPlacement === "query"
          ? appendApiKeyQueryIfMissing(requestUrl, context.apiKey)
          : requestUrl;
      const headers = publicMedia ? {} : buildJsonHeaders({
        session: context.session,
        pageOrigin: context.pageOrigin,
        pageReferer: context.pageReferer,
        targetOrigin: originFromUrl(url) ?? context.pageOrigin,
        locale: context.locale,
        apiKey: context.apiKey,
        authMode: attempt,
        includeBody: false,
      });
      headers.accept = "*/*";
      delete headers["content-type"];
      const requestRecord = {
        label: attempt.label,
        kind: attempt.kind,
        apiKeyPlacement: attempt.apiKeyPlacement,
        method: "GET",
        url,
        headers,
        headersRedacted: redactHeaders(headers),
      };
      const response = await fetch(url, {
        method: "GET",
        headers,
        redirect: "manual",
        signal: AbortSignal.timeout(timeoutMs),
      });
      const responseRecord = await collectBytesResponse(response);
      if (!publicMedia) context.session = mergeSetCookie(context.session, responseRecord.setCookie);
      results.push({
        request: requestRecord,
        response: responseRecord,
      });
      await archiveAttempt(outDirFromContext(context), `${prefix}.attempt-${String(index + 1).padStart(2, "0")}`, requestRecord, responseRecord);
      if (responseRecord.ok) {
        return {
          ok: true,
          url,
          attempt,
          request: requestRecord,
          response: responseRecord,
          attempts: results,
        };
      }
    }
    const last = results[results.length - 1];
    return {
      ok: false,
      request: last?.request ?? null,
      response: last?.response ?? null,
      attempts: results,
    };
  }

  async function sendFormRequest(context, prefix, requestUrl, formBody, timeoutMs, allowXsrfRetry = true) {
    requireGeminiSessionUrl(requestUrl);
    let currentBody = formBody;
    let attemptIndex = 0;
    while (true) {
      attemptIndex += 1;
      const headers = buildFormHeaders({
        session: context.session,
        pageOrigin: context.pageOrigin,
        pageReferer: context.pageReferer,
        locale: context.locale,
      });
      const requestRecord = {
        method: "POST",
        url: requestUrl,
        headers,
        body: currentBody,
        headersRedacted: redactHeaders(headers),
      };
      const response = await fetch(requestUrl, {
        method: "POST",
        headers,
        body: currentBody,
        redirect: "manual",
        signal: AbortSignal.timeout(timeoutMs),
      });
      const responseRecord = await collectTextResponse(response);
      context.session = mergeSetCookie(context.session, responseRecord.setCookie);
      await archiveAttempt(outDirFromContext(context), `${prefix}.attempt-${String(attemptIndex).padStart(2, "0")}`, requestRecord, responseRecord);
      if (responseRecord.ok) {
        return {
          ok: true,
          request: requestRecord,
          response: responseRecord,
          responseJson: tryParseJson(responseRecord.text),
        };
      }
      if (allowXsrfRetry) {
        const xsrfToken = extractXsrfToken(responseRecord.text);
        if (xsrfToken && !currentBody.includes(`at=${encodeURIComponent(xsrfToken)}`)) {
          const params = new URLSearchParams(currentBody.endsWith("&") ? currentBody.slice(0, -1) : currentBody);
          params.set("at", xsrfToken);
          currentBody = `${params.toString()}&`;
          allowXsrfRetry = false;
          continue;
        }
      }
      return {
        ok: false,
        request: requestRecord,
        response: responseRecord,
        responseJson: tryParseJson(responseRecord.text),
      };
    }
  }

  async function sendGetJsonWithAuthAttempts(context, prefix, requestUrl, timeoutMs) {
    requireGeminiSessionUrl(requestUrl);
    const attempts = buildAuthAttempts(requestUrl, context.apiKey);
    const results = [];
    for (let index = 0; index < attempts.length; index += 1) {
      const attempt = attempts[index];
      const url =
        attempt.apiKeyPlacement === "query"
          ? appendApiKeyQueryIfMissing(requestUrl, context.apiKey)
          : requestUrl;
      const headers = buildJsonHeaders({
        session: context.session,
        pageOrigin: context.pageOrigin,
        pageReferer: context.pageReferer,
        targetOrigin: originFromUrl(url) ?? context.pageOrigin,
        locale: context.locale,
        apiKey: context.apiKey,
        authMode: attempt,
        includeBody: false,
      });
      headers.accept = "application/json";
      delete headers["content-type"];
      const requestRecord = {
        label: attempt.label,
        kind: attempt.kind,
        apiKeyPlacement: attempt.apiKeyPlacement,
        method: "GET",
        url,
        headers,
        headersRedacted: redactHeaders(headers),
      };
      const response = await fetch(url, {
        method: "GET",
        headers,
        redirect: "manual",
        signal: AbortSignal.timeout(timeoutMs),
      });
      const responseRecord = await collectTextResponse(response);
      context.session = mergeSetCookie(context.session, responseRecord.setCookie);
      results.push({
        request: requestRecord,
        response: responseRecord,
      });
      await archiveAttempt(outDirFromContext(context), `${prefix}.attempt-${String(index + 1).padStart(2, "0")}`, requestRecord, responseRecord);
      if (responseRecord.ok) {
        return {
          ok: true,
          request: requestRecord,
          response: responseRecord,
          responseJson: tryParseJson(responseRecord.text),
          attempts: results,
        };
      }
    }
    const last = results[results.length - 1];
    return {
      ok: false,
      request: last?.request ?? null,
      response: last?.response ?? null,
      responseJson: tryParseJson(last?.response?.text),
      attempts: results,
    };
  }

  return {
    sendExactMinimalApiKeyOnlyJson,
    sendJsonWithAuthAttempts,
    sendJsonWithCustomAttempts,
    sendGetBytesWithAuthAttempts,
    sendFormRequest,
    sendGetJsonWithAuthAttempts,
  };
}
