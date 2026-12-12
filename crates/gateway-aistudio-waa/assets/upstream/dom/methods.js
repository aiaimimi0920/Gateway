// WebIDL 接口实例与静态方法表（拆分自上游 dom.js）
(ctx => {
  'use strict';
  const {
    shape, profile, host, g,
    Object, Array, Boolean, Number, String, TypeError, Map, Promise, JSON, Math, Uint8Array,
    methods, constructors, realmName, protos, pending, brandOf, coerceLike, readValue, create, api,
    childrenOf, brandFor, isElement, detach, insert, walk, matchesSelector, attribute, collection,
    listenersOf, listenerOptions, captureOption, defaultPassive, removeListener, cancelEvent,
    dispatch, abortSignal, onAbort, newSignal, cloneValue, transferMemory, pageOrigin, urlOrigin,
    liveCollection, cloneTree,
    bytesOf, utf8Encode, utf8Decode, bodyText, blobFromParts, consumeBody, headerList, newHeaders,
    serializeQuery, updateQuery, parseURLRecord, newURL, typedArrayTag, integerArrays,
    cookieItems, digestNames, nextAnimationHandle, animationCallbacks,
    descendants, layoutRect, rect, intersectionEntries, eventInterfaces, elementFor,
    navigationEntries, mediaMatches, trusted, keyTable,
    storageArea, storageTable, storageKeys, storageSet, storageRemove, domString, requireArguments,
  } = ctx;

  Object.assign(methods, {
    'EventTarget.addEventListener': function (brand, [type, listener, options]) {
      const name = String(type);
      const parsed = listenerOptions(options);
      if (listener == null) return;
      if (parsed.signal && brandFor(parsed.signal).over.aborted) return;
      const list = listenersOf(brand).get(name) || [];
      if (list.some(entry => !entry.handler && entry.listener === listener && entry.capture === parsed.capture)) return;
      const entry = { listener, capture: parsed.capture, once: parsed.once, passive: parsed.passive === null ? defaultPassive(this, name) : parsed.passive, removed: false };
      listenersOf(brand).set(name, [...list, entry]);
      if (parsed.signal) onAbort(parsed.signal, () => removeListener(brand, name, entry));
    },
    'EventTarget.removeEventListener': (brand, [type, listener, options]) => {
      const name = String(type);
      const capture = captureOption(options);
      const entry = (listenersOf(brand).get(name) || []).find(item => !item.handler && item.listener === listener && item.capture === capture);
      if (entry) removeListener(brand, name, entry);
    },
    'EventTarget.dispatchEvent': function (brand, [event]) { brandOf(event, 'Event', 'dispatchEvent'); return dispatch(this, event); },
    'Node.appendChild': function (brand, [node]) { return insert(this, node, null); },
    'Node.insertBefore': function (brand, [node, before]) { return insert(this, node, before || null); },
    'Node.removeChild': function (brand, [node]) { detach(node); return node; },
    'Node.replaceChild': function (brand, [node, old]) { insert(this, node, old); detach(old); return old; },
    'Node.contains': function (brand, [node]) { if (node === this) return true; return walk(this, child => child === node); },
    'Node.hasChildNodes': brand => childrenOf(brand).length > 0,
    'Node.cloneNode': function (brand, [deep]) { return cloneTree(brand, Boolean(deep)); },
    'Element.remove': function () { detach(this); },
    'Element.append': function (brand, nodes) { for (const node of nodes) insert(this, typeof node === 'string' ? api.singleton('document').createTextNode(node) : node, null); },
    'Element.prepend': function (brand, nodes) { for (const node of nodes.reverse()) insert(this, typeof node === 'string' ? api.singleton('document').createTextNode(node) : node, childrenOf(brand)[0] || null); },
    'Element.getAttribute': (brand, [name]) => attribute(brand, String(name).toLowerCase()),
    'Element.setAttribute': (brand, [name, value]) => { (brand.attrs || (brand.attrs = new Map())).set(String(name).toLowerCase(), String(value)); },
    'Element.removeAttribute': (brand, [name]) => { if (brand.attrs) brand.attrs.delete(String(name).toLowerCase()); },
    'Element.hasAttribute': (brand, [name]) => Boolean(brand.attrs && brand.attrs.has(String(name).toLowerCase())),
    'Element.getAttributeNames': brand => brand.attrs ? [...brand.attrs.keys()] : [],
    'Element.matches': function (brand, [selector]) { return matchesSelector(this, String(selector)); },
    'Element.getElementsByTagName': function (brand, [name]) {
      const tag = String(name);
      const lower = tag.toLowerCase();
      return liveCollection(this, 'tag:' + tag, 'HTMLCollection', () => descendants(this, node => isElement(node) && (tag === '*' || brandFor(node).tag === lower)));
    },
    'Element.getElementsByClassName': function (brand, [name]) {
      const text = String(name);
      const classes = text.split(/[ \t\n\f\r]+/).filter(Boolean);
      return liveCollection(this, 'class:' + text, 'HTMLCollection', () => classes.length ? descendants(this, node => isElement(node) && classes.every(item => String(attribute(brandFor(node), 'class') || '').split(/[ \t\n\f\r]+/).includes(item))) : []);
    },
    'Element.querySelector': function (brand, [selector]) { let found = null; walk(this, node => { if (matchesSelector(node, String(selector))) { found = node; return true; } }); return found; },
    'Element.querySelectorAll': function (brand, [selector]) { const found = []; walk(this, node => { if (matchesSelector(node, String(selector))) found.push(node); }); return collection('NodeList', found); },
    'Element.getBoundingClientRect': function () { return rect('DOMRect', layoutRect(this)); },
    'HTMLElement.click': function () {
      const event = create('PointerEvent');
      Object.assign(brandFor(event).over, { type: 'click', bubbles: true, cancelable: true, composed: true, detail: 0, view: null, pointerId: -1, pointerType: '', width: 1, height: 1, pressure: 0, isPrimary: true, altitudeAngle: Math.PI / 2, azimuthAngle: 0, timeStamp: host.performanceNow() });
      dispatch(this, event);
    },
    'IntersectionObserver.observe': function (brand, [target]) {
      brandOf(target, 'Element', 'observe');
      if (!brand.targets.includes(target)) brand.targets.push(target);
      const observer = this;
      host.queueTask(16, () => { if (brand.targets.includes(target)) brand.callback.call(observer, intersectionEntries([target]), observer); });
    },
    'IntersectionObserver.unobserve': (brand, [target]) => { brand.targets = brand.targets.filter(item => item !== target); },
    'IntersectionObserver.disconnect': brand => { brand.targets = []; },
    'IntersectionObserver.takeRecords': () => [],
    'Element.getClientRects': () => collection('DOMRectList', []),
    'Document.createElement': function (brand, [name]) { return elementFor(this, name); },
    'Document.createElementNS': function (brand, [, name]) { return elementFor(this, name); },
    'Document.createTextNode': function (brand, [data]) { const node = create('Text'); brandFor(node).over.data = String(data); brandFor(node).over.textContent = String(data); brandFor(node).over.nodeValue = String(data); brandFor(node).document = this; return node; },
    'Document.createComment': function (brand, [data]) { const node = create('Comment'); brandFor(node).over.data = String(data); brandFor(node).document = this; return node; },
    'Document.createDocumentFragment': function () { const node = create('DocumentFragment'); brandFor(node).document = this; return node; },
    'Document.createEvent': (brand, [type]) => {
      const iface = eventInterfaces[String(type).toLowerCase()];
      if (!iface || !protos[iface]) throw new g.DOMException('Operation is not supported', 'NotSupportedError');
      const event = create(iface);
      brandFor(event).over.timeStamp = g.performance ? g.performance.now() : 0;
      return event;
    },
    'Document.createRange': () => create('Range'),
    'Document.getElementById': function (brand, [id]) { let found = null; walk(this, node => { if (isElement(node) && attribute(brandFor(node), 'id') === String(id)) { found = node; return true; } }); return found; },
    'Document.getElementsByTagName': function (brand, args) { return methods['Element.getElementsByTagName'].call(this, brand, args); },
    'Document.getElementsByClassName': function (brand, args) { return methods['Element.getElementsByClassName'].call(this, brand, args); },
    'Document.querySelector': function (brand, args) { return methods['Element.querySelector'].call(this, brand, args); },
    'Document.querySelectorAll': function (brand, args) { return methods['Element.querySelectorAll'].call(this, brand, args); },
    'Document.hasFocus': () => Boolean(profile.hasFocus),
    'Event.initEvent': (brand, [type, bubbles, cancelable]) => { brand.over.type = String(type); brand.over.bubbles = Boolean(bubbles); brand.over.cancelable = Boolean(cancelable); },
    'UIEvent.initUIEvent': (brand, [type, bubbles, cancelable, view, detail]) => { Object.assign(brand.over, { type: String(type), bubbles: Boolean(bubbles), cancelable: Boolean(cancelable), view: view === undefined ? null : view, detail: Number(detail) || 0 }); },
    'MouseEvent.initMouseEvent': (brand, args) => {
      const names = ['type', 'bubbles', 'cancelable', 'view', 'detail', 'screenX', 'screenY', 'clientX', 'clientY', 'ctrlKey', 'altKey', 'shiftKey', 'metaKey', 'button', 'relatedTarget'];
      names.forEach((name, index) => { if (index < args.length) brand.over[name] = coerceLike(brand.values[name], args[index]); });
    },
    'Event.preventDefault': brand => cancelEvent(brand),
    'Event.stopPropagation': brand => { brand.stop = true; },
    'Event.stopImmediatePropagation': brand => { brand.stop = true; brand.stopImmediate = true; },
    'Event.composedPath': brand => brand.path ? brand.path.slice() : [],
    'IdleDeadline.timeRemaining': brand => brand.remaining(),
    'NodeList.item': (brand, [index]) => brand.items ? brand.items[index >>> 0] ?? null : null,
    'HTMLCollection.item': (brand, [index]) => brand.items ? brand.items[index >>> 0] ?? null : null,
    'HTMLCollection.namedItem': (brand, [name]) => { const key = String(name); return key && brand.items ? brand.items.find(node => attribute(brandFor(node), 'id') === key || attribute(brandFor(node), 'name') === key) ?? null : null; },
    'AbortController.abort': (brand, [reason]) => abortSignal(brand.over.signal, reason),
    'AbortSignal.throwIfAborted': brand => { if (brand.over.aborted) throw brand.over.reason; },
    'AbortSignal.abort:static': (brand, [reason]) => { const signal = newSignal(); Object.assign(brandFor(signal).over, { aborted: true, reason: reason === undefined ? new g.DOMException('The operation was aborted. ', 'AbortError') : reason }); return signal; },
    'AbortSignal.timeout:static': (brand, [milliseconds]) => { const signal = newSignal(); host.queueTask(Number(milliseconds), () => abortSignal(signal, new g.DOMException('The operation timed out.', 'TimeoutError'))); return signal; },
    'AbortSignal.any:static': (brand, [signals]) => {
      const sources = [...signals];
      const signal = newSignal();
      const aborted = sources.find(source => brandFor(source).over.aborted);
      if (aborted) {
        Object.assign(brandFor(signal).over, { aborted: true, reason: brandFor(aborted).over.reason });
        return signal;
      }
      for (const source of sources) onAbort(source, () => abortSignal(signal, brandFor(source).over.reason));
      return signal;
    },
    'Storage.getItem': (brand, args) => { requireArguments('Storage.getItem', args, 1); const area = storageArea(brand); const key = domString(args[0]); storageTable(area); return area.items.has(key) ? area.items.get(key) : null; },
    'Storage.setItem': (brand, args) => { requireArguments('Storage.setItem', args, 2); storageSet(storageArea(brand), domString(args[0]), domString(args[1])); },
    'Storage.removeItem': (brand, args) => { requireArguments('Storage.removeItem', args, 1); storageRemove(storageArea(brand), domString(args[0])); },
    'Storage.key': (brand, args) => { requireArguments('Storage.key', args, 1); const keys = storageKeys(storageArea(brand)); const index = args[0] >>> 0; return index < keys.length ? keys[index] : null; },
    'Storage.clear': brand => { const area = storageArea(brand); storageTable(area); area.items.clear(); area.table = keyTable(3); },
    'Location.toString': function (brand) { return readValue(this, brand, 'href'); },
    'Location.valueOf': function () { return this; },
    'Location.assign': () => {},
    'Location.replace': () => {},
    'Location.reload': () => {},
    'Permissions.query': (brand, [descriptor]) => { const status = create('PermissionStatus'); brandFor(status).over.name = String(descriptor && descriptor.name); brandFor(status).over.state = 'prompt'; return Promise.resolve(status); },
    'Navigator.javaEnabled': () => false,
    'Navigator.taintEnabled': () => false,
    'Navigator.getGamepads': () => [],
    'Navigator.sendBeacon': () => true,
    'Performance.now': () => host.performanceNow(),
    'Performance.toJSON': () => ({ timeOrigin: host.timeOrigin }),
    'Performance.getEntries': () => navigationEntries(),
    'Performance.getEntriesByType': (brand, [type]) => String(type) === 'navigation' ? navigationEntries() : [],
    'Performance.getEntriesByName': (brand, [name]) => navigationEntries().filter(entry => readValue(entry, brandFor(entry), 'name') === String(name)),
    'HTMLCanvasElement.getContext': function (brand, [type]) { if (String(type) !== '2d') return null; if (!brand.context2d) { brand.context2d = create('CanvasRenderingContext2D'); brandFor(brand.context2d).over.canvas = this; } return brand.context2d; },
    'Window.getComputedStyle': () => create('CSSStyleProperties', (shape.singletonsComputed || {}).values || shape.defaults.CSSStyleProperties),
    'Window.matchMedia': (brand, [query]) => {
      const list = create('MediaQueryList');
      const text = String(query);
      const known = (shape.mediaQueries || {})[text];
      Object.assign(brandFor(list).over, { media: Array.isArray(known) ? known[1] : text, matches: Array.isArray(known) ? Boolean(realmName === 'top' ? known[0] : known[2]) : mediaMatches(text) });
      return list;
    },
    'Window.getSelection': () => api.singleton('selection') || create('Selection'),
    'Window.requestAnimationFrame': (brand, [callback]) => {
      const frame = 1000 / 60;
      const now = host.performanceNow();
      const next = Math.floor((now - 0.66) / frame) * frame + 0.66 + frame;
      const handle = nextAnimationHandle();
      animationCallbacks.add(handle);
      host.queueTask(Math.max(0, Math.ceil(next - now)), () => { if (animationCallbacks.delete(handle)) callback(Math.round(next * 100) / 100); });
      return handle;
    },
    'Window.cancelAnimationFrame': (brand, [id]) => { animationCallbacks.delete(id); },
    'Window.postMessage': function (brand, args) {
      const [message, second, third] = args;
      let targetOrigin = '/';
      let transfer = [];
      if (args.length >= 3 || (second !== undefined && second !== null && typeof second !== 'object' && typeof second !== 'function')) {
        targetOrigin = String(second);
        if (third !== undefined) transfer = [...third];
      } else if (second !== undefined && second !== null) {
        if (second.targetOrigin !== undefined) targetOrigin = String(second.targetOrigin);
        if (second.transfer !== undefined) transfer = [...second.transfer];
      }
      const origin = pageOrigin();
      let accepted = true;
      if (targetOrigin !== '*' && targetOrigin !== '/') {
        const parsed = urlOrigin(targetOrigin);
        if (parsed === null) throw new g.DOMException('An invalid or illegal string was specified', 'SyntaxError');
        accepted = parsed === origin;
      }
      const data = cloneValue(message, transferMemory(transfer));
      if (!accepted) return;
      const source = host.incumbent();
      host.queueTask(0, () => {
        const event = create('MessageEvent');
        Object.assign(brandFor(event).over, { type: 'message', data, origin, lastEventId: '', source, ports: Object.freeze([]), isTrusted: true, bubbles: false, cancelable: false, timeStamp: host.performanceNow() });
        dispatch(g, event);
      });
    },
    'Window.structuredClone': (brand, [value, options]) => cloneValue(value, transferMemory(options && options.transfer !== undefined ? [...options.transfer] : [])),
    'TrustedTypePolicyFactory.createPolicy': (brand, [name, rules]) => { const policy = create('TrustedTypePolicy'); brandFor(policy).rules = rules || {}; brandFor(policy).over.name = String(name); return policy; },
    'TrustedTypePolicyFactory.isHTML': (brand, [value]) => Boolean(value && brandFor(value) && brandFor(value).iface === 'TrustedHTML'),
    'TrustedTypePolicyFactory.isScript': (brand, [value]) => Boolean(value && brandFor(value) && brandFor(value).iface === 'TrustedScript'),
    'TrustedTypePolicyFactory.isScriptURL': (brand, [value]) => Boolean(value && brandFor(value) && brandFor(value).iface === 'TrustedScriptURL'),
    'TrustedTypePolicy.createHTML': (brand, args) => trusted(brand, 'createHTML', 'TrustedHTML', args),
    'TrustedTypePolicy.createScript': (brand, args) => trusted(brand, 'createScript', 'TrustedScript', args),
    'TrustedTypePolicy.createScriptURL': (brand, args) => trusted(brand, 'createScriptURL', 'TrustedScriptURL', args),
    'TrustedHTML.toString': brand => brand.text === undefined ? '' : brand.text,
    'TrustedHTML.toJSON': brand => brand.text,
    'TrustedScript.toString': brand => brand.text,
    'TrustedScript.toJSON': brand => brand.text,
    'TrustedScriptURL.toString': brand => brand.text,
    'TrustedScriptURL.toJSON': brand => brand.text,
    'Window.focus': () => {},
    'Element.requestFullscreen': () => Promise.reject(new TypeError('Fullscreen request denied')),
    'Element.mozRequestFullScreen': () => Promise.reject(new TypeError('Fullscreen request denied')),
    'Element.requestPointerLock': () => Promise.reject(new g.DOMException('The document is not focused.', 'WrongDocumentError')),
    'Document.exitFullscreen': () => Promise.reject(new TypeError('Not in fullscreen mode')),
    'Document.mozCancelFullScreen': () => Promise.reject(new TypeError('Not in fullscreen mode')),
    'Document.hasStorageAccess': () => Promise.resolve(true),
    'Document.requestStorageAccess': () => Promise.resolve(undefined),
    'WakeLock.request': () => {
      const sentinel = create('WakeLockSentinel');
      Object.assign(brandFor(sentinel).over, { released: false, type: 'screen', onrelease: null });
      return Promise.resolve(sentinel);
    },
    'WakeLockSentinel.release': function (brand) {
      if (!brand.over.released) {
        brand.over.released = true;
        const event = create('Event');
        Object.assign(brandFor(event).over, { type: 'release', isTrusted: true, timeStamp: host.performanceNow() });
        dispatch(this, event);
      }
      return Promise.resolve(undefined);
    },
    'CookieStore.get': (brand, args) => {
      if (args.length === 0) return Promise.reject(new TypeError('CookieStore.get: CookieStoreGetOptions must not be empty'));
      const name = args[0] !== null && typeof args[0] === 'object' ? String(args[0].name) : String(args[0]);
      return Promise.resolve(cookieItems().find(item => item.name === name) || null);
    },
    'CookieStore.getAll': (brand, args) => {
      const name = args.length === 0 || args[0] === undefined ? undefined : args[0] !== null && typeof args[0] === 'object' ? args[0].name : String(args[0]);
      return Promise.resolve(cookieItems().filter(item => name === undefined || item.name === String(name)));
    },
    'GPU.requestAdapter': () => Promise.resolve(null),
    'MediaDevices.enumerateDevices': () => Promise.resolve(['audioinput', 'videoinput'].map(kind => {
      const device = create('MediaDeviceInfo');
      Object.assign(brandFor(device).over, { deviceId: '', kind, label: '', groupId: '' });
      return device;
    })),
    'MediaDevices.getUserMedia': (brand, [constraints]) => {
      if (!constraints || (!constraints.audio && !constraints.video)) return Promise.reject(new TypeError('audio and/or video is required'));
      return pending();
    },
    'MediaDevices.getDisplayMedia': () => Promise.reject(new g.DOMException('getDisplayMedia requires transient activation from a user gesture.', 'InvalidStateError')),
    'MediaDevices.selectAudioOutput': () => Promise.reject(new g.DOMException('selectAudioOutput requires transient user activation.', 'InvalidStateError')),
    'StorageManager.persisted': () => Promise.resolve(false),
    'StorageManager.estimate': () => Promise.resolve({ quota: 10737418240, usage: 0 }),
    'StorageManager.getDirectory': () => {
      const handle = create('FileSystemDirectoryHandle');
      Object.assign(brandFor(handle).over, { kind: 'directory', name: '' });
      return Promise.resolve(handle);
    },
    'Scheduler.yield': () => new Promise(resolve => host.queueTask(0, () => resolve(undefined))),
    'Scheduler.postTask': (brand, [callback, options]) => new Promise((resolve, reject) => host.queueTask(options && options.delay > 0 ? Number(options.delay) : 0, () => {
      try { resolve(callback()); } catch (error) { reject(error); }
    })),
    'IDBFactory.databases': () => Promise.resolve([]),
    'ServiceWorkerContainer.getRegistration': () => Promise.resolve(undefined),
    'ServiceWorkerContainer.getRegistrations': () => Promise.resolve([]),
    'LockManager.query': () => Promise.resolve({ held: [], pending: [] }),
    'CredentialsContainer.get': () => Promise.reject(new g.DOMException('CredentialsContainer request is not supported.', 'NotSupportedError')),
    'CredentialsContainer.create': () => Promise.reject(new g.DOMException('CredentialsContainer request is not supported.', 'NotSupportedError')),
    'CredentialsContainer.preventSilentAccess': () => Promise.resolve(undefined),
    'CacheStorage.keys': () => Promise.resolve([]),
    'CacheStorage.has': () => Promise.resolve(false),
    'CacheStorage.match': () => Promise.resolve(undefined),
    'CacheStorage.delete': () => Promise.resolve(false),
    'Response.error:static': () => {
      const response = constructors.Response([null, { status: 200 }]);
      Object.assign(brandFor(response).over, { type: 'error', status: 0, ok: false, statusText: '' });
      return response;
    },
    'Response.json:static': (brand, [data, init]) => {
      const text = JSON.stringify(data);
      if (text === undefined) throw new TypeError('Response.json: Value could not be serialized as JSON.');
      const supplied = headerList(newHeaders(init && init.headers)).some(([name]) => name === 'content-type');
      const response = constructors.Response([text, init]);
      if (!supplied) {
        const headers = brandFor(response).over.headers;
        brandFor(headers).list = headerList(headers).filter(([name]) => name !== 'content-type');
        headerList(headers).push(['content-type', 'application/json']);
      }
      return response;
    },
    'Notification.requestPermission:static': (brand, [callback]) => {
      if (typeof callback === 'function') host.queueTask(0, () => callback('default'));
      return Promise.resolve('default');
    },
    'Clipboard.read': () => Promise.reject(new g.DOMException('Clipboard read request was blocked due to lack of user activation.', 'NotAllowedError')),
    'Clipboard.readText': () => Promise.reject(new g.DOMException('Clipboard read request was blocked due to lack of user activation.', 'NotAllowedError')),
    'Blob.text': brand => Promise.resolve(bodyText(brand.bytes || new Uint8Array(0))),
    'Blob.arrayBuffer': brand => Promise.resolve((brand.bytes || new Uint8Array(0)).slice().buffer),
    'Blob.bytes': brand => Promise.resolve((brand.bytes || new Uint8Array(0)).slice()),
    'Blob.slice': (brand, [start, end, contentType]) => {
      const bytes = brand.bytes || new Uint8Array(0);
      const size = bytes.length;
      const clamp = (value, fallback) => { if (value === undefined) return fallback; const number = Math.trunc(Number(value)) || 0; return number < 0 ? Math.max(size + number, 0) : Math.min(number, size); };
      const from = clamp(start, 0);
      const to = clamp(end, size);
      return blobFromParts('Blob', [bytes.slice(from, Math.max(from, to))], contentType);
    },
    'Response.text': brand => consumeBody(brand, 'Response', 'text').then(bodyText),
    'Response.json': brand => consumeBody(brand, 'Response', 'json').then(bytes => JSON.parse(bodyText(bytes))),
    'Response.arrayBuffer': brand => consumeBody(brand, 'Response', 'arrayBuffer').then(bytes => bytes.slice().buffer),
    'Response.bytes': brand => consumeBody(brand, 'Response', 'bytes').then(bytes => bytes.slice()),
    'Response.blob': brand => consumeBody(brand, 'Response', 'blob').then(bytes => { const type = brand.over.headers ? methods['Headers.get'](brandFor(brand.over.headers), ['content-type']) : null; return blobFromParts('Blob', [bytes], type === null ? '' : type); }),
    'URL.toString': brand => brand.url.href,
    'URL.toJSON': brand => brand.url.href,
    'URL.parse:static': (brand, [input, base]) => { const [record] = parseURLRecord(input, base); return record === null ? null : newURL(record); },
    'URL.canParse:static': (brand, [input, base]) => parseURLRecord(input, base)[0] !== null,
    'URL.createObjectURL:static': () => 'blob:' + pageOrigin() + '/' + host.randomUUID(),
    'URL.revokeObjectURL:static': () => undefined,
    'URLSearchParams.append': (brand, [name, value]) => { brand.list.push([String(name), String(value)]); updateQuery(brand); },
    'URLSearchParams.delete': (brand, [name, value]) => {
      const key = String(name);
      brand.list = brand.list.filter(([item, itemValue]) => item !== key || (value !== undefined && itemValue !== String(value)));
      updateQuery(brand);
    },
    'URLSearchParams.get': (brand, [name]) => { const pair = brand.list.find(([item]) => item === String(name)); return pair ? pair[1] : null; },
    'URLSearchParams.getAll': (brand, [name]) => brand.list.filter(([item]) => item === String(name)).map(([, value]) => value),
    'URLSearchParams.has': (brand, [name, value]) => brand.list.some(([item, itemValue]) => item === String(name) && (value === undefined || itemValue === String(value))),
    'URLSearchParams.set': (brand, [name, value]) => {
      const key = String(name);
      const index = brand.list.findIndex(([item]) => item === key);
      if (index < 0) brand.list.push([key, String(value)]);
      else brand.list = brand.list.filter(([item], position) => item !== key || position === index).map((pair, position) => position === index ? [key, String(value)] : pair);
      updateQuery(brand);
    },
    'URLSearchParams.sort': brand => {
      brand.list = brand.list.map((pair, index) => [pair, index]).sort(([a, i], [b, j]) => a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : i - j).map(([pair]) => pair);
      updateQuery(brand);
    },
    'URLSearchParams.toString': brand => serializeQuery(brand.list),
    'Crypto.getRandomValues': (brand, [array]) => {
      if (array === null || typeof array !== 'object') throw new TypeError('Crypto.getRandomValues: Argument 1 is not an object.');
      if (!integerArrays.has(typedArrayTag.call(array))) throw new g.DOMException('The type of an object is incompatible with the expected type of the parameter associated to the object', 'TypeMismatchError');
      if (array.byteLength > 65536) throw new g.DOMException('Crypto.getRandomValues: getRandomValues can only generate maximum 65536 bytes', 'QuotaExceededError');
      new Uint8Array(array.buffer, array.byteOffset, array.byteLength).set(new Uint8Array(host.randomBytes(array.byteLength)));
      return array;
    },
    'Crypto.randomUUID': () => host.randomUUID(),
    'Headers.get': (brand, [name]) => { const key = String(name).toLowerCase(); const values = (brand.list || []).filter(([item]) => item === key).map(([, value]) => value); return values.length ? values.join(', ') : null; },
    'Headers.has': (brand, [name]) => (brand.list || []).some(([item]) => item === String(name).toLowerCase()),
    'Headers.set': (brand, [name, value]) => { const key = String(name).toLowerCase(); brand.list = (brand.list || []).filter(([item]) => item !== key); brand.list.push([key, String(value).trim()]); },
    'Headers.append': (brand, [name, value]) => { (brand.list || (brand.list = [])).push([String(name).toLowerCase(), String(value).trim()]); },
    'Headers.delete': (brand, [name]) => { const key = String(name).toLowerCase(); brand.list = (brand.list || []).filter(([item]) => item !== key); },
    'SubtleCrypto.digest': (brand, [algorithm, data]) => {
      const bytes = bytesOf(data);
      if (bytes === null) return Promise.reject(new TypeError('SubtleCrypto.digest: Argument 2 could not be converted to any of: ArrayBufferView, ArrayBuffer.'));
      const name = String(algorithm !== null && typeof algorithm === 'object' ? algorithm.name : algorithm).toUpperCase();
      if (!digestNames[name]) return Promise.reject(new g.DOMException('Operation is not supported', 'NotSupportedError'));
      return Promise.resolve(host.digest(digestNames[name], bytes.buffer));
    },
    'TextEncoder.encode': (brand, [text]) => utf8Encode(text === undefined ? '' : String(text)),
    'TextEncoder.encodeInto': (brand, [text, target]) => {
      const source = String(text);
      let read = 0, written = 0;
      for (const character of source) {
        const encoded = utf8Encode(character);
        if (written + encoded.length > target.length) break;
        target.set(encoded, written);
        written += encoded.length;
        read += character.length;
      }
      return { read, written };
    },
    'TextDecoder.decode': (brand, [input, options]) => {
      const bytes = input === undefined ? new Uint8Array(0) : bytesOf(input);
      const stream = Boolean(options && options.stream);
      let text;
      if (brand.over.encoding === 'utf-8') text = utf8Decode(bytes, brand.state, stream, brand.over.fatal);
      else text = host.decodeText(brand.over.encoding, bytes.buffer, brand.over.fatal);
      if (!brand.over.ignoreBOM && !brand.bomSeen && text.length > 0) {
        brand.bomSeen = true;
        if (text.charCodeAt(0) === 0xfeff) text = text.slice(1);
      }
      if (!stream) brand.bomSeen = false;
      return text;
    },
    'Window.blur': () => {},
  });
})
