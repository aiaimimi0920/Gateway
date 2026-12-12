"""Finite extended campaign plan, with exact per-scenario completion and audit contracts."""
from functools import partial
import importlib.util
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


depth = load('probe-dots-session-depth')
controls = load('probe-dots-controls')
cancellation = load('probe-dots-cancellation')
media = load('probe-dots-media')
lifecycle = load('probe-dots-lifecycle')


def plan(control, other_key, rounds):
    jobs = [
        ('history', depth.depth, depth.DEPTH, depth.audit_check),
        ('identity', partial(depth.identities, other_key=other_key), depth.IDENTITIES, depth.audit_check),
        ('batch', depth.batch, depth.BATCH, depth.audit_check),
        ('delegation', depth.delegation, depth.DELEGATION, depth.audit_check),
        ('schema', controls.structured, ['schema_chat', 'schema_responses'], controls.audit_check),
        ('usage', controls.usage, ['usage_True', 'usage_False', 'usage_None', 'usage_nonstream_rejected'], controls.audit_check),
        ('cancel', partial(cancellation.checks, data=pathlib.Path(control['data'])),
         ['cancel_created', 'cancelled_head_rejected', 'cancel_fresh_recovery'], cancellation.audit_check),
        ('media', media.checks, media.STAGES, controls.audit_check),
        ('lifecycle', lifecycle.checks, lifecycle.STAGES, lifecycle.audit_check),
        ('unbound-media', media.unbound_history, media.UNBOUND_STAGES, controls.audit_check),
    ]
    return [(f'round-{i}-{model}-{name}', model, name, {
        'run_checks': checks, 'result_check': partial(depth.stages, expected=stages),
        'audit_check': audit}) for i in range(1, rounds + 1)
        for model in ('gpt-6-astra', 'gpt-6.2-sol') for name, checks, stages, audit in jobs]
