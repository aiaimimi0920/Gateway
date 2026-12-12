"""Opt-in Dots independent-head, simultaneous continuation and stale-head probe."""
from concurrent.futures import ThreadPoolExecutor
import importlib.util
import pathlib
import secrets
import threading

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('replay', ROOT / 'tools/probe-dots-reasoning.py')
replay = importlib.util.module_from_spec(spec)
spec.loader.exec_module(replay)


def round_trip(base, token, body, stage):
    records = []
    value, record = replay.request(base, token, body, records, stage)
    return value, record


def remember(model, marker, stream):
    return {'model': model, 'stream': stream, 'input': [
        {'role': 'user', 'content': (
            'Remember this test marker for later turns. Reply with exactly the marker, '
            'without quotes or other text: ' + marker)},
    ]}


def followup(model, response, stream):
    return {'model': model, 'stream': stream, 'previous_response_id': response['id'],
            'input': [{'role': 'user', 'content': (
                'Repeat the test marker from this conversation exactly. Do not use any tools.')}]}


def mark(value, record, marker):
    record['markerMatched'] = replay.text(value).strip() == marker
    record['passed'] &= record['markerMatched']
    return record['passed']


def checks(base, token, calls, model='gpt-6-astra'):
    # Bounded to seven requests; only two calls may be in flight, with no automatic retry.
    markers = ['DOTS_RACE_' + secrets.token_hex(8) for _ in range(2)]
    with ThreadPoolExecutor(max_workers=2) as pool:
        futures = [pool.submit(round_trip, base, token, remember(model, marker, bool(index)),
                               f'independent_{index}')
                   for index, marker in enumerate(markers)]
        heads = [future.result() for future in futures]
        for index, (value, record) in enumerate(heads):
            mark(value, record, markers[index])
            calls.append(record)
        if not all(record['passed'] for _, record in heads):
            return
        if heads[0][0]['id'] == heads[1][0]['id']:
            calls[-1]['passed'] = False
            return
        barrier = threading.Barrier(2)

        def claim(index):
            body = followup(model, heads[0][0], bool(index))
            barrier.wait(timeout=10)
            return round_trip(base, token, body, f'racing_claim_{index}')

        racing = [pool.submit(claim, index) for index in range(2)]
        results = [future.result() for future in racing]
    winners = [value for value, record in results if record['passed']]
    losers = [record for _, record in results if
              record['httpStatus'] == 409 and record['transportComplete']
              and record['errorCode'] == 'dots_continuation_missing']
    valid_race = len(winners) == len(losers) == 1
    for value, record in results:
        if record in losers:
            record.update(expectedError='dots_continuation_missing', passed=valid_race,
                          racingClaim=True)
        else:
            record['passed'] &= valid_race
            mark(value, record, markers[0])
        calls.append(record)
    if not valid_race or not all(record['passed'] for _, record in results):
        return
    stale = followup(model, heads[0][0], False)
    _, record = replay.request(base, token, stale, calls, 'stale_head',
                               'dots_continuation_missing')
    if not record['passed']:
        return
    for stage, head, marker in [
        ('winner_next_turn', winners[0], markers[0]),
        ('independent_next_turn', heads[1][0], markers[1]),
    ]:
        value, record = replay.request(base, token, followup(model, head, True), calls, stage)
        if not mark(value, record, marker):
            return


def complete(calls):
    return [call['stage'] for call in calls] == [
        'independent_0', 'independent_1', 'racing_claim_0', 'racing_claim_1',
        'stale_head', 'winner_next_turn', 'independent_next_turn',
    ] and sum(bool(call.get('racingClaim')) for call in calls) == 1


def audit_check(row, call, credential_id):
    if not call.get('racingClaim') or row['routeAttemptCount'] == 0:
        return replay.audit_check(row, call, credential_id)
    # Both requests can pin before either claims the cached head. The loser then
    # records one local adapter attempt, but cannot open a second cloud turn.
    return (
        row['status'] == 'failed' and row['routeAttemptCount'] == 1
        and row['attemptedProviderIds'] == ['dots'] and row['providerAccountId'] == 'dots'
        and row['realCredentialRef'] == credential_id
        and row['requestedModel'] == row['resolvedModel'] == call['model']
        and row['stream'] is call['stream'] and row['endpointKind'] == 'responses'
        and row['upstreamStatus'] == 409
        and row['errorCode'] == call['expectedError'] == 'dots_continuation_missing'
    )


if __name__ == '__main__':
    replay.main(run_checks=checks, result_check=complete, check_audit=audit_check)
