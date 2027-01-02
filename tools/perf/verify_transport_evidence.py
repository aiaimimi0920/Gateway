#!/usr/bin/env python3
"""Reconcile the published reference profile offline. Never contact an endpoint.

This checks internal consistency, not authenticity or production billing.
Re-run the benchmark programs to obtain independent transport measurements.
"""
import argparse
import json
from pathlib import Path
import re
import statistics


FIELDS = ("clientRequestWireBytes", "clientRequestDecodedBytes", "clientResponseWireBytes",
          "upstreamRequestWireBytes", "upstreamRequestDecodedBytes", "upstreamResponseWireBytes")
MODES = ("http", "http-zstd-upstream", "http-zstd-both", "ws-full", "ws-auto", "ws-delta",
         "ws-full-deflate", "ws-auto-deflate", "ws-delta-deflate")
PATHS = ("direct", "nginx")


def verify_sessions(data):
    rows = {(r["path"], r["turns"], r["mode"]): r for r in data["samples"]}
    assert len(rows) == len(data["samples"]) == 54 and data["repeats"] == 3
    fields = (*FIELDS, "requests", "attempts", "incremental", "automatic", "zstd", "responses",
              "settledMessages", "failed", "partial", "cancelled", "incomplete", "unmeasured", "errorPct")
    for turns in (10, 50, 100):
        for mode in MODES:
            direct, edge = (rows[path, turns, mode] for path in PATHS)
            for key in fields:
                assert direct[key] == edge[key], (turns, mode, key)
            assert edge["edge"]["handshakesOrPosts"] == (1 if mode.startswith("ws-") else turns)
            for sample in (direct, edge):
                assert all(sample[key] > 0 for key in FIELDS)
                assert all(sample[key] == turns for key in ("requests", "attempts", "responses", "settledMessages"))
                assert all(sample[key] == 0 for key in fields[-6:])
                assert sample["incremental"] == (turns-1 if mode.startswith(("ws-delta", "ws-auto")) else 0)
                assert sample["automatic"] == (turns-1 if mode.startswith("ws-auto") else 0)
                assert bool(sample["zstd"]) == mode.startswith("http-zstd")
                for side, field in (("client", "clientSavingsPct"), ("upstream", "upstreamCompressionPct")):
                    wire = sample[side+"RequestWireBytes"]
                    decoded = sample[side+"RequestDecodedBytes"]
                    assert sample[field] == round((1-wire/decoded)*100, 3)
                assert sample["incrementalPct"] == round(100*sample["incremental"]/turns, 3)
                assert sample["ttftMs"]["p50"] <= sample["ttftMs"]["p95"] <= sample["ttftMs"]["p99"]
                assert sample["gatewayPeakRssKiB"] > 0
                assert len(sample["perRunP95Ms"]) == data["repeats"]
        http, encoded, both, full, auto, delta, d_full, d_auto, d_delta = (
            rows["nginx", turns, mode] for mode in MODES)
        wire = "upstreamRequestWireBytes"
        for raw, coded, explicit in [(http, encoded, both), (full, auto, delta), (d_full, d_auto, d_delta)]:
            assert raw[wire] > coded[wire] == explicit[wire]
            assert raw["clientRequestWireBytes"] == coded["clientRequestWireBytes"] > explicit["clientRequestWireBytes"]
            for key in ("upstreamResponseWireBytes", "clientResponseWireBytes"):
                assert raw[key] == coded[key] == explicit[key]
        assert http[wire] == encoded["upstreamRequestDecodedBytes"] == both["upstreamRequestDecodedBytes"]
        assert delta[wire] == d_delta["upstreamRequestDecodedBytes"] == d_auto["upstreamRequestDecodedBytes"]
        print(f'{turns:3d} turns | HTTP → Zstd {http[wire]:,} → {encoded[wire]:,} B'
              f' ({1-encoded[wire]/http[wire]:.2%}) | WS → delta {full[wire]:,} → {delta[wire]:,} B'
              f' ({1-delta[wire]/full[wire]:.2%}) | {delta["incremental"]}/{turns} continuations')
    assert sum(r["requests"] for r in rows.values()) * data["repeats"] == data["verifiedRequests"]


def verify_uplink(data, sessions):
    base = {r["mode"]: r for r in sessions["samples"] if r["turns"] == 50 and r["path"] == "nginx"}
    expected = {(rate, mode) for rate in (0, 100, 20) for mode in MODES}
    assert data["repeats"] == 3 and data["turnInputBytes"] == sessions["turnInputBytes"]
    for row in data["samples"]:
        rate, mode = row["uploadMbps"], row["mode"]
        expected.remove((rate, mode))
        for field in (*FIELDS, "path", "turns", "incremental", "automatic", "zstd", "requests", "attempts",
                      "settledMessages", "failed", "incomplete", "partial", "cancelled", "unmeasured", "errorPct"):
            assert row[field] == base[mode][field], (field, rate, mode)
        assert row["relayUploadBytes"] > row["upstreamRequestWireBytes"]
        assert row["relayReturnBytes"] > row["upstreamResponseWireBytes"]
        assert row["relayConnections"] > 0
        if mode.startswith("ws-"):
            assert row["relayConnections"] == 1
        if rate:
            assert row["durationMs"]+1 >= row["upstreamRequestWireBytes"]*8/(rate*1000)
        assert 0 < row["ttftMs"]["p50"] <= row["ttftMs"]["p95"] <= row["ttftMs"]["p99"]
    assert not expected
    assert sum(r["requests"] for r in data["samples"])*data["repeats"] == data["verifiedRequests"]
    print(f'{data["verifiedRequests"]:,} requests with the upstream TCP relay, including unpaced controls.')


def verify_load(data, expected_repeats=5, *, historical=False):
    counted = 0
    encoded_lengths = {}
    pairs = {(s["mode"], s["historyTurns"]) for s in data["samples"]}
    assert len(pairs) == len(data["samples"]) and pairs
    for sample in data["samples"]:
        observations = sample["runs"]
        assert len(observations) == data["repeats"] == expected_repeats
        assert statistics.median(r["requestsPerSecond"] for r in observations) == sample["medianRequestsPerSecond"]
        for row in observations:
            n = row["requests"]
            assert row["errorPct"] == 0 and n == row["edge"]["handshakesOrPosts"] == data["requestsPerRun"]
            assert row["mode"] == sample["mode"]
            if not historical:
                # Only the stock binary may show the known background first-write collision.
                allowed = row["pgCredentialStateConflicts"] if row["mode"] == "stock" else 0
                assert row["pgDeadlocks"] == 0 and row["pgErrors"] == allowed
                assert row["pgCredentialStateConflicts"] == allowed >= 0
            length = row["clientRequestDecodedBytes"]
            assert length == sample["jsonBytes"] * n == row["upstreamRequestDecodedBytes"]
            assert row["upstreamResponseWireBytes"] == row["clientResponseWireBytes"] > 0
            for key, compressed in (("clientRequestWireBytes", row["mode"] == "zstd-both"),
                                    ("upstreamRequestWireBytes", row["zstd"] > 0)):
                assert 0 < row[key] <= length and (row[key] < length) == compressed
            assert 0 <= row["zstd"] <= n and row["gatewayPeakRssKiB"] > 0
            if sample["jsonBytes"] < 16384 or not row["mode"].startswith("zstd"):
                assert row["zstd"] == 0
            else:
                # All requests in this probe carry the same JSON. An encoder
                # bypass must contribute one complete, uncompressed entity.
                coded = row["zstd"]
                assert 0 < coded <= n and row["compressionUs"] > 0
                plain = (n-coded) * sample["jsonBytes"]
                packed, remainder = divmod(row["upstreamRequestWireBytes"]-plain, coded)
                assert remainder == 0 and 0 < packed < sample["jsonBytes"]
                assert packed == encoded_lengths.setdefault(sample["jsonBytes"], packed)
            if "diagnostic" in row:
                details = row["diagnostic"]
                assert details["auditInserts"] == n + data["warmupPerRun"]
                assert details["auditUpdates"] >= details["auditInserts"]
                assert details["measuredClusterWalBytes"] > 0
                assert details["meanStageUs"]["async_finalize"] > 0
            counted += n
    assert counted == data["verifiedRequests"]
    assert data.get("untimedWarmupRequests", 0) == len(data["samples"]) * data["repeats"] * data.get("warmupPerRun", 0)
    return counted


def verify_comparisons(reports):
    matrices = {
        "pressure": (128, 0, (1, 140)),
        "small": (256, 0, (1,)),
        "repeat": (256, 0, (140,)),
        "warm": (256, 64, (1, 140)),
        "diagnostic": (256, 64, (1, 140)),
        "merge": (128, 0, (140,)),
        "prior-warm": (256, 64, (1, 140)),
    }
    for name, (count, warmup, histories) in matrices.items():
        report = reports[name]
        assert report["concurrency"] == 8 and report["requestsPerRun"] == count
        assert report.get("warmupPerRun", 0) == warmup
        modes = ["stock", "metered"]
        if name != "diagnostic":
            modes.extend(["zstd-upstream", "zstd-both"])
        expected = {(h, m) for h in histories for m in modes}
        for sample in report["samples"]:
            history = sample["historyTurns"]
            expected.remove((history, sample["mode"]))
            assert sample["jsonBytes"] == {1: 4406, 140: 614554}[history]
            assert all(("diagnostic" in r) == (name == "diagnostic") for r in sample["runs"])
        assert not expected


def verify_capacity(data):
    assert (data["concurrency"], data["requestsPerRun"], data["warmupPerRun"]) == (8, 128, 64)
    assert (data["path"], data["storage"]) == ("nginx", "PostgreSQL + Redis")
    assert data["verifiedRequests"] == 4608 and data["untimedWarmupRequests"] == 2304
    assert len(data["samples"]) == 12
    for speed in (0, 400, 100, 20):
        samples = [s for s in data["samples"] if s["uploadMbps"] == speed]
        assert [s["mode"] for s in samples] == ["stock", "metered", "zstd-upstream"]
        rows = [r for s in samples for r in s["runs"]]
        assert all(s["historyTurns"] == 140 and s["jsonBytes"] == 614554 for s in samples)
        assert len({r["clientRequestWireBytes"] for r in rows}) == 1
        assert len({r["clientResponseWireBytes"] for r in rows}) == 1
        for r in rows:
            assert r["relayUploadBytes"] > r["upstreamRequestWireBytes"] > 0
            assert r["relayReturnBytes"] > r["upstreamResponseWireBytes"] > 0
            assert 0 <= r["newConnections"] <= r["relayConnections"] > 0
            if speed:
                assert r["durationMs"]+2 >= r["relayUploadBytes"]*8/(speed*1000)
        group = dict(data, samples=samples, verifiedRequests=1152, untimedWarmupRequests=576)
        verify_load(group, expected_repeats=3)
    print("4,608 timed requests over a shared upload, 2,304 settled warmups excluded from timing.")


def verify_interruption(data, warm):
    for key in ("baselineSha256", "path", "storage", "concurrency",
                "requestsPerRun", "repeats", "warmupPerRun"):
        assert data[key] == warm[key]
    assert data["plannedRuns"] == len(warm["samples"]) * warm["repeats"]
    assert data["historyTurns"] == 1 and data["jsonBytes"] == 4406
    assert not data["includedInComparison"]
    modes = ["stock", "metered", "zstd-upstream", "zstd-both"]
    prefix = data["completedRuns"]
    assert [r["mode"] for r in prefix] == modes + modes[::-1] + modes[:2]
    assert all(r["round"] == i//4 + 1 and not r["zstd"] for i, r in enumerate(prefix))
    stopped = data["stopped"]
    assert (stopped["round"], stopped["mode"], stopped["phase"]) == (3, modes[2], "warmup")
    assert stopped["observedHttpStatus"] == 500 and stopped["observedCount"] == 1
    assert not stopped["inFlightOutcomesKnown"] and not stopped["replayed"]
    print("Separate aborted warmup with HTTP 500 preserved. No error rate inferred for incomplete work.")


def verify_startup(data):
    assert data["warmupPerRun"] == 64 and data["concurrency"] == data["requestsPerRun"] == 8
    expected = {"stock", "metered", "zstd-upstream", "zstd-both"}
    for row in data["samples"]:
        expected.remove(row["mode"])
        assert row["historyTurns"] == 1 and row["jsonBytes"] == 4406
    assert not expected
    counted = verify_load(data, expected_repeats=32, historical=True)
    assert counted + data["untimedWarmupRequests"] == 9216
    print("Before fixes: 128 independent starts, 9,216 requests including warmup, separate from pressure results.")


def verify_contention(reports):
    history = reports["contention-before"]
    assert history["jsonBytes"] == 4406 and not history["includedInComparison"]
    events = history["preLockFix"]
    assert len(events) == 7 and sum(r["mode"] == "stock" for r in events) == 2
    for row in events:
        assert row["status"] == 500 and row["originZstd"] == 0
        assert row["pgDeadlocks"] == row["proxy5xx"] == row["forwarded5xx"] == 1
        if row.get("exactBalanceLockAndAuditQueryVerified"):
            assert row["checkedQueries"] == ["accessKeyRowForUpdate", "auditInsert"]
    assert any(r.get("exactBalanceLockAndAuditQueryVerified") and r["mode"] == "stock" for r in events)
    secondary = history["parentLockOnly"]["secondaryChecks"]
    assert any(r.get("pgCause") == "duplicate key value" and r["pgErrors"] == 1 and
               r["table"] == "gateway_provider_credential_model_states" and
               r["settledAudits"] == 320 and not r["pgDeadlocks"] for r in secondary)
    for concurrency in (16, 32, 8):
        test = reports["restarts" if concurrency == 8 else f"contention-{concurrency}"]
        repeats, n = (32, 8) if concurrency == 8 else (5, 256)
        assert test["concurrency"] == concurrency and test["warmupPerRun"] == 64
        assert test["requestsPerRun"] == n and test["path"] == history["path"] == "nginx"
        assert {r["mode"] for r in test["samples"]} == {"metered", "zstd-upstream", "zstd-both"}
        assert len(test["samples"]) == 3
        assert all(r["historyTurns"] == 1 and r["jsonBytes"] == history["jsonBytes"] for r in test["samples"])
        count = verify_load(test, expected_repeats=repeats) + test["untimedWarmupRequests"]
        assert count == (n+64)*repeats*3
        print(f"Candidate concurrency {concurrency}: {count:,} requests including warmup, no PG errors.")


def verify_reservations(data):
    assert data["storage"] == "PostgreSQL + Redis" and data["path"] == "nginx"
    for key in ("stock", "candidate"):
        row = data[key]
        assert row["pgErrors"] == 0
        assert row["foreignKey"] == dict(blockedByForeignKey=key == "stock", completedOnce=True, debits=1)
    assert data["stock"]["originCalls"] == data["stock"]["httpOriginCalls"] == 1
    assert row["revocation"] == dict(status=401, originSends=0, remaining=1)
    assert row["rotation"] == dict(rotationWaited=True, previousKeyStatus=401, copiedRemaining=1,
                                   finalRemaining=0, originSends=2)
    assert row["quotaRace"] == dict(attempts=32, accepted=1, denied=31, originSends=1, remaining=0)
    assert row["settlement"] == dict(tokenCalls=16, chargedTokens=432, syntheticCashCalls=16,
                                     chargedMicros=496, pending=0, settledReceipts=16)
    assert row["cashHistory"] == dict(fullHistory=2, automatic=0, explicitRefused=400, chargedMicros=62)
    assert row["originCalls"] == 38 and row["httpOriginCalls"] == 36
    guarded = data["guardedPostgres"]
    assert guarded["repeats"] == 3 and not guarded["pgErrors"]
    assert guarded["concurrentFailureWriters"] == guarded["concurrentRecoveryWriters"] == 16
    assert guarded["name"].endswith("::postgres_cooldown_writer_reader_and_candidate_contract")
    assert len(data["accessTests"]) == 3
    assert {s.split("::")[-1] for s in data["accessTests"]} == {
        "normal_projection_excludes_cross_project_bundle_bindings",
        "rotation_preserves_balances_memberships_and_projection_versions",
        "rotation_rolls_back_revoke_when_relationship_copy_fails"}
    print("Reservation, rotation, quota, cash and guarded PostgreSQL concurrency checks agree.")


def verify_context(data):
    assert (data["users"], data["turnsPerUser"], data["verifiedRequests"]) == (2, 100, 2000)
    assert data["sameSessionHeaders"] and data["opaqueResponseIds"] and data["multiDeltaReplies"]
    assert data["fullTurnsOneBased"] == [1, 36, 61, 77]
    assert len({s["contextChainSha256"] for s in data["samples"]}) == 1
    assert re.fullmatch("[0-9a-f]{64}", data["samples"][0]["contextChainSha256"])
    expected = {(path, mode) for path in PATHS for mode in ("http", "http-zstd-upstream", "ws-full", "ws-auto", "ws-delta")}
    grouped = {}
    for sample in data["samples"]:
        path, mode = sample["path"], sample["mode"]
        expected.remove((path, mode))
        assert all(sample[k] == 200 for k in ("requests", "attempts", "responses",
                                                "verifiedContexts", "verifiedAuditOwners"))
        assert all(sample[k] == 0 for k in ("incomplete", "failed", "partial", "cancelled", "unmeasured", "errorPct"))
        assert sample["incremental"] == (192 if mode in ("ws-auto", "ws-delta") else 0)
        assert sample["automatic"] == (192 if mode == "ws-auto" else 0)
        assert sample["gatewayEgressBytes"] == sample["upstreamRequestWireBytes"] + sample["clientResponseWireBytes"]
        if path == "nginx":
            assert sample["edge"]["handshakesOrPosts"] == (2 if mode.startswith("ws-") else 200)
        else:
            assert sample["edge"] is None
        assert sample["zstd"] == (194 if mode == "http-zstd-upstream" else 0)
        values = tuple(sample[k] for k in (*FIELDS, "zstd", "gatewayEgressBytes"))
        assert values == grouped.setdefault(mode, values)
    assert not expected
    for field in ("upstreamResponseWireBytes", "clientResponseWireBytes"):
        assert len({r[field] for r in data["samples"] if r["mode"].startswith("ws-")}) == 1
        assert len({r[field] for r in data["samples"] if r["mode"].startswith("http")}) == 1
    assert grouped["ws-delta"][-1] == grouped["ws-auto"][-1] < grouped["ws-full"][-1]
    assert grouped["http-zstd-upstream"][-1] < grouped["http"][-1]
    print("2,000 interleaved turns verified against the complete model-visible input and audit owners.")


def verify_contract(checks, reload):
    limits = checks["limits"]
    assert (limits["concurrentWs"], limits["socket201Status"], limits["reopen"]) == (200, 429, True)
    assert (limits["ratePerMinute"], limits["burst"], limits["rateRecovery"]) == (2000, 333, True)
    assert limits["createsOnOneHandshake"] > 1
    assert 0 < limits["edge429"] < limits["burstRequests"]
    decoder = checks["decoderCapacity"]
    assert decoder["cancelReleasedCapacity"] and decoder["identityUnaffected"]
    assert decoder["overCapacity"] == 503 and decoder["abortedOriginSends"] == 0
    assert all(checks["originTls"].values())
    buffering = checks["buffering"]
    assert {(r["buffered"], r["chunked"]) for r in buffering} == {(a, b) for a in range(2) for b in range(2)}
    assert all(r["decoded"] > r["packed"] > 0 and r["requests"] == 5 for r in buffering)
    for path in PATHS:
        c = checks[path]
        assert all(v for v in c.values() if isinstance(v, bool))
        assert all(c[k] for k in (
            "userAndKeyIsolation", "reauthorization", "conflictingAndDuplicateIdsRejected",
            "modelSwitchBlocked", "providerSwitchBlocked", "sameRouteCredentialRotationBlocked",
            "freshConnectionUsesNewKey", "checksumAndOversizedWindowRejected", "independentLimits",
            "wsNoReplay", "wsCancellation", "automaticOffPreservesFull", "explicitDeltaStillWorks",
        ))
        assert c["compactFullWindowRestored"] and c["compactOldParentRefused"]
        assert c["compactNewExplicitDelta"] and c["compactWindowNeverAutoReduced"]
        assert c["newApiAliasScopePreserved"] and c["newApiAliasOriginCalls"] == (4 if path == "direct" else 0)
        assert c["largeCreateAndCompact"]["status"] == 200 and c["over128MiBStatus"] == 413
        assert c["largeCreateAndCompact"]["bytes"] > 50*1024*1024
        assert 0 < c["largeCreateAndCompact"]["packed"] < c["largeCreateAndCompact"]["bytes"]
        assert c["largeCreateAndCompact"] == checks["direct"]["largeCreateAndCompact"]
        assert c["singleSubmission"]["streamOutcomes"] == [
            ["failed", "interrupted"], ["failed", "interrupted"], ["cancelled", "cancelled"]]
        assert c["idleSse"]["earlyDelta"] and c["idleSse"]["terminal"]
        retry = c["twoProviders"]["limited"]
        assert retry["statuses"] == [429, 200] and retry["originUpload"] == retry["clientUpload"]*2
        assert retry["attempts"] == 2 and retry["settledMessages"] == retry["clientRequests"] == 1
        assert all(v["alternateSends"] == 0 for k, v in c["twoProviders"].items() if k != "limited")
        for case, status in (("unsupported", 415), ("redirect", 307), ("server_error", 500),
                             ("eof", 502), ("malformed_200", 500), ("early_sse", 502),
                             ("empty_sse", 500), ("stall", 503)):
            assert c["twoProviders"][case]["clientStatus"] == status
        conflict = c["twoProviders"]["sse_conflict"]
        assert conflict["audit"] == "failed" and conflict["failureDelivered"] and conflict["suffixSuppressed"]
        assert c["twoProviders"]["stall"]["deliveryUncertain"]
        ws = checks["quietWebSocket"][path]
        assert ws["durationMs"] > 360000 and len(ws["pingMs"]) == 3 and ws["continued"]
        assert ws["pong"] and ws["controlFramesExcluded"] and ws["originConnections"] == 1
        slow, idle, sse = (checks[key][path] for key in ("slowUpload", "idleWebSocket", "quietSse"))
        assert slow["timedOutOriginSends"] == 0 and slow["subsequentZstd"] == 200
        assert idle["staleRejected"] and idle["newFullContext"] and idle["nextTurnIdleMs"] >= 299000
        assert sse["terminal"] and sse["durationMs"] > 360000 and sse["keepalives"] > 0
        assert sse["heartbeatBytes"] == sse["keepalives"] * c["idleSse"]["keepaliveBytes"]
    assert checks["nginx"]["chatOver32MiBStatus"] == 413
    assert checks["slowUpload"]["direct"]["status"] == 408
    assert all(r["syntax"] and r["checked"] == 44 for r in reload["syntaxAndEffective"])
    missing = ["/v1/responses postEncoding", "/v1/responses/compact postEncoding"]
    assert [r["missing"] for r in reload["syntaxAndEffective"]] == [missing, [], missing]
    assert reload["oneMaster"] and reload["originCreatesOrCompacts"] == 12
    assert all(r["upstreamOnlyZstd"] and r["compactIdentity"] for r in reload["authenticated"])
    for key in ("zstdCreate", "zstdCompact"):
        assert [row[key] for row in reload["authenticated"]] == [400, 200, 400]
    for stage in reload["reloads"]:
        assert stage["activeSseCompleted"] and stage["activeWsContinued"] and stage["sameUpstreamSocket"]
        assert stage["noReplay"]
    for api in ("/v1/responses", "/v1/responses/compact"):
        assert reload["reloads"][0]["anonymous"][api] == {"plain": 401, "zstd": 401}
    for statuses in [reload["initialAnonymous"], *(r["anonymous"] for r in reload["reloads"])]:
        assert statuses["privatePathsClosed"]
        assert all(statuses[k] in (401, 403) for k in ("responsesUpgrade", "realtime", "bidiAlpha", "bidiBeta"))


def verify_compat(data):
    assert data["sameUpstreamRequestAndReply"] and data["sameSseAndResponsesBytes"]
    assert data["sameHeaderNamesAndStableOrder"] and data["sameAcceptEncoding"]
    assert data["sameChatAndMessagesExceptRelayUuidAndTimestamp"] and data["prepaidSettled"]
    rows = data["checks"]["direct"]
    assert rows == data["checks"]["nginx"]
    lengths = {}
    expected = {(path, stream, encoding, chunked)
                for path in ("/v1/chat/completions", "/v1/messages") for stream in (False, True)
                for encoding in ("identity", "gzip", "deflate", "br", "zstd") for chunked in (False, True)}
    expected.add(("/v1/responses", False, "identity", False))
    for row in rows:
        expected.remove((row["path"], row["stream"], row["responseEncoding"], row["chunked"]))
        assert row["wireReceived"] == row["originSent"] > 0 and not row["wireUnknown"]
        assert (row["wireReceived"] == row["upstreamObserved"]) == (row["responseEncoding"] == "identity")
        assert row["upstreamEncoding"] == "identity"
        # Distinct IDs can change compressed sizes. Only the decoded and
        # downstream lengths are shared between the two transfer modes.
        pair = row["path"], row["stream"], row["responseEncoding"]
        counts = row["upstreamObserved"], row["clientDownload"]
        assert counts == lengths.setdefault(pair, counts)
    assert not expected


def verify_storage(reports):
    storage = reports["storage"]
    assert storage["completed"] == storage["originCalls"]
    assert all(v for v in storage.values() if isinstance(v, bool))
    assert storage["offlineRedisReport"] and storage["cacheFlushRecovery"] and storage["restartWithStaleYaml"]
    assert all(storage["gracefulDrain"].values()) and storage["monthlySummary"]["allSixTotalsMatched"]
    m = storage["monthlySummary"]
    assert m["legacyRowsWithoutCounters"] == 1 and m["syntheticMeasuredRows"] == 52041
    assert m["highCardinalityCap"] == 2048 and m["truncationVisible"]
    legacy = reports["legacy"]
    assert legacy["totalsPreservedAfterRestartAndCacheFlush"] and legacy["yamlUnchanged"]
    assert legacy["sqlThrough"] == 12 and not legacy["runtimeSchemaCreation"]
    assert legacy["authorized"] == 200 and legacy["ungranted"] == 403
    rollback = reports["rollback"]
    assert rollback["activeFlagsRemovedBeforeDowngrade"] and rollback["yamlUnchangedByTraffic"]
    assert rollback["calls"] == rollback["legacyAudits"] + rollback["meteredAudits"]
    assert rollback["oldAuditRowsPreserved"] and rollback["sameAccessKeyAndSelectedCredential"]
    assert rollback["bothExplicitExportsMatchPostgresDigest"]
    assert rollback["binaryChanges"] == ["stock", "candidate", "stock", "candidate"]
    verify_compat(reports["compat"])
    assert reports["web"]["postgres"]["embeddedUi"]["publicUiAndReportClosed"]
    for key in ("postgres", "sqlite"):
        for name in ("writes-before", "writes", "web"):
            db = reports[name][key]
            assert db["total"] == db["unique"] == db["merged"]+db["separate"] == db["json"]+db["sse"]+db["ws"]
            assert db["allFourDirectionsMatched"] and all(db["separateRaceCase"].values())


def verify_regression_list(directory, reports):
    results = json.loads((directory / "responses-regression-tests.json").read_bytes())
    assert re.fullmatch("[0-9a-f]{40}", results["sourceBase"])
    binaries = results["localBuildSha256"]
    assert binaries["runtime"] == reports["sessions"]["gatewaySha256"]
    assert binaries["web"] == reports["web"]["gatewaySha256"]
    assert binaries["baseline"] == reports["rollback"]["baselineSha256"]
    assert len(set(binaries.values())) == 6 and not results["productionDeployment"] and not results["paidCalls"]
    for group in ("rustUnit", "rustIntegration", "cpaResponses"):
        tests = results[group]
        assert 0 < tests["passed"] == len(tests["names"]) == len(set(tests["names"]))
        assert re.fullmatch("[0-9a-f]{64}", binaries[group])
    extra = results["additionalGuardedTests"]
    checks = reports["reservations"]
    assert extra["notInPrimaryCounts"] and extra["referenceRepeats"] == checks["guardedPostgres"]["repeats"]
    assert extra["rustUnit"] == checks["accessTests"] and extra["rustIntegration"] == [checks["guardedPostgres"]["name"]]
    for group in ("rustUnit", "rustIntegration"):
        assert set(extra[group]).isdisjoint(results[group]["names"])
    assert isinstance(results["rustUnit"]["fullLibraryCompiled"], bool)
    check = results["rustUnit"]["fullSourceCheck"]
    assert check["exitCode"] == 0 and not check["linked"]
    assert check["registeredTestsExcluded"] == 0
    assert check["changedRootSourceFiles"] == check["changedRootSourceFilesCovered"] > 0
    assert check["rustPaths"] >= check["distinctRustFiles"] >= check["changedRootSourceFiles"]
    assert check["elapsedSeconds"] > 0 and check["peakRssKiB"] > 0
    assert check["warnings"] >= check["warningsLocatedInChangedSource"] >= 0
    desktop = results["desktopWeb"]
    assert desktop["typecheck"] and desktop["build"] and desktop["passed"] > 0
    deployment = results["deployment"]
    assert deployment["nginxTlsProxySmoke"] and deployment["rawHeaderTests"]
    print(f'Documented checks: {results["rustUnit"]["passed"]} focused Rust unit, '
          f'{results["rustIntegration"]["passed"]} integration, {results["cpaResponses"]["passed"]} CPA, '
          f'{desktop["passed"]} console, {len(deployment["unitTests"])} deployment.')
    print(f'Unfiltered lib-test type check covered {check["distinctRustFiles"]:,} distinct Rust files. '
          'This check did not link or execute tests.')


def main():
    if not __debug__:
        raise RuntimeError("Run without -O to enable verification")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, default=Path(__file__).resolve().parents[2]/"docs/benchmarks")
    args = parser.parse_args()
    prefix = "responses-transport-"
    reports = {p.stem.removeprefix(prefix): json.loads(p.read_bytes()) for p in args.directory.glob(prefix+"*.json")}
    current = reports["sessions"]["gatewaySha256"]
    old = reports["rollback"]["baselineSha256"]
    previous = reports["contention-before"]["gatewaySha256"]
    assert current != old and re.fullmatch("[0-9a-f]{64}", current)
    assert previous not in (current, old) and re.fullmatch("[0-9a-f]{64}", previous)
    for name, data in reports.items():
        if name in ("startup", "interrupted", "merge", "contention-before"):
            assert data["gatewaySha256"] == previous, name
        elif name not in ("web", "codec", "writes-before", "prior-warm"):
            assert data["gatewaySha256"] == current, name
        else:
            assert re.fullmatch("[0-9a-f]{64}", data["gatewaySha256"]), name
            assert data["gatewaySha256"] not in (current, old), name
        if "baselineSha256" in data:
            expected = reports["writes-before"]["gatewaySha256"] if name == "merge" else old
            assert data["baselineSha256"] == expected, name
    verify_sessions(reports["sessions"])
    verify_uplink(reports["uplink"], reports["sessions"])
    verify_contract(reports["checks"]["checks"], reports["reload"]["checks"])
    standalone = reports["standalone"]["checks"]
    repeated = {**reports["checks"]["checks"], **standalone}
    verify_contract(repeated, reports["reload"]["checks"])
    for path in PATHS:
        assert standalone[path]["twoProviders"]["limited"] == reports["checks"]["checks"][path]["twoProviders"]["limited"]
    verify_storage(reports)
    verify_regression_list(args.directory, reports)
    verify_comparisons(reports)
    verify_capacity(reports["capacity"])
    verify_load(reports["merge"], historical=True)
    verify_load(reports["diagnostic"])
    verify_interruption(reports["interrupted"], reports["warm"])
    verify_startup(reports["startup"])
    verify_contention(reports)
    verify_reservations(reports["reservations"])
    verify_context(reports["context"])
    # Separate historical comparison, not included in the candidate's totals.
    prior = reports["prior-warm"]
    assert verify_load(prior, historical=True) == reports["warm"]["verifiedRequests"]
    for key in ("requestsPerRun", "warmupPerRun", "repeats", "concurrency"):
        assert prior[key] == reports["warm"][key]
    assert [(s["mode"], s["jsonBytes"]) for s in prior["samples"]] == [
        (s["mode"], s["jsonBytes"]) for s in reports["warm"]["samples"]]
    total = sum(verify_load(reports[k]) for k in ("pressure", "small", "repeat", "warm"))
    print(f'{reports["sessions"]["verifiedRequests"]:,} session requests, {total:,} timed pressure requests.')
    print('Reference reports agree. No live traffic or billing information is tested.')


if __name__ == "__main__":
    main()
