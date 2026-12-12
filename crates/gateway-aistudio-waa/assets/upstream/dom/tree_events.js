// DOM 节点树、选择器、事件传播、异常报告、AbortSignal、结构化克隆与 HTML 序列化（拆分自上游 dom.js）
(ctx => {
  'use strict';
  const {
    profile, host, g,
    Object, Array, Boolean, Date, Number, String, RegExp, Error, TypeError, BigInt, Map, Set,
    Symbol, ArrayBuffer, DataView, HostProxy,
    reflectHas, reflectGet, reflectDescriptor, reflectOwnKeys,
    brands, topRealm, singletons, define, isA, brandCheck, readValue, create, api,
  } = ctx;

  const childrenOf = brand => brand.children || (brand.children = []);
  const brandFor = node => brands.get(node);
  const isElement = node => { const brand = brandFor(node); return Boolean(brand) && isA(brand.iface, 'Element'); };
  const connected = node => {
    for (let current = node; current; ) {
      const brand = brandFor(current);
      if (!brand) return false;
      if (isA(brand.iface, 'Document')) return true;
      current = brand.parent;
    }
    return false;
  };
  const detach = node => {
    const brand = brandFor(node);
    if (!brand || !brand.parent) return;
    const wasConnected = connected(node);
    const parentChildren = childrenOf(brandFor(brand.parent));
    const index = parentChildren.indexOf(node);
    if (index >= 0) parentChildren.splice(index, 1);
    brand.parent = null;
    if (!wasConnected) return;
    const discard = current => {
      const frame = brandFor(current);
      if (frame.iface !== 'HTMLIFrameElement' || !frame.contentWindow) return;
      Object.assign(brandFor(frame.contentWindow).over, { closed: true, parent: null, top: null, frameElement: null });
      frame.contentWindow = null;
    };
    discard(node);
    walk(node, discard);
    syncFrames();
  };
  const syncFrames = () => {
    for (const name of Object.getOwnPropertyNames(g)) if (/^\d+$/.test(name)) delete g[name];
    const document = singletons.document;
    if (!document) return;
    let index = 0;
    walk(document, node => {
      const brand = brandFor(node);
      if (brand.iface === 'HTMLIFrameElement' && brand.contentWindow) define(g, String(index++), { configurable: true, enumerable: true, writable: false, value: brand.contentWindow });
    });
  };
  const insert = (parent, node, before) => {
    const parentBrand = brandFor(parent);
    const nodeBrand = brandFor(node);
    if (!nodeBrand) throw new TypeError('Node.appendChild: Argument 1 does not implement interface Node.');
    if (isA(nodeBrand.iface, 'DocumentFragment')) {
      for (const child of childrenOf(nodeBrand).slice()) insert(parent, child, before);
      return node;
    }
    detach(node);
    const list = childrenOf(parentBrand);
    const index = before ? list.indexOf(before) : -1;
    if (index >= 0) list.splice(index, 0, node); else list.push(node);
    nodeBrand.parent = parent;
    if (connected(node)) attached(node);
    return node;
  };
  const attached = node => {
    const brand = brandFor(node);
    if (brand.iface === 'HTMLIFrameElement' && !brand.contentWindow && host.createIframeWindow) {
      brand.contentWindow = host.createIframeWindow();
      syncFrames();
      host.queueTask(0, () => { const event = create('Event', undefined); brandFor(event).over.isTrusted = true; dispatch(node, event, 'load'); });
    }
    for (const child of childrenOf(brand)) attached(child);
  };
  const tagName = brand => (brand.tag || '').toUpperCase();
  const walk = (root, visit) => {
    for (const child of childrenOf(brandFor(root))) {
      if (visit(child) === true) return true;
      if (walk(child, visit) === true) return true;
    }
    return false;
  };
  const attribute = (brand, name) => brand.attrs ? brand.attrs.get(name) ?? null : null;
  const matchesSelector = (node, selector) => {
    const brand = brandFor(node);
    if (!brand || !isA(brand.iface, 'Element')) return false;
    return selector.split(',').some(part => {
      const text = part.trim();
      const match = /^([a-zA-Z][\w-]*|\*)?(?:#([\w-]+))?((?:\.[\w-]+)*)$/.exec(text);
      if (!match) return false;
      if (match[1] && match[1] !== '*' && match[1].toLowerCase() !== (brand.tag || '')) return false;
      if (match[2] && attribute(brand, 'id') !== match[2]) return false;
      if (match[3]) {
        const classes = String(attribute(brand, 'class') || '').split(/\s+/);
        for (const name of match[3].split('.').filter(Boolean)) if (!classes.includes(name)) return false;
      }
      return true;
    });
  };
  const inlineStyle = brand => Object.entries(brand.over).filter(([, value]) => value !== '').map(([name, value]) => name.replace(/[A-Z]/g, letter => '-' + letter.toLowerCase()) + ': ' + value + ';').join(' ');
  const resolveURL = value => {
    if (!value || /^[a-z][a-z0-9+.-]*:/i.test(value)) return value;
    const origin = profile.location ? profile.location.origin : '';
    if (value.startsWith('//')) return origin.slice(0, origin.indexOf('//')) + value;
    return origin + (value.startsWith('/') ? '' : '/') + value;
  };
  const collection = (iface, items) => {
    const object = create(iface);
    items.forEach((item, index) => define(object, index, { configurable: true, enumerable: true, value: item }));
    brandFor(object).items = items;
    return object;
  };
  const listenersOf = brand => brand.listeners || (brand.listeners = new Map());
  const listenerOptions = options => {
    if (options === null || typeof options !== 'object') return { capture: Boolean(options), once: false, passive: null, signal: null };
    const capture = Boolean(options.capture);
    const once = Boolean(options.once);
    const passive = options.passive === undefined ? null : Boolean(options.passive);
    const signal = options.signal;
    if (signal !== undefined && !brandCheck(signal, 'AbortSignal')) throw new TypeError("EventTarget.addEventListener: 'signal' member of AddEventListenerOptions does not implement interface AbortSignal.");
    return { capture, once, passive, signal: signal === undefined ? null : signal };
  };
  const captureOption = options => options === null || typeof options !== 'object' ? Boolean(options) : Boolean(options.capture);
  const passiveTypes = new Set(['touchstart', 'touchmove', 'wheel', 'mousewheel', 'DOMMouseScroll', 'MozMousePixelScroll']);
  const defaultPassive = (target, type) => passiveTypes.has(type) && (target === g || target === api.singleton('document') || target === api.singleton('document.documentElement') || target === api.singleton('document.body'));
  const removeListener = (brand, type, entry) => {
    entry.removed = true;
    const list = listenersOf(brand).get(type);
    if (list) listenersOf(brand).set(type, list.filter(item => item !== entry));
  };
  const setEventHandler = (brand, name, value) => {
    const type = name.slice(2);
    const handler = value !== null && (typeof value === 'object' || typeof value === 'function') ? value : null;
    brand.over[name] = handler;
    const list = listenersOf(brand).get(type) || [];
    const entry = list.find(item => item.handler);
    if (handler === null) {
      if (entry) removeListener(brand, type, entry);
      return;
    }
    if (!entry) listenersOf(brand).set(type, [...list, { handler: true, listener: null, capture: false, once: false, passive: false, removed: false }]);
  };
  const cancelEvent = eventBrand => {
    if (readValue(null, eventBrand, 'cancelable') && !eventBrand.passive) eventBrand.over.defaultPrevented = true;
  };
  const callHandler = (node, event, eventBrand, name) => {
    const handler = brandFor(node).over['on' + name];
    if (typeof handler !== 'function') return;
    if (name === 'error' && node === g && isA(eventBrand.iface, 'ErrorEvent')) {
      const field = key => readValue(event, eventBrand, key);
      if (host.callListener(handler, node, field('message'), field('filename'), field('lineno'), field('colno'), field('error')) === true) cancelEvent(eventBrand);
      return;
    }
    if (host.callListener(handler, node, event) === false) cancelEvent(eventBrand);
  };
  let reporting = false;
  const reportException = error => {
    if (reporting) return;
    reporting = true;
    try {
      const isError = error !== null && typeof error === 'object' && Object.prototype.toString.call(error) === '[object Error]';
      let message;
      try {
        message = isError ? Error.prototype.toString.call(error) : 'uncaught exception: ' + String(error);
      } catch (e) {
        message = 'uncaught exception: ' + Object.prototype.toString.call(error);
      }
      const [thrownFile, thrownLine, thrownColumn] = host.throwLocation();
      const event = create('ErrorEvent');
      Object.assign(brandFor(event).over, {
        type: 'error', message, error,
        filename: isError && typeof error.fileName === 'string' ? error.fileName : thrownFile,
        lineno: isError && typeof error.lineNumber === 'number' ? error.lineNumber : thrownLine,
        colno: isError && typeof error.columnNumber === 'number' ? error.columnNumber : thrownColumn,
        isTrusted: true, bubbles: true, cancelable: true, timeStamp: host.performanceNow(),
      });
      dispatch(g, event);
    } finally {
      reporting = false;
    }
  };
  const reportRejection = (type, promise, reason) => {
    const event = create('PromiseRejectionEvent');
    Object.assign(brandFor(event).over, { type, promise, reason, isTrusted: true, bubbles: false, cancelable: type === 'unhandledrejection', timeStamp: host.performanceNow() });
    dispatch(g, event);
  };
  const eventPath = target => {
    const path = [target];
    const brand = brandFor(target);
    if (!brand || brand.iface === 'Window') return path;
    for (let current = brand.parent; current; current = brandFor(current).parent) path.push(current);
    const last = path[path.length - 1];
    const lastBrand = brandFor(last);
    if (lastBrand && isA(lastBrand.iface, 'Document') && last === api.singleton('document')) path.push(g);
    return path;
  };
  const invokeListeners = (node, event, eventBrand, name, capture) => {
    const nodeBrand = brandFor(node);
    if (!nodeBrand) return;
    eventBrand.over.currentTarget = node;
    const list = nodeBrand.listeners ? (nodeBrand.listeners.get(name) || []).slice() : [];
    for (const entry of list) {
      if (eventBrand.stopImmediate) break;
      if (entry.removed || entry.capture !== capture) continue;
      if (entry.once) removeListener(nodeBrand, name, entry);
      eventBrand.passive = entry.passive;
      try {
        const listener = entry.listener;
        if (entry.handler) callHandler(node, event, eventBrand, name);
        else if (typeof listener === 'function') host.callListener(listener, node, event);
        else if (listener !== null && typeof listener === 'object') {
          const handleEvent = listener.handleEvent;
          if (typeof handleEvent !== 'function') throw new TypeError("Property 'handleEvent' is not callable.");
          host.callListener(handleEvent, listener, event);
        }
      } catch (error) {
        reportException(error);
      }
      eventBrand.passive = false;
    }
  };
  const dispatch = (target, event, type) => {
    const eventBrand = brandFor(event);
    if (type !== undefined) eventBrand.over.type = type;
    const name = String(readValue(event, eventBrand, 'type'));
    const bubbles = Boolean(readValue(event, eventBrand, 'bubbles'));
    eventBrand.over.target = target;
    eventBrand.stop = false;
    eventBrand.stopImmediate = false;
    const path = eventPath(target);
    eventBrand.path = path;
    for (let index = path.length - 1; index > 0 && !eventBrand.stop; index--) {
      eventBrand.over.eventPhase = 1;
      invokeListeners(path[index], event, eventBrand, name, true);
    }
    eventBrand.over.eventPhase = 2;
    if (!eventBrand.stop) invokeListeners(target, event, eventBrand, name, true);
    if (!eventBrand.stop) invokeListeners(target, event, eventBrand, name, false);
    if (bubbles) {
      for (let index = 1; index < path.length && !eventBrand.stop; index++) {
        eventBrand.over.eventPhase = 3;
        invokeListeners(path[index], event, eventBrand, name, false);
      }
    }
    eventBrand.path = null;
    eventBrand.over.currentTarget = null;
    eventBrand.over.eventPhase = 0;
    return !eventBrand.over.defaultPrevented;
  };
  const abortSignal = (signal, reason) => {
    const brand = brandFor(signal);
    if (brand.over.aborted) return;
    brand.over.aborted = true;
    brand.over.reason = reason === undefined ? new g.DOMException('The operation was aborted. ', 'AbortError') : reason;
    for (const algorithm of (brand.abortAlgorithms || []).splice(0)) algorithm();
    const event = create('Event');
    Object.assign(brandFor(event).over, { type: 'abort', isTrusted: true, timeStamp: host.performanceNow() });
    dispatch(signal, event);
  };
  const onAbort = (signal, algorithm) => {
    const brand = brandFor(signal);
    (brand.abortAlgorithms || (brand.abortAlgorithms = [])).push(algorithm);
  };
  const newSignal = () => {
    const signal = create('AbortSignal');
    Object.assign(brandFor(signal).over, { aborted: false, reason: undefined });
    return signal;
  };
  const dataCloneError = text => new g.DOMException(text, 'DataCloneError');
  const serializableInterfaces = new Set(['Blob', 'File', 'FileList', 'ImageData', 'ImageBitmap', 'DOMException', 'DOMRect', 'DOMRectReadOnly', 'DOMPoint', 'DOMPointReadOnly', 'DOMQuad', 'DOMMatrix', 'DOMMatrixReadOnly', 'CryptoKey']);
  const nativeErrorNames = new Set(['EvalError', 'RangeError', 'ReferenceError', 'SyntaxError', 'TypeError', 'URIError']);
  const ownDataValue = (object, key) => {
    const descriptor = Object.getOwnPropertyDescriptor(object, key);
    return descriptor && 'value' in descriptor ? descriptor.value : undefined;
  };
  const cloneProperties = (value, copy, memory) => {
    for (const key of Object.keys(value)) define(copy, key, { configurable: true, enumerable: true, writable: true, value: cloneValue(value[key], memory) });
    return copy;
  };
  const cloneValue = (value, memory) => {
    if (typeof value === 'symbol') throw dataCloneError('unsupported type for structured data');
    if (value === null || (typeof value !== 'object' && typeof value !== 'function')) return value;
    if (memory.has(value)) return memory.get(value);
    const brand = brands.get(value);
    if (brand) {
      if (!serializableInterfaces.has(brand.iface)) throw dataCloneError(brand.iface + ' object could not be cloned.');
      const copy = create(brand.iface, brand.values);
      Object.assign(brandFor(copy).over, brand.over);
      memory.set(value, copy);
      return copy;
    }
    const kind = host.kindOf(value);
    let copy;
    switch (kind) {
      case 'Boolean': copy = Object(Boolean.prototype.valueOf.call(value)); break;
      case 'Number': copy = Object(Number.prototype.valueOf.call(value)); break;
      case 'String': copy = Object(String.prototype.valueOf.call(value)); break;
      case 'BigInt': copy = Object(BigInt.prototype.valueOf.call(value)); break;
      case 'Date': copy = new Date(Date.prototype.getTime.call(value)); break;
      case 'RegExp': copy = new RegExp(value.source, value.flags); break;
      case 'ArrayBuffer': copy = ArrayBuffer.prototype.slice.call(value, 0); break;
      case 'DataView': {
        const buffer = cloneValue(value.buffer, memory);
        copy = new DataView(buffer, value.byteOffset, value.byteLength);
        break;
      }
      case 'TypedArray': {
        const buffer = cloneValue(value.buffer, memory);
        copy = new g[value[Symbol.toStringTag]](buffer, value.byteOffset, value.length);
        break;
      }
      case 'Map': {
        const entries = [...Map.prototype.entries.call(value)];
        copy = new Map();
        memory.set(value, copy);
        for (const [key, item] of entries) copy.set(cloneValue(key, memory), cloneValue(item, memory));
        return copy;
      }
      case 'Set': {
        const items = [...Set.prototype.values.call(value)];
        copy = new Set();
        memory.set(value, copy);
        for (const item of items) copy.add(cloneValue(item, memory));
        return copy;
      }
      case 'Error': {
        const name = value.name;
        const message = ownDataValue(value, 'message');
        copy = new g[nativeErrorNames.has(name) ? name : 'Error'](message === undefined ? undefined : String(message));
        for (const key of ['fileName', 'lineNumber', 'columnNumber']) {
          const field = ownDataValue(value, key);
          if (field !== undefined) define(copy, key, { configurable: true, enumerable: false, writable: true, value: field });
        }
        break;
      }
      case 'Array':
        copy = new Array(value.length);
        memory.set(value, copy);
        return cloneProperties(value, copy, memory);
      case 'Object': case 'Math': case 'JSON': case 'Arguments':
        copy = {};
        memory.set(value, copy);
        return cloneProperties(value, copy, memory);
      case 'Function': case 'AsyncFunction': case 'GeneratorFunction': case 'AsyncGeneratorFunction':
        throw dataCloneError('Function object could not be cloned.');
      default:
        throw dataCloneError(kind + ' object could not be cloned.');
    }
    memory.set(value, copy);
    return copy;
  };
  const transferMemory = transfer => {
    const memory = new Map();
    for (const item of transfer) {
      if (host.kindOf(item) !== 'ArrayBuffer') throw dataCloneError('Transferable object could not be cloned.');
      memory.set(item, item.transfer());
    }
    return memory;
  };
  const pageOrigin = () => profile.location ? profile.location.origin : (topRealm ? topRealm.pageOrigin() : '');
  const urlOrigin = text => {
    const match = /^([a-z][a-z0-9+.-]*):\/\/([^/?#\\]+)/i.exec(text);
    if (!match) return null;
    const scheme = match[1].toLowerCase();
    let hostPart = match[2].replace(/^[^@]*@/, '').toLowerCase();
    if ((scheme === 'https' && hostPart.endsWith(':443')) || (scheme === 'http' && hostPart.endsWith(':80'))) hostPart = hostPart.replace(/:\d+$/, '');
    return scheme + '://' + hostPart;
  };
  const liveCollection = (owner, key, iface, compute) => {
    const ownerBrand = brandFor(owner);
    const cache = ownerBrand.live || (ownerBrand.live = new Map());
    if (cache.has(key)) return cache.get(key);
    const object = create(iface);
    const brand = brandFor(object);
    define(brand, 'items', { get: compute });
    const indexOf = property => typeof property === 'string' && /^(0|[1-9]\d*)$/.test(property) ? Number(property) : -1;
    const proxy = new HostProxy(object, {
      get: (target, property, receiver) => { const index = indexOf(property); return index >= 0 ? compute()[index] : reflectGet(target, property, receiver); },
      has: (target, property) => { const index = indexOf(property); return index >= 0 ? index < compute().length : reflectHas(target, property); },
      ownKeys: target => [...compute().map((item, index) => String(index)), ...reflectOwnKeys(target)],
      getOwnPropertyDescriptor: (target, property) => {
        const index = indexOf(property);
        if (index < 0) return reflectDescriptor(target, property);
        const items = compute();
        return index < items.length ? { value: items[index], writable: false, enumerable: true, configurable: true } : undefined;
      },
    });
    brands.set(proxy, brand);
    cache.set(key, proxy);
    return proxy;
  };
  const cloneTree = (brand, deep) => {
    const clone = create(brand.iface, brand.values);
    const cloneBrand = brandFor(clone);
    Object.assign(cloneBrand, { tag: brand.tag, document: brand.document, attrs: brand.attrs ? new Map(brand.attrs) : null });
    for (const name of ['data', 'textContent', 'nodeValue', 'value', 'checked']) if (Object.prototype.hasOwnProperty.call(brand.over, name)) cloneBrand.over[name] = brand.over[name];
    if (deep) for (const child of childrenOf(brand)) insert(clone, cloneTree(brandFor(child), true), null);
    return clone;
  };
  const isCharacterData = brand => isA(brand.iface, 'CharacterData');
  const dataOf = brand => brand.over.data === undefined ? '' : String(brand.over.data);
  const textOf = brand => {
    if (isCharacterData(brand)) return dataOf(brand);
    let text = '';
    for (const child of childrenOf(brand)) {
      const childBrand = brandFor(child);
      if (childBrand.iface === 'Text' || childBrand.iface === 'CDATASection') text += dataOf(childBrand);
      else if (!isCharacterData(childBrand)) text += textOf(childBrand);
    }
    return text;
  };
  const setCharacterData = (brand, value) => Object.assign(brand.over, { data: value, nodeValue: value, textContent: value });
  const voidElements = new Set(['area', 'base', 'basefont', 'bgsound', 'br', 'col', 'embed', 'frame', 'hr', 'img', 'input', 'keygen', 'link', 'meta', 'param', 'source', 'track', 'wbr']);
  const rawTextElements = new Set(['style', 'script', 'xmp', 'iframe', 'noembed', 'noframes', 'plaintext', 'noscript']);
  const escapeText = text => text.replace(/&/g, '&amp;').replace(/\u00a0/g, '&nbsp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const escapeAttribute = text => escapeText(text).replace(/"/g, '&quot;');
  const serializeChildren = brand => childrenOf(brand).map(child => serializeNode(child, brand)).join('');
  const serializeNode = (node, parentBrand) => {
    const brand = brandFor(node);
    if (isA(brand.iface, 'Element')) {
      const attributes = brand.attrs ? [...brand.attrs].map(([name, value]) => ' ' + name + '="' + escapeAttribute(String(value)) + '"').join('') : '';
      if (voidElements.has(brand.tag)) return '<' + brand.tag + attributes + '>';
      return '<' + brand.tag + attributes + '>' + serializeChildren(brand) + '</' + brand.tag + '>';
    }
    if (brand.iface === 'Text' || brand.iface === 'CDATASection') return parentBrand && rawTextElements.has(parentBrand.tag) ? dataOf(brand) : escapeText(dataOf(brand));
    if (brand.iface === 'Comment') return '<!--' + dataOf(brand) + '-->';
    if (brand.iface === 'DocumentType') return '<!DOCTYPE html>';
    return '';
  };

  Object.assign(ctx, {
    childrenOf, brandFor, isElement, connected, detach, syncFrames, insert, attached,
    tagName, walk, matchesSelector, attribute, inlineStyle, resolveURL, collection,
    listenersOf, listenerOptions, captureOption, defaultPassive, removeListener,
    setEventHandler, cancelEvent, reportException, reportRejection, dispatch,
    abortSignal, onAbort, newSignal, cloneValue, transferMemory, pageOrigin, urlOrigin,
    liveCollection, cloneTree, isCharacterData, dataOf, textOf, setCharacterData,
    serializeChildren, serializeNode,
  });
})
