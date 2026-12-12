// UTF-8/Blob/Headers/Body、键值对迭代器、URL/URLSearchParams、几何矩形与元素构造辅助（拆分自上游 dom.js）
(ctx => {
  'use strict';
  const {
    shape, host, g,
    Object, Boolean, Number, String, TypeError, Map, Set, WeakMap, Promise, Symbol, Math,
    Uint8Array, Int8Array, parseInt,
    iteratorPrototype, nativeFunction, realmName, infos, parentOf,
    define, setLength, defaultFor, coerceLike, readValue, create, api,
    brandFor, walk,
  } = ctx;

  const domExceptionCodes = {
    IndexSizeError: 1, HierarchyRequestError: 3, WrongDocumentError: 4, InvalidCharacterError: 5,
    NoModificationAllowedError: 7, NotFoundError: 8, NotSupportedError: 9, InUseAttributeError: 10,
    InvalidStateError: 11, SyntaxError: 12, InvalidModificationError: 13, NamespaceError: 14,
    InvalidAccessError: 15, TypeMismatchError: 17, SecurityError: 18, NetworkError: 19,
    AbortError: 20, URLMismatchError: 21, QuotaExceededError: 22, TimeoutError: 23,
    InvalidNodeTypeError: 24, DataCloneError: 25,
  };
  const bytesOf = value => {
    const kind = host.kindOf(value);
    if (kind === 'ArrayBuffer') return new Uint8Array(value.slice(0));
    if (kind === 'TypedArray' || kind === 'DataView') return new Uint8Array(value.buffer.slice(value.byteOffset, value.byteOffset + value.byteLength));
    return null;
  };
  const utf8Encode = text => {
    const bytes = [];
    for (let index = 0; index < text.length; index++) {
      let code = text.charCodeAt(index);
      if (code >= 0xd800 && code <= 0xdbff && index + 1 < text.length && (text.charCodeAt(index + 1) & 0xfc00) === 0xdc00) code = 0x10000 + ((code - 0xd800) << 10) + (text.charCodeAt(++index) - 0xdc00);
      else if (code >= 0xd800 && code <= 0xdfff) code = 0xfffd;
      if (code < 0x80) bytes.push(code);
      else if (code < 0x800) bytes.push(0xc0 | (code >> 6), 0x80 | (code & 63));
      else if (code < 0x10000) bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 63), 0x80 | (code & 63));
      else bytes.push(0xf0 | (code >> 18), 0x80 | ((code >> 12) & 63), 0x80 | ((code >> 6) & 63), 0x80 | (code & 63));
    }
    return new Uint8Array(bytes);
  };
  const utf8Decode = (bytes, state, stream, fatal) => {
    const input = [...state.pending, ...bytes];
    state.pending = [];
    let output = '';
    let needed = 0, seen = 0, code = 0, lower = 0x80, upper = 0xbf, start = 0;
    const fail = () => { if (fatal) throw new TypeError('TextDecoder.decode: Decoding failed.'); output += '\ufffd'; };
    for (let index = 0; index < input.length; index++) {
      const byte = input[index];
      if (needed === 0) {
        start = index;
        if (byte <= 0x7f) { output += String.fromCharCode(byte); continue; }
        if (byte >= 0xc2 && byte <= 0xdf) { needed = 1; code = byte & 0x1f; }
        else if (byte >= 0xe0 && byte <= 0xef) { if (byte === 0xe0) lower = 0xa0; if (byte === 0xed) upper = 0x9f; needed = 2; code = byte & 0xf; }
        else if (byte >= 0xf0 && byte <= 0xf4) { if (byte === 0xf0) lower = 0x90; if (byte === 0xf4) upper = 0x8f; needed = 3; code = byte & 0x7; }
        else fail();
        continue;
      }
      if (byte < lower || byte > upper) {
        needed = seen = code = 0; lower = 0x80; upper = 0xbf;
        fail();
        index--;
        continue;
      }
      lower = 0x80; upper = 0xbf;
      code = (code << 6) | (byte & 0x3f);
      if (++seen !== needed) continue;
      output += String.fromCodePoint(code);
      needed = seen = code = 0;
    }
    if (needed !== 0) {
      if (stream) state.pending = input.slice(start);
      else fail();
    }
    return output;
  };
  const bodyText = bytes => utf8Decode(bytes, { pending: [] }, false, false);
  const blobType = type => {
    const text = type === undefined ? '' : String(type);
    return /^[\u0020-\u007e]*$/.test(text) ? text.toLowerCase() : '';
  };
  const blobFromParts = (iface, parts, type) => {
    const chunks = [];
    for (const part of parts) {
      const raw = bytesOf(part);
      if (raw) chunks.push(raw);
      else if (part !== null && typeof part === 'object' && brandFor(part) && brandFor(part).bytes) chunks.push(brandFor(part).bytes);
      else chunks.push(utf8Encode(String(part)));
    }
    const bytes = new Uint8Array(chunks.reduce((sum, chunk) => sum + chunk.length, 0));
    let offset = 0;
    for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; }
    const blob = create(iface);
    brandFor(blob).bytes = bytes;
    Object.assign(brandFor(blob).over, { size: bytes.length, type: blobType(type) });
    return blob;
  };
  const blobParts = (iface, parts) => {
    if (parts === undefined) return [];
    if (parts === null || typeof parts !== 'object' || typeof parts[Symbol.iterator] !== 'function') throw new TypeError(iface + " constructor: Argument 1 can't be converted to a sequence.");
    return [...parts];
  };
  const consumeBody = (brand, iface, member) => {
    if (brand.over.bodyUsed) return Promise.reject(new TypeError(iface + '.' + member + ': Body has already been consumed.'));
    brand.over.bodyUsed = true;
    return Promise.resolve(brand.bytes || new Uint8Array(0));
  };
  const headerList = headers => brandFor(headers).list || (brandFor(headers).list = []);
  const newHeaders = init => {
    const headers = create('Headers');
    const list = headerList(headers);
    if (init !== undefined && init !== null) {
      const entries = typeof init[Symbol.iterator] === 'function' ? [...init] : Object.keys(init).map(name => [name, init[name]]);
      for (const [name, value] of entries) list.push([String(name).toLowerCase(), String(value).trim()]);
    }
    return headers;
  };
  const pairIterables = new Set(['URLSearchParams', 'Headers', 'FormData']);
  const iteratorStates = new WeakMap();
  const iteratorProtos = Object.create(null);
  const pairsOf = (iface, brand) => {
    const list = brand.list || [];
    if (iface !== 'Headers') return list;
    const names = [...new Set(list.map(([name]) => name))].sort();
    return names.flatMap(name => {
      const values = list.filter(([item]) => item === name).map(([, value]) => value);
      return name === 'set-cookie' ? values.map(value => [name, value]) : [[name, values.join(', ')]];
    });
  };
  const iteratorProto = iface => {
    if (iteratorProtos[iface]) return iteratorProtos[iface];
    const proto = Object.create(iteratorPrototype);
    const next = nativeFunction('next', function next() {
      const state = iteratorStates.get(this);
      const pairs = pairsOf(state.iface, state.brand);
      if (state.index >= pairs.length) return { value: undefined, done: true };
      const [key, value] = pairs[state.index++];
      return { value: state.kind === 'key' ? key : state.kind === 'value' ? value : [key, value], done: false };
    });
    setLength(next, 0);
    define(proto, 'next', { configurable: true, enumerable: true, writable: true, value: next });
    define(proto, Symbol.toStringTag, { configurable: true, value: iface + ' Iterator' });
    return (iteratorProtos[iface] = proto);
  };
  const pairIterator = (iface, brand, kind) => {
    if (!pairIterables.has(iface)) {
      const map = new Map(pairsOf(iface, brand));
      return kind === 'key' ? map.keys() : kind === 'value' ? map.values() : map.entries();
    }
    const iterator = Object.create(iteratorProto(iface));
    iteratorStates.set(iterator, { iface, brand, kind, index: 0 });
    return iterator;
  };
  const percentDecodeText = text => {
    const bytes = utf8Encode(text.replace(/\+/g, ' '));
    const output = [];
    const hex = byte => (byte >= 0x30 && byte <= 0x39) || (byte >= 0x41 && byte <= 0x46) || (byte >= 0x61 && byte <= 0x66);
    for (let index = 0; index < bytes.length; index++) {
      if (bytes[index] === 0x25 && index + 2 < bytes.length && hex(bytes[index + 1]) && hex(bytes[index + 2])) {
        output.push(parseInt(String.fromCharCode(bytes[index + 1], bytes[index + 2]), 16));
        index += 2;
      } else output.push(bytes[index]);
    }
    return utf8Decode(output, { pending: [] }, false, false);
  };
  const parseQuery = text => text.split('&').filter(Boolean).map(part => {
    const index = part.indexOf('=');
    return index < 0 ? [percentDecodeText(part), ''] : [percentDecodeText(part.slice(0, index)), percentDecodeText(part.slice(index + 1))];
  });
  const serializeForm = text => {
    let output = '';
    for (const byte of utf8Encode(text)) {
      if (byte === 0x20) output += '+';
      else if ((byte >= 0x30 && byte <= 0x39) || (byte >= 0x41 && byte <= 0x5a) || (byte >= 0x61 && byte <= 0x7a) || byte === 0x2a || byte === 0x2d || byte === 0x2e || byte === 0x5f) output += String.fromCharCode(byte);
      else output += '%' + (byte < 16 ? '0' : '') + byte.toString(16).toUpperCase();
    }
    return output;
  };
  const serializeQuery = list => list.map(([name, value]) => serializeForm(name) + '=' + serializeForm(value)).join('&');
  const updateQuery = brand => {
    if (!brand.url) return;
    const owner = brandFor(brand.url);
    owner.url = host.updateURL(owner.url.href, 'search', serializeQuery(brand.list));
  };
  const newParams = (list, url) => {
    const params = create('URLSearchParams');
    Object.assign(brandFor(params), { list, url });
    return params;
  };
  const urlFields = ['href', 'origin', 'protocol', 'username', 'password', 'host', 'hostname', 'port', 'pathname', 'search', 'hash'];
  const parseURLRecord = (input, base) => {
    const text = String(input);
    if (base === undefined) return [host.parseURL(text), text];
    const baseRecord = host.parseURL(String(base));
    if (baseRecord === null) return [null, String(base)];
    return [host.parseURL(text, baseRecord.href), text];
  };
  const newURL = record => {
    const url = create('URL');
    const brand = brandFor(url);
    brand.url = record;
    brand.params = newParams(parseQuery(record.search.slice(1)), url);
    return url;
  };
  const setURLField = (brand, field, value) => {
    const record = host.updateURL(brand.url.href, field, String(value));
    if (record === null) throw new TypeError('URL.href setter: ' + String(value) + ' is not a valid URL.');
    brand.url = record;
    if (field === 'href' || field === 'search') brandFor(brand.params).list = parseQuery(record.search.slice(1));
  };
  const typedArrayTag = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Int8Array.prototype), Symbol.toStringTag).get;
  const integerArrays = new Set(['Int8Array', 'Uint8Array', 'Uint8ClampedArray', 'Int16Array', 'Uint16Array', 'Int32Array', 'Uint32Array', 'BigInt64Array', 'BigUint64Array']);
  const cookieItems = () => {
    const document = api.singleton('document');
    const text = String(readValue(document, brandFor(document), 'cookie') || '');
    return text.split(';').map(part => part.trim()).filter(Boolean).map(part => { const index = part.indexOf('='); return index < 0 ? { name: '', value: part } : { name: part.slice(0, index), value: part.slice(index + 1) }; });
  };
  const digestNames = { 'SHA-1': 'SHA-1', 'SHA-256': 'SHA-256', 'SHA-384': 'SHA-384', 'SHA-512': 'SHA-512' };
  let animationHandle = 0;
  const nextAnimationHandle = () => ++animationHandle;
  const animationCallbacks = new Set();
  const descendants = (root, accept) => {
    const found = [];
    walk(root, node => { if (accept(node)) found.push(node); });
    return found;
  };
  const layoutRect = element => {
    if (realmName === 'top' && (element === api.singleton('document.body') || element === api.singleton('document.documentElement'))) {
      return [0, 0, g.innerWidth, g.innerHeight];
    }
    return [0, 0, 0, 0];
  };
  const rect = (iface, [x, y, width, height]) => {
    const object = create(iface);
    Object.assign(brandFor(object).over, { x, y, width, height, top: y, left: x, right: x + width, bottom: y + height });
    return object;
  };
  const refreshTime = () => {
    const frame = 1000 / 60;
    const now = host.performanceNow();
    return Math.round((Math.floor((now - 0.66) / frame) * frame + 0.66) * 100) / 100;
  };
  const intersectionEntries = targets => targets.map(target => {
    const bounds = layoutRect(target);
    const viewport = realmName === 'top' ? [0, 0, g.innerWidth, g.innerHeight] : [0, 0, 0, 0];
    const intersecting = bounds[2] > 0 && bounds[3] > 0 && viewport[2] > 0;
    const entry = create('IntersectionObserverEntry');
    Object.assign(brandFor(entry).over, {
      time: refreshTime(),
      rootBounds: rect('DOMRectReadOnly', viewport),
      boundingClientRect: rect('DOMRectReadOnly', bounds),
      intersectionRect: rect('DOMRectReadOnly', intersecting ? bounds : [0, 0, 0, 0]),
      isIntersecting: intersecting,
      intersectionRatio: intersecting ? 1 : 0,
      target,
    });
    return entry;
  });
  const attributeCache = new Map();
  const attributesOf = iface => {
    if (attributeCache.has(iface)) return attributeCache.get(iface);
    const names = [];
    for (let current = iface; current; current = parentOf[current]) {
      const info = infos[current];
      if (info) for (const entry of info.pr) if (entry.k === 'a') names.push(entry.n);
    }
    attributeCache.set(iface, names);
    return names;
  };
  const eventInit = (event, type, init) => {
    const brand = brandFor(event);
    brand.over.type = String(type);
    brand.over.timeStamp = g.performance ? g.performance.now() : 0;
    if (init && typeof init === 'object') {
      for (const name of attributesOf(brand.iface)) {
        if (name === 'isTrusted' || name === 'type' || init[name] === undefined) continue;
        brand.over[name] = coerceLike(brand.values[name] || defaultFor(brand.iface, name), init[name]);
      }
    }
    return event;
  };
  const eventInterfaces = {
    event: 'Event', events: 'Event', htmlevents: 'Event', svgevents: 'Event',
    uievent: 'UIEvent', uievents: 'UIEvent', mouseevent: 'MouseEvent', mouseevents: 'MouseEvent',
    keyboardevent: 'KeyboardEvent', focusevent: 'FocusEvent', customevent: 'CustomEvent',
    messageevent: 'MessageEvent', compositionevent: 'CompositionEvent', dragevent: 'DragEvent',
    beforeunloadevent: 'BeforeUnloadEvent', hashchangeevent: 'HashChangeEvent',
    popstateevent: 'PopStateEvent', storageevent: 'StorageEvent', textevent: 'CompositionEvent',
    svgzoomevents: 'Event', devicemotionevent: 'DeviceMotionEvent',
    deviceorientationevent: 'DeviceOrientationEvent', scrollareaevent: 'Event',
    simplegestureevent: 'SimpleGestureEvent', xulcommandevent: 'XULCommandEvent',
    commandevent: 'Event', notifypaintevent: 'Event', timeevent: 'TimeEvent',
    mutationevent: 'MutationEvent', mutationevents: 'MutationEvent',
  };
  const elementFor = (document, name) => {
    const tag = String(name).toLowerCase();
    const iface = shape.tagMap[tag] || (tag.includes('-') ? 'HTMLElement' : 'HTMLUnknownElement');
    const element = create(iface, shape.defaults[iface]);
    const brand = brandFor(element);
    brand.tag = tag;
    brand.document = document;
    return element;
  };

  Object.assign(ctx, {
    domExceptionCodes, bytesOf, utf8Encode, utf8Decode, bodyText,
    blobFromParts, blobParts, consumeBody, headerList, newHeaders,
    pairsOf, pairIterator, parseQuery, serializeQuery, updateQuery, newParams,
    urlFields, parseURLRecord, newURL, setURLField, typedArrayTag, integerArrays,
    cookieItems, digestNames, nextAnimationHandle, animationCallbacks,
    descendants, layoutRect, rect, intersectionEntries, eventInit, eventInterfaces, elementFor,
  });
})
