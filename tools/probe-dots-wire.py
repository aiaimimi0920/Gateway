"""Strict, bounded public-wire checks for opt-in Dots verification, not production."""
from http.client import HTTPConnection, IncompleteRead
import json
import math
import os
import re
import socket
import threading
import time
from urllib.parse import urlsplit


def bounded_timeout(timeout):
    """All dynamically loaded probes share the campaign's process-local deadline."""
    deadline = os.environ.get('DOTS_PROBE_DEADLINE_MONOTONIC')
    if deadline is None:
        return timeout
    remaining = float(deadline) - time.monotonic()
    if not math.isfinite(remaining) or remaining <= 0:
        raise TimeoutError('Campaign request budget exhausted')
    return min(timeout, remaining)


def connect(base, path, token, body, timeout):
    target = urlsplit(base)
    if (target.scheme != 'http' or target.hostname != '127.0.0.1' or target.path
            or target.username or target.password or target.query or target.fragment):
        raise RuntimeError('Probe must stay on the isolated loopback origin')
    if not path.startswith('/') or path.startswith('//'):
        raise RuntimeError('Probe request path must be origin-relative')
    connection = HTTPConnection(target.hostname, target.port, timeout=timeout)
    try:
        connection.request('GET' if body is None else 'POST', path,
                           body=None if body is None else json.dumps(body).encode(),
                           headers={'Authorization': 'Bearer ' + token, 'Content-Type': 'application/json'})
    except Exception:
        connection.close()
        raise
    return connection


def http(base, path, token, body=None, timeout=90):
    timeout = bounded_timeout(timeout)
    started = time.monotonic()
    connection = connect(base, path, token, body, timeout)
    sock = connection.sock
    expired = threading.Event()

    def interrupt():
        expired.set()
        try:
            sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

    timer = threading.Timer(max(0.001, timeout - (time.monotonic() - started)), interrupt)
    timer.daemon = True
    timer.start()
    try:
        response = connection.getresponse()
        retry = response.getheader('Retry-After') or ''
        retry = int(retry) if re.fullmatch(r'[0-9]{1,9}', retry) else None
        chunks, size, complete = [], 0, True
        with response:
            try:
                while True:
                    chunk = response.read1(65536)
                    if not chunk:
                        break
                    chunks.append(chunk)
                    size += len(chunk)
                    if size > 2 * 1024 * 1024:
                        raise RuntimeError('Response exceeded probe limit')
                # read1 can end on a prematurely closed Content-Length stream.
                complete = response.length in (None, 0) and not expired.is_set()
            except IncompleteRead as error:
                chunks.append(error.partial)
                complete = False
            except (TimeoutError, ConnectionError):
                complete = False
        return response.status, b''.join(chunks).decode('utf-8'), complete, retry
    finally:
        timer.cancel()
        connection.close()


def frames(raw):
    normalized = raw.replace('\r\n', '\n').replace('\r', '\n')
    blocks = normalized.split('\n\n')
    if blocks[-1].strip():
        raise ValueError('Uncommitted SSE event')
    return ['\n'.join(line[5:].removeprefix(' ') for line in block.split('\n')
                      if line.startswith('data:'))
            for block in blocks[:-1] if any(line.startswith('data:') for line in block.split('\n'))]


def validate_responses(raw, terminal):
    values = frames(raw)
    if values and values[-1] == '[DONE]':
        values.pop()
    events = [json.loads(value) for value in values]
    if (not events or events[0].get('type') != 'response.created'
            or events[-1].get('type') != 'response.completed'):
        raise ValueError('Missing Responses lifecycle')
    text, done, items = {}, {}, {}
    for sequence, event in enumerate(events):
        if event.get('sequence_number') != sequence:
            raise ValueError('Invalid event sequence')
        response = event.get('response')
        if event.get('type') in ('response.created', 'response.in_progress', 'response.completed') and not response:
            raise ValueError('Missing lifecycle response')
        if response is not None and (response.get('id') != terminal.get('id')
                                     or response.get('model') != terminal.get('model')):
            raise ValueError('Response identity changed')
        kind = event['type']
        if kind == 'response.created' and sequence != 0:
            raise ValueError('Duplicate response creation')
        if kind == 'response.completed' and sequence != len(events) - 1:
            raise ValueError('Premature terminal')
        key = (event.get('item_id'), event.get('content_index'))
        if kind == 'response.output_text.delta':
            if key in done:
                raise ValueError('Text after done')
            text[key] = text.get(key, '') + event['delta']
        if kind == 'response.output_text.done':
            if key in done:
                raise ValueError('Duplicate text done')
            done[key] = event['text']
        if kind == 'response.output_item.done':
            item = event['item']
            if item['id'] in items:
                raise ValueError('Duplicate item done')
            items[item['id']] = item
    if events[-1]['response'] != terminal:
        raise ValueError('Terminal response mismatch')
    if (set(items) != {item['id'] for item in terminal.get('output', [])}
            or len(items) != len(terminal.get('output', []))):
        raise ValueError('Unexpected item terminal')
    expected_text = set()
    for item in terminal.get('output', []):
        if items.get(item['id']) != item:
            raise ValueError('Item terminal mismatch')
        if item['type'] == 'message':
            for index, content in enumerate(item['content']):
                key = (item['id'], index)
                if content['type'] == 'output_text':
                    expected_text.add(key)
                if content['type'] == 'output_text' and (
                        text.get(key, '') != content['text'] or done.get(key) != content['text']):
                    raise ValueError('Text delta and terminal mismatch')
    if set(done) != expected_text or not set(text).issubset(expected_text):
        raise ValueError('Unexpected text')


def validate_chat(raw, model, include_usage=True):
    values = frames(raw)
    if not values or values[-1] != '[DONE]' or values.count('[DONE]') != 1:
        raise ValueError('Missing, duplicate or out-of-order DONE')
    response_id, stopped, usage_count = None, False, 0
    for data in values[:-1]:
        frame = json.loads(data)
        if frame.get('error'):
            raise ValueError('Chat error')
        if not frame.get('id') or frame.get('model') != model:
            raise ValueError('Chat identity missing')
        response_id = response_id or frame['id']
        if frame['id'] != response_id:
            raise ValueError('Chat identity changed')
        choices = frame.get('choices')
        usage = frame.get('usage')
        if not include_usage and 'usage' in frame:
            raise ValueError('Unrequested usage frame')
        if choices == [] and 'usage' in frame:
            if not stopped or choices != []:
                raise ValueError('Usage frame order')
            usage_count += 1
        elif choices:
            if usage is not None:
                raise ValueError('Usage attached to content frame')
            if stopped or len(choices) != 1 or choices[0].get('index') != 0:
                raise ValueError('Chat data after terminal')
            if choices[0].get('delta', {}).get('tool_calls'):
                raise ValueError('Unexpected Chat tool')
            finish = choices[0].get('finish_reason')
            if finish is not None:
                if finish != 'stop':
                    raise ValueError('Unexpected finish reason')
                stopped = True
        else:
            raise ValueError('Empty Chat frame')
    if not stopped or usage_count != int(include_usage):
        raise ValueError('Missing or duplicate stop/usage')
