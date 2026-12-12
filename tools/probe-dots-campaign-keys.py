"""Private temporary-key lifecycle; recover ambiguous creates by a unique local label."""
import datetime
import pathlib
import secrets
import sqlite3


def new_label():
    return 'Dots isolated campaign ' + secrets.token_hex(16)


def create(probe, control, label):
    return probe.json_request(
        control['base'], '/v1/internal/gateway/access/keys', control['admin'], {
            'ownerType': 'user', 'ownerId': 'local', 'resolvedProjectId': 'local',
            'resolvedTenantId': 'local', 'keyKind': 'normal', 'publicKeyPrefix': 'ng',
            'displayName': label,
            'expiresAt': (datetime.datetime.now(datetime.timezone.utc) +
                          datetime.timedelta(hours=1)).isoformat(),
            'metadata': {'providerIds': ['dots'], 'models': ['gpt-6-astra', 'gpt-6.2-sol'],
                         'scopes': ['responses', 'chat.completions']}})


def selected(control, labels):
    uri = (pathlib.Path(control['data']) / 'local/state/runtime.sqlite3').as_uri() + '?mode=ro'
    db = sqlite3.connect(uri, uri=True)
    try:
        if not labels:
            return []
        placeholders = ','.join('?' for _ in labels)
        rows = db.execute(
            "SELECT json_extract(payload,'$.id'), json_extract(payload,'$.displayName'), "
            "json_extract(payload,'$.status') FROM local_access_keys "
            f"WHERE json_extract(payload,'$.displayName') IN ({placeholders})", labels)
        return [dict(zip(('id', 'displayName', 'status'), row)) for row in rows]
    finally:
        db.close()


def revoke(probe, control, labels):
    rows = selected(control, labels)
    # Missing or ambiguous creation must never become all([]) == True.
    complete = len(rows) == len(labels) and len({row['displayName'] for row in rows}) == len(labels)
    for row in rows:
        if row.get('status') == 'revoked':
            continue
        try:
            probe.json_request(control['base'], '/v1/internal/gateway/access/keys/' + row['id'] + '/revoke',
                               control['admin'], {'reason': 'Isolated Dots campaign finished'})
        except Exception:
            # Continue cleaning remaining keys; the readback decides ambiguous responses.
            pass
    final = selected(control, labels)
    return (complete and {row['id'] for row in final} == {row['id'] for row in rows}
            and len(final) == len(rows) and all(row.get('status') == 'revoked' for row in final))
